//! Ports `tests/application.test.ts` plus cryptographic and domain validation tests.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::json;

use game_eval_studio_server::application::Services;
use game_eval_studio_server::crypto::{
    hash_password_sync, sign_session_cookie, verify_password_sync, verify_session_cookie,
};
use game_eval_studio_server::domain::{
    Difficulty, Dimension, Domain, InvitationCreateInput, Method, Preferences, Priority,
    ProfileUpdateInput, Project, RegisterInput, Requirement, Review, Rule, Task, User,
    UserListItem, UserStatusInput, Visibility, Workspace, WorkspaceSnapshot, WorkspaceUpdateInput,
    parse_workspace_value, validate_task,
};
use game_eval_studio_server::error::{AppError, AppResult};
use game_eval_studio_server::ports::{
    AccountRepository, ActiveSession, AuthCookieOutcome, Clock, Dependencies, HealthCheck,
    IdentityProvider, InvitationRepository, InvitationTokens, NewInviteRecord, RedeemCallback,
    RegisterAccountInput, WorkspaceRepository,
};

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

struct OkHealth;
#[async_trait]
impl HealthCheck for OkHealth {
    async fn check(&self) -> AppResult<()> {
        Ok(())
    }
}

struct FixedTokens(String);
impl InvitationTokens for FixedTokens {
    fn generate(&self) -> (String, String) {
        ("portable-invite".to_owned(), self.0.clone())
    }
    fn hash(&self, token: &str) -> String {
        format!("test-hash:{token}")
    }
}

struct MemoryState {
    users: HashMap<String, User>,
    workspaces: HashMap<String, WorkspaceSnapshot>,
    invitations: HashMap<String, game_eval_studio_server::domain::Invite>,
    preferences: HashMap<String, Preferences>,
    now: DateTime<Utc>,
}

struct MemoryAdapter {
    state: Mutex<MemoryState>,
}

impl MemoryAdapter {
    fn new(now: DateTime<Utc>) -> Arc<Self> {
        let mut users = HashMap::new();
        users.insert(
            "admin".to_owned(),
            User {
                id: "admin".to_owned(),
                email: "admin@example.test".to_owned(),
                name: "Admin".to_owned(),
                role: "admin".to_owned(),
                disabled: false,
            },
        );
        Arc::new(Self {
            state: Mutex::new(MemoryState {
                users,
                workspaces: HashMap::new(),
                invitations: HashMap::new(),
                preferences: HashMap::new(),
                now,
            }),
        })
    }
}

#[async_trait]
impl IdentityProvider for MemoryAdapter {
    async fn session_user_id(&self, cookie_value: Option<&str>) -> AppResult<Option<String>> {
        Ok(cookie_value.map(str::to_owned))
    }

    async fn session_info(&self, _cookie_value: Option<&str>) -> AppResult<Option<ActiveSession>> {
        Ok(None)
    }

    async fn register(&self, input: RegisterAccountInput) -> AppResult<()> {
        let mut guard = self.state.lock().expect("lock poisoned");
        guard.users.insert(
            input.email.clone(),
            User {
                id: input.email.clone(),
                email: input.email,
                name: input.name,
                role: "member".to_owned(),
                disabled: false,
            },
        );
        Ok(())
    }

    async fn sign_in(
        &self,
        _email: &str,
        _password: &str,
        _client_ip: &str,
        _user_agent: Option<&str>,
    ) -> AppResult<AuthCookieOutcome> {
        Err(AppError::not_found("unused"))
    }

    async fn sign_out(&self, _cookie_value: Option<&str>, _client_ip: &str) -> AppResult<()> {
        Ok(())
    }

    async fn change_password(
        &self,
        _cookie_value: Option<&str>,
        _current_password: &str,
        _new_password: &str,
        _revoke_other_sessions: bool,
        _client_ip: &str,
        _user_agent: Option<&str>,
    ) -> AppResult<AuthCookieOutcome> {
        Err(AppError::not_found("unused"))
    }
}

#[async_trait]
impl WorkspaceRepository for MemoryAdapter {
    async fn get(&self, user_id: &str) -> AppResult<WorkspaceSnapshot> {
        let guard = self.state.lock().expect("lock poisoned");
        Ok(guard
            .workspaces
            .get(user_id)
            .cloned()
            .unwrap_or(WorkspaceSnapshot {
                revision: 0,
                data: Workspace::default(),
            }))
    }

