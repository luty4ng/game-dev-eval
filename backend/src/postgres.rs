//! PostgreSQL adapters: schema migrations, repositories, session-based auth, DB rate limits,
//! and operator maintenance commands.
//!
//! Preserves 100% table and column compatibility with the existing PostgreSQL schema
//! (`"user"`, `session`, `account`, `verification`, `"rateLimit"`, `app_workspace`,
//! `app_preferences`, `app_invite`).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::crypto::{
    hash_password, hash_password_sync, random_hex, sha256_hex, sign_session_cookie,
    verify_password, verify_session_cookie,
};
use crate::domain::{
    Invite, Preferences, User, UserListItem, Workspace, WorkspaceSnapshot, normalize_email,
    normalize_name, validate_new_password,
};
use crate::error::{AppError, AppResult};
use crate::ports::{
    AccountRepository, ActiveSession, AuthCookieOutcome, Clock, CryptoInvitationTokens,
    Dependencies, HealthCheck, IdentityProvider, InvitationRepository, NewInviteRecord,
    RedeemCallback, RegisterAccountInput, SystemClock, WorkspaceRepository,
};

const MIGRATION_LOCK_KEY: i64 = 827_301;
const ADMIN_INIT_LOCK_KEY: i64 = 827_302;
const SESSION_LIFETIME_DAYS: i64 = 7;
const SESSION_REFRESH_AGE_HOURS: i64 = 24;
const AUTH_RATE_WINDOW_SECS: i64 = 60;
const SIGN_IN_RATE_MAX: i32 = 10;
const AUTH_DEFAULT_RATE_MAX: i32 = 30;

fn iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn db_err(err: sqlx::Error) -> AppError {
    AppError::internal(anyhow::Error::new(err).context("database error"))
}

/// Run idempotent PostgreSQL schema migrations under an advisory lock.
pub async fn migrate(pool: &PgPool) -> AppResult<()> {
    let mut conn = pool.acquire().await.map_err(db_err)?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(db_err)?;

    let migration_result = run_migration_statements(&mut conn).await;

    let unlock_result = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(db_err);

    migration_result?;
    unlock_result?;
    Ok(())
}

