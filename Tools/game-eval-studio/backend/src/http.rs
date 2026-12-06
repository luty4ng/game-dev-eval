//! Axum HTTP transport: routing, security headers, Origin checks, IP-based rate limits,
//! cookie handling, JSON size limits, error mapping, and static SPA serving.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, FromRequest, Path, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, ORIGIN, SET_COOKIE, USER_AGENT};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use chrono::SecondsFormat;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::application::Services;
use crate::domain::{
    ChangePasswordInput, InvitationCreateInput, ProfileUpdateInput, RegisterInput, SignInInput,
    UserStatusInput, WorkspaceUpdateInput,
};
use crate::error::AppError;
use crate::ports::Dependencies;
use crate::rate_limit::IpRateLimiter;

/// Maximum request payload size (10 MiB).
pub const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
const SESSION_MAX_AGE_SECS: i64 = 60 * 60 * 24 * 7;
const GLOBAL_RATE_MAX: u32 = 200;
const REGISTER_RATE_MAX: u32 = 5;

/// HTTP transport behavior options.
#[derive(Debug, Clone)]
pub struct HttpOptions {
    /// True when serving public HTTPS production traffic (Secure cookies + 1-hop proxy trust).
    pub public_production: bool,
    /// Optional compiled frontend static directory (served with SPA `index.html` fallback).
    pub static_root: Option<PathBuf>,
}

#[derive(Clone)]
struct ClientIp(String);

#[derive(Clone)]
struct AppState {
    services: Services,
    public_origin: String,
    public_production: bool,
    global_limiter: Arc<IpRateLimiter>,
    register_limiter: Arc<IpRateLimiter>,
}

impl AppState {
    fn session_cookie_name(&self) -> &'static str {
        if self.public_production {
            "__Secure-gameeval.session_token"
        } else {
            "gameeval.session_token"
        }
    }

    fn format_set_cookie(&self, signed_value: &str) -> String {
        let name = self.session_cookie_name();
        if self.public_production {
            format!(
                "{name}={signed_value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}; Secure"
            )
        } else {
            format!(
                "{name}={signed_value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={SESSION_MAX_AGE_SECS}"
            )
        }
    }

    fn format_clear_cookie(&self) -> String {
        let name = self.session_cookie_name();
        if self.public_production {
            format!("{name}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0; Secure")
        } else {
            format!("{name}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
        }
    }
}

/// Custom JSON extractor enforcing the 10 MiB limit and consistent localized error payloads.
struct StrictJson<T>(T);

impl<S, T> FromRequest<S> for StrictJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = axum::body::Bytes::from_request(req, state)
            .await
            .map_err(|rejection| {
                let text = rejection.body_text();
                if text.contains("length limit exceeded")
                    || rejection.status() == StatusCode::PAYLOAD_TOO_LARGE
                {
                    AppError::PayloadTooLarge("内容不能超过 10 MB".to_owned())
                } else {
                    AppError::invalid_input("输入格式不正确")
                }
            })?;

        if bytes.len() > MAX_BODY_BYTES {
            return Err(AppError::PayloadTooLarge("内容不能超过 10 MB".to_owned()));
        }

        let value = serde_json::from_slice::<T>(&bytes)
            .map_err(|_| AppError::invalid_input("输入格式或范围不正确"))?;
        Ok(Self(value))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::InvalidInput(msg) => {
                (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
            }
            Self::InvalidPassword(msg) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "code": "INVALID_PASSWORD", "error": msg, "message": msg })),
            )
                .into_response(),
            Self::Unauthenticated(msg) => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": msg, "message": msg })),
            )
                .into_response(),
            Self::Forbidden(msg) => (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": msg, "message": msg })),
            )
                .into_response(),
            Self::NotFound(msg) => {
                (StatusCode::NOT_FOUND, Json(json!({ "error": msg }))).into_response()
            }
            Self::Conflict(msg) => {
                (StatusCode::CONFLICT, Json(json!({ "error": msg }))).into_response()
            }
            Self::PayloadTooLarge(msg) => {
                (StatusCode::PAYLOAD_TOO_LARGE, Json(json!({ "error": msg }))).into_response()
            }
            Self::RateLimited(msg) => {
                (StatusCode::TOO_MANY_REQUESTS, Json(json!({ "error": msg }))).into_response()
            }
            Self::Internal(err) => {
                tracing::error!(error = %err, "unhandled backend error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "服务暂时不可用，请稍后重试" })),
                )
                    .into_response()
            }
        }
    }
}