    async fn update(
        &self,
        user_id: &str,
        mutate: Box<dyn FnOnce(WorkspaceSnapshot) -> AppResult<WorkspaceSnapshot> + Send>,
    ) -> AppResult<()> {
        let mut guard = self.state.lock().expect("lock poisoned");
        let current = guard
            .workspaces
            .get(user_id)
            .cloned()
            .unwrap_or(WorkspaceSnapshot {
                revision: 0,
                data: Workspace::default(),
            });
        let next = mutate(current)?;
        guard.workspaces.insert(user_id.to_owned(), next);
        Ok(())
    }
}

#[async_trait]
impl AccountRepository for MemoryAdapter {
    async fn find(&self, id: &str) -> AppResult<Option<User>> {
        let guard = self.state.lock().expect("lock poisoned");
        Ok(guard.users.get(id).cloned())
    }

    async fn email_exists(&self, email: &str) -> AppResult<bool> {
        let guard = self.state.lock().expect("lock poisoned");
        Ok(guard.users.values().any(|u| u.email == email))
    }

    async fn preferences(&self, id: &str) -> AppResult<Option<Preferences>> {
        let guard = self.state.lock().expect("lock poisoned");
        Ok(guard.preferences.get(id).cloned())
    }

    async fn update_profile(
        &self,
        id: &str,
        name: &str,
        preferences: &Preferences,
    ) -> AppResult<()> {
        let mut guard = self.state.lock().expect("lock poisoned");
        if let Some(user) = guard.users.get_mut(id) {
            name.clone_into(&mut user.name);
        }
        guard.preferences.insert(id.to_owned(), preferences.clone());
        Ok(())
    }

    async fn list_users(&self) -> AppResult<Vec<UserListItem>> {
        let guard = self.state.lock().expect("lock poisoned");
        Ok(guard
            .users
            .values()
            .map(|u| UserListItem {
                id: u.id.clone(),
                name: u.name.clone(),
                email: u.email.clone(),
                role: u.role.clone(),
                disabled: u.disabled,
                created_at: "2026-10-13T00:00:00.000Z".to_owned(),
            })
            .collect())
    }

    async fn set_disabled(&self, id: &str, disabled: bool) -> AppResult<bool> {
        let mut guard = self.state.lock().expect("lock poisoned");
        let Some(user) = guard.users.get_mut(id) else {
            return Ok(false);
        };
        if user.role == "admin" {
            return Ok(false);
        }
        user.disabled = disabled;
        Ok(true)
    }
}

#[async_trait]
impl InvitationRepository for MemoryAdapter {
    async fn consume(&self, hash: &str, redeem: RedeemCallback<'_>) -> AppResult<()> {
        let existing = {
            let guard = self.state.lock().expect("lock poisoned");
            guard.invitations.get(hash).cloned()
        };
        redeem(existing.clone()).await?;
        if existing.is_some() {
            let mut guard = self.state.lock().expect("lock poisoned");
            let now = guard.now.to_rfc3339_opts(SecondsFormat::Millis, true);
            if let Some(inv) = guard.invitations.get_mut(hash) {
                inv.redeemed_at = Some(now);
            }
        }
        Ok(())
    }

    async fn create(&self, invite: NewInviteRecord) -> AppResult<()> {
        let mut guard = self.state.lock().expect("lock poisoned");
        let created_at = guard.now.to_rfc3339_opts(SecondsFormat::Millis, true);
        guard.invitations.insert(
            invite.hash,
            game_eval_studio_server::domain::Invite {
                id: invite.id,
                email: invite.email,
                created_at,
                expires_at: invite
                    .expires_at
                    .to_rfc3339_opts(SecondsFormat::Millis, true),
                redeemed_at: None,
                revoked_at: None,
            },
        );
        Ok(())
    }

    async fn list(&self) -> AppResult<Vec<game_eval_studio_server::domain::Invite>> {
        let guard = self.state.lock().expect("lock poisoned");
        Ok(guard.invitations.values().cloned().collect())
    }

    async fn revoke(&self, id: &str) -> AppResult<bool> {
        let mut guard = self.state.lock().expect("lock poisoned");
        let now = guard.now.to_rfc3339_opts(SecondsFormat::Millis, true);
        let Some(invite) = guard.invitations.values_mut().find(|i| i.id == id) else {
            return Ok(false);
        };
        if invite.redeemed_at.is_some() {
            return Ok(false);
        }
        invite.revoked_at = Some(now);
        Ok(true)
    }
}

