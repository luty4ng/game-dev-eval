//! Application services enforcing authorization, invitation policy, optimistic concurrency,
//! and frozen-version immutability independently of HTTP or database frameworks.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use crate::domain::{
    InvitationCreateInput, Invite, Profile, ProfileUpdateInput, RegisterInput, User, UserListItem,
    UserStatusInput, WorkspaceSnapshot, WorkspaceUpdateInput, normalize_email, normalize_name,
    normalize_preferences, parse_workspace_value, validate_invite_token, validate_new_password,
};
use crate::error::{AppError, AppResult};
use crate::ports::{Dependencies, NewInviteRecord, RegisterAccountInput};

/// Response for `POST /api/register`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegisteredResponse {
    pub registered: bool,
}

/// Response for `PUT /api/preferences` and `PUT /api/admin/users/:id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavedResponse {
    pub saved: bool,
}

/// Response for `PUT /api/workspace`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RevisionResponse {
    pub revision: i32,
}

/// Response for `POST /api/admin/invites`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InviteCreatedResponse {
    pub id: String,
    pub url: String,
}

/// Response for `DELETE /api/admin/invites/:id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RevokedResponse {
    pub revoked: bool,
}

/// Application service facade wrapping injected ports.
#[derive(Clone)]
pub struct Services {
    deps: Dependencies,
}

impl Services {
    pub fn new(deps: Dependencies) -> Self {
        Self { deps }
    }

    pub fn deps(&self) -> &Dependencies {
        &self.deps
    }

    fn require_admin(user: &User) -> AppResult<()> {
        if user.role != "admin" {
            return Err(AppError::forbidden("需要管理员权限"));
        }
        Ok(())
    }

    /// Authenticate a request from its verified session cookie value.
    pub async fn authenticate(&self, cookie_value: Option<&str>) -> AppResult<User> {
        let Some(user_id) = self.deps.identity.session_user_id(cookie_value).await? else {
            return Err(AppError::unauthenticated("请先登录"));
        };
        let Some(user) = self.deps.accounts.find(&user_id).await? else {
            return Err(AppError::unauthenticated(
                "账户不可用，请重新登录或联系管理员",
            ));
        };
        if user.disabled {
            return Err(AppError::unauthenticated(
                "账户不可用，请重新登录或联系管理员",
            ));
        }
        Ok(user)
    }

    /// Redeem an email-bound single-use invitation and create a member account.
    pub async fn register(&self, input: RegisterInput) -> AppResult<RegisteredResponse> {
        validate_invite_token(&input.token)?;
        let email = normalize_email(&input.email)?;
        let name = normalize_name(&input.name)?;
        validate_new_password(&input.password)?;

        let hash = self.deps.tokens.hash(&input.token);
        let accounts = self.deps.accounts.clone();
        let identity = self.deps.identity.clone();
        let now = self.deps.clock.now();
        let password = input.password;

        self.deps
            .invitations
            .consume(
                &hash,
                Box::new(move |invite| {
                    Box::pin(async move {
                        let Some(invite) = invite else {
                            return Err(AppError::invalid_input(
                                "邀请无效、已使用或已过期，请联系管理员",
                            ));
                        };
                        let expires_at = DateTime::parse_from_rfc3339(&invite.expires_at)
                            .map(|dt| dt.with_timezone(&Utc))
                            .map_err(|_| {
                                AppError::invalid_input("邀请无效、已使用或已过期，请联系管理员")
                            })?;
                        if invite.email != email
                            || invite.redeemed_at.is_some()
                            || invite.revoked_at.is_some()
                            || expires_at <= now
                        {
                            return Err(AppError::invalid_input(
                                "邀请无效、已使用或已过期，请联系管理员",
                            ));
                        }
                        if accounts.email_exists(&email).await? {
                            return Err(AppError::conflict("账户已存在，请登录或联系管理员"));
                        }
                        identity
                            .register(RegisterAccountInput {
                                email,
                                name,
                                password,
                            })
                            .await
                    })
                }),
            )
            .await?;

        Ok(RegisteredResponse { registered: true })
    }

    /// Fetch the current user profile and evaluation defaults.
    pub async fn profile(&self, user: User) -> AppResult<Profile> {
        let preferences = self
            .deps
            .accounts
            .preferences(&user.id)
            .await?
            .unwrap_or_default();
        Ok(Profile { user, preferences })
    }

    /// Update display name and evaluation defaults for the current user.
    pub async fn update_profile(
        &self,
        user: &User,
        input: ProfileUpdateInput,
    ) -> AppResult<SavedResponse> {
        let name = normalize_name(&input.name)?;
        let preferences = normalize_preferences(&input.preferences)?;
        self.deps
            .accounts
            .update_profile(&user.id, &name, &preferences)
            .await?;
        Ok(SavedResponse { saved: true })
    }