/// Build the Axum [`Router`] wired to the given [`Dependencies`] and [`HttpOptions`].
pub fn create_router(deps: Dependencies, options: HttpOptions) -> Router {
    let public_origin = deps.public_origin.clone();
    let state = AppState {
        services: Services::new(deps),
        public_origin,
        public_production: options.public_production,
        global_limiter: Arc::new(IpRateLimiter::new(GLOBAL_RATE_MAX, Duration::from_secs(60))),
        register_limiter: Arc::new(IpRateLimiter::new(
            REGISTER_RATE_MAX,
            Duration::from_secs(60),
        )),
    };

    let api_router = Router::new()
        .route("/api/auth/get-session", get(auth_get_session))
        .route("/api/auth/sign-in/email", post(auth_sign_in_email))
        .route("/api/auth/sign-out", post(auth_sign_out))
        .route("/api/auth/change-password", post(auth_change_password))
        .route("/api/auth/{*rest}", get(api_not_found).post(api_not_found))
        .route("/api/register", post(register))
        .route("/api/me", get(me))
        .route("/api/preferences", put(update_preferences))
        .route("/api/workspace", get(get_workspace).put(put_workspace))
        .route("/api/admin/users", get(list_users))
        .route("/api/admin/users/{id}", put(set_user_status))
        .route("/api/admin/invites", get(list_invites).post(create_invite))
        .route("/api/admin/invites/{id}", delete(revoke_invite))
        .route(
            "/api/{*rest}",
            get(api_not_found)
                .post(api_not_found)
                .put(api_not_found)
                .delete(api_not_found),
        );

    let mut router = Router::new()
        .route("/health", get(health))
        .merge(api_router);

    if let Some(static_root) = options.static_root {
        let index_path = static_root.join("index.html");
        let serve_dir = ServeDir::new(static_root).fallback(ServeFile::new(index_path));
        router = router.fallback_service(serve_dir);
    }

    router
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security_and_rate_limit_middleware,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn extract_client_ip(
    headers: &HeaderMap,
    peer: Option<SocketAddr>,
    public_production: bool,
) -> String {
    if public_production
        && let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
        && let Some(last_hop) = xff
            .split(',')
            .map(str::trim)
            .rfind(|segment| !segment.is_empty())
    {
        return last_hop.to_owned();
    }
    peer.map_or_else(|| "127.0.0.1".to_owned(), |addr| addr.ip().to_string())
}

fn extract_cookie_value<'a>(headers: &'a HeaderMap, cookie_name: &str) -> Option<&'a str> {
    for raw in headers.get_all(COOKIE) {
        let Ok(text) = raw.to_str() else {
            continue;
        };
        for pair in text.split(';') {
            let trimmed = pair.trim();
            if let Some((name, value)) = trimmed.split_once('=')
                && name.trim() == cookie_name
            {
                return Some(value.trim());
            }
        }
    }
    None
}

fn extract_user_agent(headers: &HeaderMap) -> Option<&str> {
    headers.get(USER_AGENT).and_then(|v| v.to_str().ok())
}

fn apply_security_headers(headers: &mut HeaderMap, is_api: bool) {
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    if is_api {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
}

async fn security_and_rate_limit_middleware(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_owned();
    let is_api = path.starts_with("/api/");
    let method = req.method().clone();
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0);
    let client_ip = extract_client_ip(req.headers(), peer, state.public_production);
    req.extensions_mut().insert(ClientIp(client_ip.clone()));

    // Enforce global per-IP rate limit (200/min).
    if !state.global_limiter.allow(&client_ip) {
        let mut resp = AppError::RateLimited("请求过于频繁，请稍后重试".to_owned()).into_response();
        apply_security_headers(resp.headers_mut(), is_api);
        return resp;
    }

    // Enforce exact Origin match on state-changing `/api/*` requests.
    if is_api && !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS) {
        let origin_ok = req
            .headers()
            .get(ORIGIN)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|origin| origin == state.public_origin);
        if !origin_ok {
            let mut resp = AppError::forbidden("请求来源不允许").into_response();
            apply_security_headers(resp.headers_mut(), is_api);
            return resp;
        }
    }

    let mut response = next.run(req).await;
    apply_security_headers(response.headers_mut(), is_api);
    response
}

async fn health(State(state): State<AppState>) -> Response {
    match state.services.deps().health.check().await {
        Ok(()) => (StatusCode::OK, Json(json!({ "status": "ok" }))).into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "unavailable" })),
        )
            .into_response(),
    }
}

async fn api_not_found() -> AppError {
    AppError::not_found("接口不存在")
}

async fn auth_get_session(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let session = state.services.deps().identity.session_info(cookie).await?;
    match session {
        None => Ok(Json(Value::Null)),
        Some(active) => Ok(Json(json!({
            "session": {
                "id": active.session_id,
                "userId": active.user.id,
                "expiresAt": active.expires_at.to_rfc3339_opts(SecondsFormat::Millis, true),
            },
            "user": active.user,
        }))),
    }
}