fn demo_project() -> Project {
    let id = "proj-001".to_owned();
    let task = Task {
        id: id.clone(),
        title: "GPU 地形评测".to_owned(),
        brief: "实现 GPU 驱动地形与第一人称验证相机".to_owned(),
        domain: Domain::GraphicsAndTerrain,
        difficulty: Difficulty::Intermediate,
        engine: "Unity".to_owned(),
        engine_version: "6000.5.5f1".to_owned(),
        platform: "Windows".to_owned(),
        baseline: "repo@abcd1234".to_owned(),
        scene: "Assets/Main.unity".to_owned(),
        seed: "42".to_owned(),
        time_budget: 120.0,
        hardware: "Windows RTX 3060 16GB 1080p".to_owned(),
        protocol: "Play Mode 验证 5 分钟".to_owned(),
        constraints: "禁止外部贴图".to_owned(),
        deliverables: "场景与源码".to_owned(),
        pass_threshold: 75.0,
        requirements: vec![Requirement {
            id: "REQ-001".to_owned(),
            title: "可编译并运行".to_owned(),
            domain: Domain::GraphicsAndTerrain,
            priority: Priority::P0,
            description: "进入 Play Mode 无错误".to_owned(),
            steps: "点击 Play".to_owned(),
            acceptance: "Console 0 错误".to_owned(),
        }],
        rules: vec![Rule {
            id: "RULE-001".to_owned(),
            title: "构建与运行门槛".to_owned(),
            requirement_ids: vec!["REQ-001".to_owned()],
            dimension: Dimension::Runnability,
            method: Method::AutomatedRun,
            weight: 100.0,
            gate: true,
            visibility: Visibility::Public,
            evidence: "Console 截图".to_owned(),
            anchors: [
                "无法编译".to_owned(),
                "运行崩溃".to_owned(),
                "存在异常".to_owned(),
                "稳定运行".to_owned(),
                "零警告零异常".to_owned(),
            ],
        }],
    };
    Project {
        id,
        created_at: "2026-10-13T00:00:00.000Z".to_owned(),
        updated_at: "2026-10-13T00:00:00.000Z".to_owned(),
        task,
        review: Review {
            reviewer: String::new(),
            submission: String::new(),
            notes: String::new(),
            marks: BTreeMap::new(),
        },
        versions: Vec::new(),
        runs: Vec::new(),
    }
}

fn portable_application() -> (Services, Arc<MemoryAdapter>, String) {
    let now = DateTime::parse_from_rfc3339("2026-10-13T00:00:00Z")
        .expect("valid timestamp")
        .with_timezone(&Utc);
    let adapter = MemoryAdapter::new(now);
    let token = "a".repeat(64);
    let deps = Dependencies {
        identity: adapter.clone(),
        workspaces: adapter.clone(),
        accounts: adapter.clone(),
        invitations: adapter.clone(),
        tokens: Arc::new(FixedTokens(token.clone())),
        clock: Arc::new(FixedClock(now)),
        health: Arc::new(OkHealth),
        public_origin: "https://example.test".to_owned(),
    };
    (Services::new(deps), adapter, token)
}

#[tokio::test]
async fn runs_invite_personal_settings_and_workspace_workflows_without_postgres() {
    let (services, adapter, token) = portable_application();
    let admin = adapter.find("admin").await.unwrap().unwrap();

    let invited = services
        .invite(
            &admin,
            InvitationCreateInput {
                email: "expert@example.test".to_owned(),
            },
        )
        .await
        .expect("invite should succeed");
    assert_eq!(invited.id, "portable-invite");
    assert_eq!(invited.url, format!("https://example.test/#invite={token}"));

    services
        .register(RegisterInput {
            token: token.clone(),
            email: "expert@example.test".to_owned(),
            name: "Expert".to_owned(),
            password: "portable-test-password-long".to_owned(),
        })
        .await
        .expect("register should succeed");

    let expert = services
        .authenticate(Some("expert@example.test"))
        .await
        .expect("authenticate should succeed");

    let prefs = Preferences {
        engine: "Godot".to_owned(),
        ..Default::default()
    };
    services
        .update_profile(
            &expert,
            ProfileUpdateInput {
                name: "Expert A".to_owned(),
                preferences: prefs,
            },
        )
        .await
        .expect("update_profile should succeed");

    let profile = services.profile(expert.clone()).await.unwrap();
    assert_eq!(profile.preferences.engine, "Godot");

    let ws_val = serde_json::to_value(Workspace {
        schema_version: 1,
        projects: vec![demo_project()],
    })
    .unwrap();
    let saved = services
        .save_workspace(
            &expert,
            WorkspaceUpdateInput {
                revision: 0,
                data: ws_val,
            },
        )
        .await
        .expect("save should succeed");
    assert_eq!(saved.revision, 1);
    assert_eq!(services.workspace(&expert).await.unwrap().revision, 1);
    assert!(
        services
            .workspace(&admin)
            .await
            .unwrap()
            .data
            .projects
            .is_empty()
    );

    let conflict = services
        .save_workspace(
            &expert,
            WorkspaceUpdateInput {
                revision: 0,
                data: json!({ "schemaVersion": 1, "projects": [] }),
            },
        )
        .await;
    assert!(matches!(conflict, Err(AppError::Conflict(_))));
    assert_eq!(
        services
            .workspace(&expert)
            .await
            .unwrap()
            .data
            .projects
            .len(),
        1
    );

    let replay = services
        .register(RegisterInput {
            token,
            email: expert.email.clone(),
            name: "Retry".to_owned(),
            password: "portable-test-password-long".to_owned(),
        })
        .await;
    assert!(matches!(replay, Err(AppError::InvalidInput(_))));
}

