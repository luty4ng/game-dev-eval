//! Hexagonal ports decoupling application business rules from PostgreSQL and HTTP details.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::domain::{Invite, Preferences, User, UserListItem, WorkspaceSnapshot};
use crate::error::AppResult;

/// Credentials used to create a new password-backed account.
#[derive(Debug, Clone)]
pub struct RegisterAccountInput {
    pub email: String,
    pub name: String,
    pub password: String,
}

/// New invitation record ready for persistence.
#[derive(Debug, Clone)]
pub struct NewInviteRecord {
    pub id: String,
    pub email: String,
    pub hash: String,
    pub created_by: String,
    pub expires_at: DateTime<Utc>,
}

/// Active authenticated session returned by [`IdentityProvider::session_info`].
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub session_id: String,
    pub user: User,
    pub expires_at: DateTime<Utc>,
}

/// Result of a sign-in or password-change operation that sets a session cookie.
#[derive(Debug, Clone)]
pub struct AuthCookieOutcome {
    pub user: User,
    pub signed_cookie: String,
    pub token: String,
}

/// Boxed async callback used for serialized invitation redemption.
pub type RedeemFuture<'a> = Pin<Box<dyn Future<Output = AppResult<()>> + Send + 'a>>;
/// Boxed closure invoked while holding a row lock on the invitation record.
pub type RedeemCallback<'a> = Box<dyn FnOnce(Option<Invite>) -> RedeemFuture<'a> + Send + 'a>;

/// Authentication and session provider boundary.
#[async_trait]
pub trait IdentityProvider: Send + Sync {
    /// Resolve the currently authenticated user ID from a verified session cookie value.
    async fn session_user_id(&self, cookie_value: Option<&str>) -> AppResult<Option<String>>;

    /// Resolve full session details (used by `/api/auth/get-session`).
    async fn session_info(&self, cookie_value: Option<&str>) -> AppResult<Option<ActiveSession>>;

    /// Register a new password-backed member account.
    async fn register(&self, input: RegisterAccountInput) -> AppResult<()>;

    /// Sign in with email and password, returning user details and a signed session cookie.
    async fn sign_in(
        &self,
        email: &str,
        password: &str,
        client_ip: &str,
        user_agent: Option<&str>,
    ) -> AppResult<AuthCookieOutcome>;

    /// Sign out the session associated with `cookie_value` if present.
    async fn sign_out(&self, cookie_value: Option<&str>, client_ip: &str) -> AppResult<()>;

    /// Change password for the active session, optionally revoking all other sessions.
    async fn change_password(
        &self,
        cookie_value: Option<&str>,
        current_password: &str,
        new_password: &str,
        revoke_other_sessions: bool,
        client_ip: &str,
        user_agent: Option<&str>,
    ) -> AppResult<AuthCookieOutcome>;
}

/// Per-user workspace persistence boundary.
#[async_trait]
pub trait WorkspaceRepository: Send + Sync {
    async fn get(&self, user_id: &str) -> AppResult<WorkspaceSnapshot>;

    /// Atomically lock, read, mutate, and write a user's workspace snapshot.
    async fn update(
        &self,
        user_id: &str,
        mutate: Box<dyn FnOnce(WorkspaceSnapshot) -> AppResult<WorkspaceSnapshot> + Send>,
    ) -> AppResult<()>;
}

/// User account and preferences persistence boundary.
#[async_trait]
pub trait AccountRepository: Send + Sync {
    async fn find(&self, id: &str) -> AppResult<Option<User>>;
    async fn email_exists(&self, email: &str) -> AppResult<bool>;
    async fn preferences(&self, id: &str) -> AppResult<Option<Preferences>>;
    async fn update_profile(
        &self,
        id: &str,
        name: &str,
        preferences: &Preferences,
    ) -> AppResult<()>;
    async fn list_users(&self) -> AppResult<Vec<UserListItem>>;
    async fn set_disabled(&self, id: &str, disabled: bool) -> AppResult<bool>;
}

/// Invitation persistence boundary.
#[async_trait]
pub trait InvitationRepository: Send + Sync {
    /// Serialize consumption of an invitation token and mark it redeemed only if `redeem` succeeds.
    async fn consume(&self, hash: &str, redeem: RedeemCallback<'_>) -> AppResult<()>;
    async fn create(&self, invite: NewInviteRecord) -> AppResult<()>;
    async fn list(&self) -> AppResult<Vec<Invite>>;
    async fn revoke(&self, id: &str) -> AppResult<bool>;
}

/// Cryptographic invitation token generator and hasher.
pub trait InvitationTokens: Send + Sync {
    fn generate(&self) -> (String, String);
    fn hash(&self, token: &str) -> String;
}

/// Clock source allowing deterministic time in unit tests.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// System UTC clock implementation.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Production invitation token generator backed by OS CSPRNG and SHA-256.
#[derive(Debug, Default)]
pub struct CryptoInvitationTokens;

impl InvitationTokens for CryptoInvitationTokens {
    fn generate(&self) -> (String, String) {
        (
            uuid::Uuid::new_v4().to_string(),
            crate::crypto::random_hex(32),
        )
    }

    fn hash(&self, token: &str) -> String {
        crate::crypto::sha256_hex(token)
    }
}

/// Readiness health-check probe.
#[async_trait]
pub trait HealthCheck: Send + Sync {
    async fn check(&self) -> AppResult<()>;
}

/// Bundled dependencies injected into application services.
#[derive(Clone)]
pub struct Dependencies {
    pub identity: Arc<dyn IdentityProvider>,
    pub workspaces: Arc<dyn WorkspaceRepository>,
    pub accounts: Arc<dyn AccountRepository>,
    pub invitations: Arc<dyn InvitationRepository>,
    pub tokens: Arc<dyn InvitationTokens>,
    pub clock: Arc<dyn Clock>,
    pub health: Arc<dyn HealthCheck>,
    pub public_origin: String,
}