async fn auth_sign_in_email(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    headers: HeaderMap,
    StrictJson(input): StrictJson<SignInInput>,
) -> Result<Response, AppError> {
    let user_agent = extract_user_agent(&headers);
    let outcome = state
        .services
        .deps()
        .identity
        .sign_in(&input.email, &input.password, &client_ip, user_agent)
        .await?;

    let mut response = (
        StatusCode::OK,
        Json(json!({
            "user": outcome.user,
            "token": outcome.token,
        })),
    )
        .into_response();
    let cookie_header = HeaderValue::from_str(&state.format_set_cookie(&outcome.signed_cookie))
        .map_err(|err| AppError::internal(anyhow::anyhow!("invalid cookie header: {err}")))?;
    response.headers_mut().append(SET_COOKIE, cookie_header);
    Ok(response)
}

async fn auth_sign_out(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    state
        .services
        .deps()
        .identity
        .sign_out(cookie, &client_ip)
        .await?;

    let mut response = (StatusCode::OK, Json(json!({ "success": true }))).into_response();
    let clear_header = HeaderValue::from_str(&state.format_clear_cookie())
        .map_err(|err| AppError::internal(anyhow::anyhow!("invalid clear cookie header: {err}")))?;
    response.headers_mut().append(SET_COOKIE, clear_header);
    Ok(response)
}

async fn auth_change_password(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    headers: HeaderMap,
    StrictJson(input): StrictJson<ChangePasswordInput>,
) -> Result<Response, AppError> {
    let user_agent = extract_user_agent(&headers);
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let outcome = state
        .services
        .deps()
        .identity
        .change_password(
            cookie,
            &input.current_password,
            &input.new_password,
            input.revoke_other_sessions,
            &client_ip,
            user_agent,
        )
        .await?;

    let mut response = (StatusCode::OK, Json(json!({ "user": outcome.user }))).into_response();
    let cookie_header = HeaderValue::from_str(&state.format_set_cookie(&outcome.signed_cookie))
        .map_err(|err| AppError::internal(anyhow::anyhow!("invalid cookie header: {err}")))?;
    response.headers_mut().append(SET_COOKIE, cookie_header);
    Ok(response)
}

async fn register(
    State(state): State<AppState>,
    Extension(ClientIp(client_ip)): Extension<ClientIp>,
    StrictJson(input): StrictJson<RegisterInput>,
) -> Result<Response, AppError> {
    if !state.register_limiter.allow(&client_ip) {
        return Err(AppError::RateLimited("请求过于频繁，请稍后重试".to_owned()));
    }
    let result = state.services.register(input).await?;
    Ok((StatusCode::OK, Json(result)).into_response())
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let profile = state.services.profile(user).await?;
    Ok((StatusCode::OK, Json(profile)).into_response())
}

async fn update_preferences(
    State(state): State<AppState>,
    headers: HeaderMap,
    StrictJson(input): StrictJson<ProfileUpdateInput>,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let saved = state.services.update_profile(&user, input).await?;
    Ok((StatusCode::OK, Json(saved)).into_response())
}

async fn get_workspace(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let snapshot = state.services.workspace(&user).await?;
    Ok((StatusCode::OK, Json(snapshot)).into_response())
}

async fn put_workspace(
    State(state): State<AppState>,
    headers: HeaderMap,
    StrictJson(input): StrictJson<WorkspaceUpdateInput>,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let result = state.services.save_workspace(&user, input).await?;
    Ok((StatusCode::OK, Json(result)).into_response())
}

async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let users = state.services.users(&user).await?;
    Ok((StatusCode::OK, Json(users)).into_response())
}

async fn set_user_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    StrictJson(input): StrictJson<UserStatusInput>,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let saved = state.services.set_user_status(&user, &id, input).await?;
    Ok((StatusCode::OK, Json(saved)).into_response())
}

async fn list_invites(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let invites = state.services.invites(&user).await?;
    Ok((StatusCode::OK, Json(invites)).into_response())
}

async fn create_invite(
    State(state): State<AppState>,
    headers: HeaderMap,
    StrictJson(input): StrictJson<InvitationCreateInput>,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let created = state.services.invite(&user, input).await?;
    Ok((StatusCode::OK, Json(created)).into_response())
}

async fn revoke_invite(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let cookie = extract_cookie_value(&headers, state.session_cookie_name());
    let user = state.services.authenticate(cookie).await?;
    let revoked = state.services.revoke_invite(&user, &id).await?;
    Ok((StatusCode::OK, Json(revoked)).into_response())
}

/// Helper ensuring JSON responses always carry `application/json` (used in tests and probes).
#[allow(dead_code)]
fn _ensure_json_content_type() -> (HeaderName, HeaderValue) {
    (CONTENT_TYPE, HeaderValue::from_static("application/json"))
}

// Keep Body import used cleanly if needed in extensions.
const _: fn() = || {
    let _: fn(Body) -> Body = std::convert::identity;
};