#[tokio::test]
async fn enforces_administrator_access_and_disabled_user_rejection() {
    let (services, adapter, _) = portable_application();
    let member = User {
        id: "member".to_owned(),
        email: "member@example.test".to_owned(),
        name: "Member".to_owned(),
        role: "member".to_owned(),
        disabled: false,
    };
    adapter
        .state
        .lock()
        .unwrap()
        .users
        .insert(member.id.clone(), member.clone());

    let invite_err = services
        .invite(
            &member,
            InvitationCreateInput {
                email: "other@example.test".to_owned(),
            },
        )
        .await;
    assert!(matches!(invite_err, Err(AppError::Forbidden(_))));
    assert!(matches!(
        services.users(&member).await,
        Err(AppError::Forbidden(_))
    ));

    let admin = adapter.find("admin").await.unwrap().unwrap();
    services
        .set_user_status(&admin, &member.id, UserStatusInput { disabled: true })
        .await
        .expect("admin disables member");

    assert!(matches!(
        services.authenticate(Some("member")).await,
        Err(AppError::Unauthenticated(_))
    ));
    assert!(matches!(
        services.authenticate(None).await,
        Err(AppError::Unauthenticated(_))
    ));
}

#[test]
fn verifies_argon2id_and_legacy_better_auth_scrypt_hashes_and_signed_cookies() {
    let pw = "test-password-123456";
    let argon_hash = hash_password_sync(pw).expect("argon2 hash");
    assert!(argon_hash.starts_with("$argon2id$"));
    assert!(argon_hash.len() > 40);
    let ok = verify_password_sync(pw, &argon_hash).unwrap();
    assert!(ok.valid && !ok.needs_rehash);
    assert!(
        !verify_password_sync("wrong-password-12345", &argon_hash)
            .unwrap()
            .valid
    );

    // Real hash produced by `@better-auth/utils/password` for `test-password-123456`.
    let legacy_scrypt = "675340a22a8feb7b4e89cc39cbaeec59:389693a4e34808059e387ec98a1c0c3aea047335fe1a943866d1f82c625f8228b1660ffcbaf32a6fc25940cab6da6a4ec6a5ebfce1685a49f7a9fb65bc6fa349";
    let legacy_ok = verify_password_sync(pw, legacy_scrypt).unwrap();
    assert!(legacy_ok.valid && legacy_ok.needs_rehash);
    assert!(
        !verify_password_sync("wrong-password-12345", legacy_scrypt)
            .unwrap()
            .valid
    );

    let secret = "super-secret-signing-key-at-least-32-chars";
    let signed = sign_session_cookie("raw-token-123", secret).unwrap();
    assert_eq!(
        verify_session_cookie(&signed, secret),
        Some("raw-token-123")
    );
    assert_eq!(
        verify_session_cookie(&signed, "different-secret-key-at-least-32-chars"),
        None
    );
    assert_eq!(verify_session_cookie("tampered.value", secret), None);
}

#[test]
fn validates_workspace_and_task_quality_rules() {
    let project = demo_project();
    assert!(validate_task(&project.task).is_empty());

    let valid_ws = serde_json::to_value(Workspace {
        schema_version: 1,
        projects: vec![project.clone()],
    })
    .unwrap();
    assert!(parse_workspace_value(valid_ws).is_ok());

    let mut bad_project = project;
    bad_project.task.baseline = "示例仓库".to_owned();
    assert!(!validate_task(&bad_project.task).is_empty());

    let bad_extra_field = json!({
        "schemaVersion": 1,
        "projects": [],
        "extra": true
    });
    assert!(parse_workspace_value(bad_extra_field).is_err());
}