async fn run_migration_statements(conn: &mut sqlx::PgConnection) -> AppResult<()> {
    let statements = [
        r#"CREATE TABLE IF NOT EXISTS "user" (
            id text PRIMARY KEY,
            name text NOT NULL,
            email text NOT NULL UNIQUE,
            "emailVerified" boolean NOT NULL DEFAULT false,
            image text,
            "createdAt" timestamptz NOT NULL DEFAULT now(),
            "updatedAt" timestamptz NOT NULL DEFAULT now(),
            role text NOT NULL DEFAULT 'member',
            disabled boolean NOT NULL DEFAULT false
        )"#,
        r#"CREATE TABLE IF NOT EXISTS session (
            id text PRIMARY KEY,
            "expiresAt" timestamptz NOT NULL,
            token text NOT NULL UNIQUE,
            "createdAt" timestamptz NOT NULL DEFAULT now(),
            "updatedAt" timestamptz NOT NULL DEFAULT now(),
            "ipAddress" text,
            "userAgent" text,
            "userId" text NOT NULL REFERENCES "user"(id) ON DELETE CASCADE
        )"#,
        r#"CREATE TABLE IF NOT EXISTS account (
            id text PRIMARY KEY,
            "accountId" text NOT NULL,
            "providerId" text NOT NULL,
            "userId" text NOT NULL REFERENCES "user"(id) ON DELETE CASCADE,
            "accessToken" text,
            "refreshToken" text,
            "idToken" text,
            "accessTokenExpiresAt" timestamptz,
            "refreshTokenExpiresAt" timestamptz,
            scope text,
            password text,
            "createdAt" timestamptz NOT NULL DEFAULT now(),
            "updatedAt" timestamptz NOT NULL DEFAULT now()
        )"#,
        r#"CREATE TABLE IF NOT EXISTS verification (
            id text PRIMARY KEY,
            identifier text NOT NULL,
            value text NOT NULL,
            "expiresAt" timestamptz NOT NULL,
            "createdAt" timestamptz NOT NULL DEFAULT now(),
            "updatedAt" timestamptz NOT NULL DEFAULT now()
        )"#,
        r#"CREATE TABLE IF NOT EXISTS "rateLimit" (
            id text PRIMARY KEY,
            key text NOT NULL UNIQUE,
            count integer NOT NULL,
            "lastRequest" bigint NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS app_workspace (
            user_id text PRIMARY KEY REFERENCES "user"(id) ON DELETE CASCADE,
            revision integer NOT NULL DEFAULT 0,
            data jsonb NOT NULL DEFAULT '{"schemaVersion":1,"projects":[]}'::jsonb,
            updated_at timestamptz NOT NULL DEFAULT now()
        )"#,
        r#"CREATE TABLE IF NOT EXISTS app_preferences (
            user_id text PRIMARY KEY REFERENCES "user"(id) ON DELETE CASCADE,
            data jsonb NOT NULL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS app_invite (
            id uuid PRIMARY KEY,
            email text NOT NULL,
            token_hash text UNIQUE NOT NULL,
            created_by text NOT NULL REFERENCES "user"(id),
            created_at timestamptz NOT NULL DEFAULT now(),
            expires_at timestamptz NOT NULL,
            redeemed_at timestamptz,
            revoked_at timestamptz
        )"#,
        r#"CREATE INDEX IF NOT EXISTS idx_session_user_id ON session ("userId")"#,
        r#"CREATE INDEX IF NOT EXISTS idx_account_user_id ON account ("userId")"#,
        "CREATE INDEX IF NOT EXISTS idx_app_invite_email ON app_invite (email)",
    ];

    for sql in statements {
        sqlx::query(sql).execute(&mut *conn).await.map_err(db_err)?;
    }
    Ok(())
}

/// PostgreSQL workspace repository.
pub struct PgWorkspaceRepository {
    pool: PgPool,
}

impl PgWorkspaceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl WorkspaceRepository for PgWorkspaceRepository {
    async fn get(&self, user_id: &str) -> AppResult<WorkspaceSnapshot> {
        let row = sqlx::query("SELECT revision, data FROM app_workspace WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;

        match row {
            Some(row) => {
                let revision: i32 = row.try_get("revision").map_err(db_err)?;
                let raw_data: Value = row.try_get("data").map_err(db_err)?;
                let data: Workspace = serde_json::from_value(raw_data).map_err(|err| {
                    AppError::internal(anyhow::anyhow!("corrupt workspace jsonb: {err}"))
                })?;
                Ok(WorkspaceSnapshot { revision, data })
            }
            None => Ok(WorkspaceSnapshot {
                revision: 0,
                data: Workspace::default(),
            }),
        }
    }

    async fn update(
        &self,
        user_id: &str,
        mutate: Box<dyn FnOnce(WorkspaceSnapshot) -> AppResult<WorkspaceSnapshot> + Send>,
    ) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("INSERT INTO app_workspace(user_id) VALUES($1) ON CONFLICT DO NOTHING")
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;

        let row =
            sqlx::query("SELECT revision, data FROM app_workspace WHERE user_id = $1 FOR UPDATE")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?;

        let revision: i32 = row.try_get("revision").map_err(db_err)?;
        let raw_data: Value = row.try_get("data").map_err(db_err)?;
        let data: Workspace = serde_json::from_value(raw_data)
            .map_err(|err| AppError::internal(anyhow::anyhow!("corrupt workspace jsonb: {err}")))?;

        let next = mutate(WorkspaceSnapshot { revision, data })?;
        let next_json = serde_json::to_value(&next.data).map_err(|err| {
            AppError::internal(anyhow::anyhow!("serialize workspace failed: {err}"))
        })?;

        sqlx::query(
            "UPDATE app_workspace SET revision = $1, data = $2, updated_at = now() WHERE user_id = $3",
        )
        .bind(next.revision)
        .bind(next_json)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(())
    }
}