    /// Read the current user's workspace snapshot.
    pub async fn workspace(&self, user: &User) -> AppResult<WorkspaceSnapshot> {
        self.deps.workspaces.get(&user.id).await
    }

    /// Atomically persist the user's workspace with optimistic revision locking and
    /// frozen-version immutability enforcement.
    pub async fn save_workspace(
        &self,
        user: &User,
        input: WorkspaceUpdateInput,
    ) -> AppResult<RevisionResponse> {
        let Ok(expected_revision) = i32::try_from(input.revision) else {
            return Err(AppError::invalid_input("输入格式或范围不正确"));
        };
        if expected_revision < 0 {
            return Err(AppError::invalid_input("输入格式或范围不正确"));
        }
        let next_revision = expected_revision
            .checked_add(1)
            .ok_or_else(|| AppError::invalid_input("输入格式或范围不正确"))?;

        let data = parse_workspace_value(input.data)?;
        let snapshot = WorkspaceSnapshot {
            revision: next_revision,
            data,
        };

        self.deps
            .workspaces
            .update(
                &user.id,
                Box::new(move |current| {
                    if current.revision != expected_revision {
                        return Err(AppError::conflict(
                            "题库已在其他设备更新，请备份当前改动后载入最新数据",
                        ));
                    }
                    for old in &current.data.projects {
                        if let Some(next) = snapshot.data.projects.iter().find(|p| p.id == old.id)
                            && (next.versions.len() < old.versions.len()
                                || old.versions != next.versions[..old.versions.len()])
                        {
                            return Err(AppError::invalid_input(
                                "冻结版本不能修改或移除；请复制为新任务",
                            ));
                        }
                    }
                    Ok(snapshot)
                }),
            )
            .await?;

        Ok(RevisionResponse {
            revision: next_revision,
        })
    }

    /// List up to 1000 users (administrator only).
    pub async fn users(&self, user: &User) -> AppResult<Vec<UserListItem>> {
        Self::require_admin(user)?;
        self.deps.accounts.list_users().await
    }

    /// Enable or disable a non-admin user and revoke active sessions when disabled.
    pub async fn set_user_status(
        &self,
        user: &User,
        target_id: &str,
        input: UserStatusInput,
    ) -> AppResult<SavedResponse> {
        Self::require_admin(user)?;
        if target_id.is_empty() || target_id.chars().count() > 100 {
            return Err(AppError::invalid_input("输入格式或范围不正确"));
        }
        if target_id == user.id {
            return Err(AppError::invalid_input("不能停用自己"));
        }
        if !self
            .deps
            .accounts
            .set_disabled(target_id, input.disabled)
            .await?
        {
            return Err(AppError::not_found("普通用户不存在"));
        }
        Ok(SavedResponse { saved: true })
    }

    /// List up to 1000 invitation records without plaintext tokens (administrator only).
    pub async fn invites(&self, user: &User) -> AppResult<Vec<Invite>> {
        Self::require_admin(user)?;
        self.deps.invitations.list().await
    }

    /// Create a 7-day single-use invitation bound to `email` (administrator only).
    pub async fn invite(
        &self,
        user: &User,
        input: InvitationCreateInput,
    ) -> AppResult<InviteCreatedResponse> {
        Self::require_admin(user)?;
        let email = normalize_email(&input.email)?;
        if self.deps.accounts.email_exists(&email).await? {
            return Err(AppError::conflict("该邮箱已注册"));
        }
        let (id, token) = self.deps.tokens.generate();
        let hash = self.deps.tokens.hash(&token);
        let expires_at = self.deps.clock.now() + Duration::days(7);
        self.deps
            .invitations
            .create(NewInviteRecord {
                id: id.clone(),
                email,
                hash,
                created_by: user.id.clone(),
                expires_at,
            })
            .await?;
        Ok(InviteCreatedResponse {
            id,
            url: format!("{}/#invite={token}", self.deps.public_origin),
        })
    }

    /// Revoke an unredeemed invitation (administrator only).
    pub async fn revoke_invite(&self, user: &User, invite_id: &str) -> AppResult<RevokedResponse> {
        Self::require_admin(user)?;
        if uuid::Uuid::parse_str(invite_id).is_err() {
            return Err(AppError::invalid_input("输入格式或范围不正确"));
        }
        if !self.deps.invitations.revoke(invite_id).await? {
            return Err(AppError::not_found("可撤销的邀请不存在"));
        }
        Ok(RevokedResponse { revoked: true })
    }
}