/// PostgreSQL user account and preferences repository.
pub struct PgAccountRepository {
    pool: PgPool,
}

impl PgAccountRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AccountRepository for PgAccountRepository {
    async fn find(&self, id: &str) -> AppResult<Option<User>> {
        let row =
            sqlx::query(r#"SELECT id, name, email, role, disabled FROM "user" WHERE id = $1"#)
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;

        row.map(|row| {
            Ok(User {
                id: row.try_get("id").map_err(db_err)?,
                name: row.try_get("name").map_err(db_err)?,
                email: row.try_get("email").map_err(db_err)?,
                role: row.try_get("role").map_err(db_err)?,
                disabled: row.try_get("disabled").map_err(db_err)?,
            })
        })
        .transpose()
    }

    async fn email_exists(&self, email: &str) -> AppResult<bool> {
        let row = sqlx::query(r#"SELECT id FROM "user" WHERE email = $1"#)
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.is_some())
    }

    async fn preferences(&self, id: &str) -> AppResult<Option<Preferences>> {
        let row = sqlx::query("SELECT data FROM app_preferences WHERE user_id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;

        row.map(|row| {
            let raw: Value = row.try_get("data").map_err(db_err)?;
            serde_json::from_value(raw).map_err(|err| {
                AppError::internal(anyhow::anyhow!("corrupt preferences jsonb: {err}"))
            })
        })
        .transpose()
    }

    async fn update_profile(
        &self,
        id: &str,
        name: &str,
        preferences: &Preferences,
    ) -> AppResult<()> {
        let prefs_json = serde_json::to_value(preferences).map_err(|err| {
            AppError::internal(anyhow::anyhow!("serialize preferences failed: {err}"))
        })?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(r#"UPDATE "user" SET name = $1, "updatedAt" = now() WHERE id = $2"#)
            .bind(name)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query(
            "INSERT INTO app_preferences(user_id, data) VALUES($1, $2) \
             ON CONFLICT(user_id) DO UPDATE SET data = excluded.data",
        )
        .bind(id)
        .bind(prefs_json)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    async fn list_users(&self) -> AppResult<Vec<UserListItem>> {
        let rows = sqlx::query(
            r#"SELECT id, name, email, role, disabled, "createdAt"
               FROM "user"
               ORDER BY "createdAt" DESC
               LIMIT 1000"#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.into_iter()
            .map(|row| {
                let created_at: DateTime<Utc> = row.try_get("createdAt").map_err(db_err)?;
                Ok(UserListItem {
                    id: row.try_get("id").map_err(db_err)?,
                    name: row.try_get("name").map_err(db_err)?,
                    email: row.try_get("email").map_err(db_err)?,
                    role: row.try_get("role").map_err(db_err)?,
                    disabled: row.try_get("disabled").map_err(db_err)?,
                    created_at: iso(created_at),
                })
            })
            .collect()
    }

    async fn set_disabled(&self, id: &str, disabled: bool) -> AppResult<bool> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let updated = sqlx::query(
            r#"UPDATE "user" SET disabled = $1, "updatedAt" = now()
               WHERE id = $2 AND role <> 'admin'
               RETURNING id"#,
        )
        .bind(disabled)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;

        if updated.is_none() {
            tx.rollback().await.map_err(db_err)?;
            return Ok(false);
        }
        if disabled {
            sqlx::query(r#"DELETE FROM session WHERE "userId" = $1"#)
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(true)
    }
}

/// PostgreSQL invitation repository.
pub struct PgInvitationRepository {
    pool: PgPool,
}

impl PgInvitationRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn row_to_invite(row: &sqlx::postgres::PgRow) -> AppResult<Invite> {
        let id: Uuid = row.try_get("id").map_err(db_err)?;
        let created_at: DateTime<Utc> = row.try_get("created_at").map_err(db_err)?;
        let expires_at: DateTime<Utc> = row.try_get("expires_at").map_err(db_err)?;
        let redeemed_at: Option<DateTime<Utc>> = row.try_get("redeemed_at").map_err(db_err)?;
        let revoked_at: Option<DateTime<Utc>> = row.try_get("revoked_at").map_err(db_err)?;
        Ok(Invite {
            id: id.to_string(),
            email: row.try_get("email").map_err(db_err)?,
            created_at: iso(created_at),
            expires_at: iso(expires_at),
            redeemed_at: redeemed_at.map(iso),
            revoked_at: revoked_at.map(iso),
        })
    }
}

#[async_trait]
impl InvitationRepository for PgInvitationRepository {
    async fn consume(&self, hash: &str, redeem: RedeemCallback<'_>) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let row = sqlx::query(
            "SELECT id, email, created_at, expires_at, redeemed_at, revoked_at \
             FROM app_invite WHERE token_hash = $1 FOR UPDATE",
        )
        .bind(hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;

        let invite = row.as_ref().map(Self::row_to_invite).transpose()?;
        let invite_id = row
            .as_ref()
            .map(|r| r.try_get::<Uuid, _>("id"))
            .transpose()
            .map_err(db_err)?;

        redeem(invite).await?;

        if let Some(id) = invite_id {
            sqlx::query("UPDATE app_invite SET redeemed_at = now() WHERE id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    async fn create(&self, invite: NewInviteRecord) -> AppResult<()> {
        let uuid = Uuid::parse_str(&invite.id)
            .map_err(|_| AppError::invalid_input("输入格式或范围不正确"))?;
        sqlx::query(
            "INSERT INTO app_invite(id, email, token_hash, created_by, expires_at) \
             VALUES($1, $2, $3, $4, $5)",
        )
        .bind(uuid)
        .bind(invite.email)
        .bind(invite.hash)
        .bind(invite.created_by)
        .bind(invite.expires_at)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    async fn list(&self) -> AppResult<Vec<Invite>> {
        let rows = sqlx::query(
            "SELECT id, email, created_at, expires_at, redeemed_at, revoked_at \
             FROM app_invite ORDER BY created_at DESC LIMIT 1000",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        rows.iter().map(Self::row_to_invite).collect()
    }

    async fn revoke(&self, id: &str) -> AppResult<bool> {
        let uuid =
            Uuid::parse_str(id).map_err(|_| AppError::invalid_input("输入格式或范围不正确"))?;
        let row = sqlx::query(
            "UPDATE app_invite SET revoked_at = now() \
             WHERE id = $1 AND redeemed_at IS NULL RETURNING id",
        )
        .bind(uuid)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.is_some())
    }
}

/// PostgreSQL-backed native authentication, session management, and auth rate limiting.
pub struct PgIdentityProvider {
    pool: PgPool,
    auth_secret: String,
    dummy_hash: String,
    clock: Arc<dyn Clock>,
}

impl PgIdentityProvider {
    pub fn new(pool: PgPool, auth_secret: String, clock: Arc<dyn Clock>) -> AppResult<Self> {
        // Precompute a real Argon2id dummy hash once at startup to mitigate login timing side-channels.
        let dummy_hash = hash_password_sync("dummy-timing-equalization-secret-000")?;
        Ok(Self {
            pool,
            auth_secret,
            dummy_hash,
            clock,
        })
    }

    /// Enforce PostgreSQL-backed fixed-window rate limits using the `"rateLimit"` table.
    async fn check_rate_limit(
        &self,
        key: &str,
        window_secs: i64,
        max_requests: i32,
    ) -> AppResult<()> {
        let now_ms = self.clock.now().timestamp_millis();
        let window_ms = window_secs * 1000;
        let row_id = Uuid::new_v4().to_string();

        let count: i32 = sqlx::query_scalar(
            r#"INSERT INTO "rateLimit" (id, key, count, "lastRequest")
               VALUES ($1, $2, 1, $3)
               ON CONFLICT (key) DO UPDATE SET
                   count = CASE
                       WHEN $3 - "rateLimit"."lastRequest" >= $4 THEN 1
                       ELSE "rateLimit".count + 1
                   END,
                   "lastRequest" = CASE
                       WHEN $3 - "rateLimit"."lastRequest" >= $4 THEN $3
                       ELSE "rateLimit"."lastRequest"
                   END
               RETURNING count"#,
        )
        .bind(row_id)
        .bind(key)
        .bind(now_ms)
        .bind(window_ms)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;

        if count > max_requests {
            return Err(AppError::RateLimited("请求过于频繁，请稍后重试".to_owned()));
        }
        Ok(())
    }

    async fn create_session_row(
        &self,
        tx: &mut sqlx::PgConnection,
        user_id: &str,
        client_ip: &str,
        user_agent: Option<&str>,
    ) -> AppResult<(String, String)> {
        let session_id = Uuid::new_v4().to_string();
        let raw_token = random_hex(32);
        let token_hash = sha256_hex(&raw_token);
        let now = self.clock.now();
        let expires_at = now + Duration::days(SESSION_LIFETIME_DAYS);

        sqlx::query(
            r#"INSERT INTO session (id, "expiresAt", token, "createdAt", "updatedAt", "ipAddress", "userAgent", "userId")
               VALUES ($1, $2, $3, $4, $4, $5, $6, $7)"#,
        )
        .bind(&session_id)
        .bind(expires_at)
        .bind(&token_hash)
        .bind(now)
        .bind(client_ip)
        .bind(user_agent)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        let signed = sign_session_cookie(&raw_token, &self.auth_secret)?;
        Ok((raw_token, signed))
    }

    async fn resolve_session(
        &self,
        cookie_value: Option<&str>,
    ) -> AppResult<Option<ActiveSession>> {
        let Some(raw_cookie) = cookie_value else {
            return Ok(None);
        };
        let Some(raw_token) = verify_session_cookie(raw_cookie, &self.auth_secret) else {
            return Ok(None);
        };
        let token_hash = sha256_hex(raw_token);
        let now = self.clock.now();

        let row = sqlx::query(
            r#"SELECT
                   s.id AS session_id,
                   s."expiresAt" AS expires_at,
                   s."updatedAt" AS updated_at,
                   u.id AS user_id,
                   u.name,
                   u.email,
                   u.role,
                   u.disabled
               FROM session s
               INNER JOIN "user" u ON u.id = s."userId"
               WHERE s.token = $1"#,
        )
        .bind(&token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(row) = row else {
            return Ok(None);
        };

        let session_id: String = row.try_get("session_id").map_err(db_err)?;
        let expires_at: DateTime<Utc> = row.try_get("expires_at").map_err(db_err)?;
        let updated_at: DateTime<Utc> = row.try_get("updated_at").map_err(db_err)?;
        let disabled: bool = row.try_get("disabled").map_err(db_err)?;

        if expires_at <= now || disabled {
            let _ = sqlx::query("DELETE FROM session WHERE id = $1")
                .bind(&session_id)
                .execute(&self.pool)
                .await;
            return Ok(None);
        }

        // Sliding expiration refresh once per 24h (matching Better Auth updateAge).
        let effective_expires = if now - updated_at >= Duration::hours(SESSION_REFRESH_AGE_HOURS) {
            let next_expires = now + Duration::days(SESSION_LIFETIME_DAYS);
            let _ = sqlx::query(
                r#"UPDATE session SET "expiresAt" = $1, "updatedAt" = $2 WHERE id = $3"#,
            )
            .bind(next_expires)
            .bind(now)
            .bind(&session_id)
            .execute(&self.pool)
            .await;
            next_expires
        } else {
            expires_at
        };

        Ok(Some(ActiveSession {
            session_id,
            user: User {
                id: row.try_get("user_id").map_err(db_err)?,
                name: row.try_get("name").map_err(db_err)?,
                email: row.try_get("email").map_err(db_err)?,
                role: row.try_get("role").map_err(db_err)?,
                disabled,
            },
            expires_at: effective_expires,
        }))
    }
}

#[async_trait]
impl IdentityProvider for PgIdentityProvider {
    async fn session_user_id(&self, cookie_value: Option<&str>) -> AppResult<Option<String>> {
        Ok(self.resolve_session(cookie_value).await?.map(|s| s.user.id))
    }

    async fn session_info(&self, cookie_value: Option<&str>) -> AppResult<Option<ActiveSession>> {
        self.resolve_session(cookie_value).await
    }

    async fn register(&self, input: RegisterAccountInput) -> AppResult<()> {
        let user_id = Uuid::new_v4().to_string();
        let account_id = Uuid::new_v4().to_string();
        let password_hash = hash_password(input.password).await?;
        let now = self.clock.now();

        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            r#"INSERT INTO "user" (id, name, email, "emailVerified", "createdAt", "updatedAt", role, disabled)
               VALUES ($1, $2, $3, false, $4, $4, 'member', false)"#,
        )
        .bind(&user_id)
        .bind(&input.name)
        .bind(&input.email)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            if let sqlx::Error::Database(ref db) = err
                && db.code().as_deref() == Some("23505")
            {
                return AppError::conflict("账户已存在，请登录或联系管理员");
            }
            db_err(err)
        })?;

        sqlx::query(
            r#"INSERT INTO account (id, "accountId", "providerId", "userId", password, "createdAt", "updatedAt")
               VALUES ($1, $2, 'credential', $2, $3, $4, $4)"#,
        )
        .bind(&account_id)
        .bind(&user_id)
        .bind(&password_hash)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    async fn sign_in(
        &self,
        email: &str,
        password: &str,
        client_ip: &str,
        user_agent: Option<&str>,
    ) -> AppResult<AuthCookieOutcome> {
        self.check_rate_limit(
            &format!("{client_ip}|/sign-in/email"),
            AUTH_RATE_WINDOW_SECS,
            SIGN_IN_RATE_MAX,
        )
        .await?;

        let normalized_email = normalize_email(email)?;
        if password.is_empty() || password.chars().count() > 128 {
            return Err(AppError::unauthenticated("邮箱或密码不正确"));
        }

        let row = sqlx::query(
            r#"SELECT
                   u.id, u.name, u.email, u.role, u.disabled,
                   a.id AS account_row_id, a.password
               FROM "user" u
               INNER JOIN account a ON a."userId" = u.id AND a."providerId" = 'credential'
               WHERE u.email = $1"#,
        )
        .bind(&normalized_email)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(row) = row else {
            let _ = verify_password(password.to_owned(), self.dummy_hash.clone()).await;
            return Err(AppError::unauthenticated("邮箱或密码不正确"));
        };

        let stored_hash: Option<String> = row.try_get("password").map_err(db_err)?;
        let Some(stored_hash) = stored_hash else {
            let _ = verify_password(password.to_owned(), self.dummy_hash.clone()).await;
            return Err(AppError::unauthenticated("邮箱或密码不正确"));
        };

        let verification = verify_password(password.to_owned(), stored_hash).await?;
        if !verification.valid {
            return Err(AppError::unauthenticated("邮箱或密码不正确"));
        }

        let disabled: bool = row.try_get("disabled").map_err(db_err)?;
        if disabled {
            return Err(AppError::forbidden("账户不可用，请联系管理员"));
        }

        let user = User {
            id: row.try_get("id").map_err(db_err)?,
            name: row.try_get("name").map_err(db_err)?,
            email: row.try_get("email").map_err(db_err)?,
            role: row.try_get("role").map_err(db_err)?,
            disabled,
        };

        let account_row_id: String = row.try_get("account_row_id").map_err(db_err)?;
        let upgraded_hash = if verification.needs_rehash {
            Some(hash_password(password.to_owned()).await?)
        } else {
            None
        };

        let mut tx = self.pool.begin().await.map_err(db_err)?;
        if let Some(new_hash) = upgraded_hash {
            sqlx::query(r#"UPDATE account SET password = $1, "updatedAt" = now() WHERE id = $2"#)
                .bind(new_hash)
                .bind(account_row_id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }

        let (token, signed_cookie) = self
            .create_session_row(&mut tx, &user.id, client_ip, user_agent)
            .await?;
        tx.commit().await.map_err(db_err)?;

        Ok(AuthCookieOutcome {
            user,
            signed_cookie,
            token,
        })
    }

    async fn sign_out(&self, cookie_value: Option<&str>, client_ip: &str) -> AppResult<()> {
        self.check_rate_limit(
            &format!("{client_ip}|/sign-out"),
            AUTH_RATE_WINDOW_SECS,
            AUTH_DEFAULT_RATE_MAX,
        )
        .await?;

        if let Some(raw_cookie) = cookie_value
            && let Some(raw_token) = verify_session_cookie(raw_cookie, &self.auth_secret)
        {
            let token_hash = sha256_hex(raw_token);
            sqlx::query("DELETE FROM session WHERE token = $1")
                .bind(token_hash)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        }
        Ok(())
    }

    async fn change_password(
        &self,
        cookie_value: Option<&str>,
        current_password: &str,
        new_password: &str,
        revoke_other_sessions: bool,
        client_ip: &str,
        user_agent: Option<&str>,
    ) -> AppResult<AuthCookieOutcome> {
        self.check_rate_limit(
            &format!("{client_ip}|/change-password"),
            AUTH_RATE_WINDOW_SECS,
            AUTH_DEFAULT_RATE_MAX,
        )
        .await?;

        let Some(active) = self.resolve_session(cookie_value).await? else {
            return Err(AppError::unauthenticated("请先登录"));
        };
        if current_password.is_empty() || current_password.chars().count() > 128 {
            return Err(AppError::InvalidPassword("当前密码不正确".to_owned()));
        }
        validate_new_password(new_password)?;

        let row = sqlx::query(
            r#"SELECT id, password FROM account
               WHERE "userId" = $1 AND "providerId" = 'credential'"#,
        )
        .bind(&active.user.id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some(row) = row else {
            return Err(AppError::InvalidPassword("当前密码不正确".to_owned()));
        };
        let account_row_id: String = row.try_get("id").map_err(db_err)?;
        let stored_hash: Option<String> = row.try_get("password").map_err(db_err)?;
        let Some(stored_hash) = stored_hash else {
            return Err(AppError::InvalidPassword("当前密码不正确".to_owned()));
        };

        let verification = verify_password(current_password.to_owned(), stored_hash).await?;
        if !verification.valid {
            return Err(AppError::InvalidPassword("当前密码不正确".to_owned()));
        }

        let next_hash = hash_password(new_password.to_owned()).await?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;

        sqlx::query(r#"UPDATE account SET password = $1, "updatedAt" = now() WHERE id = $2"#)
            .bind(&next_hash)
            .bind(&account_row_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;

        if revoke_other_sessions {
            sqlx::query(r#"DELETE FROM session WHERE "userId" = $1"#)
                .bind(&active.user.id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        } else {
            sqlx::query("DELETE FROM session WHERE id = $1")
                .bind(&active.session_id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }

        let (token, signed_cookie) = self
            .create_session_row(&mut tx, &active.user.id, client_ip, user_agent)
            .await?;
        tx.commit().await.map_err(db_err)?;

        Ok(AuthCookieOutcome {
            user: active.user,
            signed_cookie,
            token,
        })
    }
}

/// PostgreSQL connectivity probe for `/health`.
pub struct PgHealthCheck {
    pool: PgPool,
}

impl PgHealthCheck {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl HealthCheck for PgHealthCheck {
    async fn check(&self) -> AppResult<()> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

/// Wire all PostgreSQL-backed production dependencies.
pub fn postgres_dependencies(
    pool: PgPool,
    auth_secret: String,
    public_origin: String,
) -> AppResult<Dependencies> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let identity: Arc<dyn IdentityProvider> = Arc::new(PgIdentityProvider::new(
        pool.clone(),
        auth_secret,
        clock.clone(),
    )?);
    Ok(Dependencies {
        identity,
        workspaces: Arc::new(PgWorkspaceRepository::new(pool.clone())),
        accounts: Arc::new(PgAccountRepository::new(pool.clone())),
        invitations: Arc::new(PgInvitationRepository::new(pool.clone())),
        tokens: Arc::new(CryptoInvitationTokens),
        clock,
        health: Arc::new(PgHealthCheck::new(pool)),
        public_origin,
    })
}

/// Operator command: initialize the single initial administrator account.
pub async fn initialize_administrator(
    pool: &PgPool,
    email: &str,
    name: &str,
    password: &str,
) -> AppResult<String> {
    let email = normalize_email(email)?;
    let name = normalize_name(name)?;
    validate_new_password(password)?;
    let password_hash = hash_password(password.to_owned()).await?;

    let mut lock_conn = pool.acquire().await.map_err(db_err)?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(ADMIN_INIT_LOCK_KEY)
        .execute(&mut *lock_conn)
        .await
        .map_err(db_err)?;

    let outcome = async {
        let mut tx = pool.begin().await.map_err(db_err)?;
        let existing_admin =
            sqlx::query(r#"SELECT id FROM "user" WHERE role = 'admin' LIMIT 1"#)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
        if existing_admin.is_some() {
            return Err(AppError::conflict("管理员已初始化"));
        }

        let user_id = Uuid::new_v4().to_string();
        let account_id = Uuid::new_v4().to_string();
        let now = Utc::now();

        sqlx::query(
            r#"INSERT INTO "user" (id, name, email, "emailVerified", "createdAt", "updatedAt", role, disabled)
               VALUES ($1, $2, $3, false, $4, $4, 'admin', false)"#,
        )
        .bind(&user_id)
        .bind(&name)
        .bind(&email)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        sqlx::query(
            r#"INSERT INTO account (id, "accountId", "providerId", "userId", password, "createdAt", "updatedAt")
               VALUES ($1, $2, 'credential', $2, $3, $4, $4)"#,
        )
        .bind(&account_id)
        .bind(&user_id)
        .bind(&password_hash)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        Ok(user_id)
    }
    .await;

    let unlock = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(ADMIN_INIT_LOCK_KEY)
        .execute(&mut *lock_conn)
        .await
        .map_err(db_err);

    let user_id = outcome?;
    unlock?;
    Ok(user_id)
}

/// Operator command: reset a user's password via stdin and revoke all active sessions.
pub async fn recover_password(pool: &PgPool, email: &str, password: &str) -> AppResult<()> {
    let email = normalize_email(email)?;
    validate_new_password(password)?;
    let password_hash = hash_password(password.to_owned()).await?;

    let mut tx = pool.begin().await.map_err(db_err)?;
    let row = sqlx::query(r#"SELECT id FROM "user" WHERE email = $1 FOR UPDATE"#)
        .bind(&email)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;

    let Some(row) = row else {
        return Err(AppError::not_found("账户不存在"));
    };
    let user_id: String = row.try_get("id").map_err(db_err)?;

    let updated = sqlx::query(
        r#"UPDATE account SET password = $1, "updatedAt" = now()
           WHERE "userId" = $2 AND "providerId" = 'credential'
           RETURNING id"#,
    )
    .bind(&password_hash)
    .bind(&user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;

    if updated.is_none() {
        return Err(AppError::not_found("密码账户不存在"));
    }

    sqlx::query(r#"DELETE FROM session WHERE "userId" = $1"#)
        .bind(&user_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

    tx.commit().await.map_err(db_err)?;
    Ok(())
}
