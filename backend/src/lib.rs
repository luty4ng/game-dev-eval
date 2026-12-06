//! GameEval Studio production Rust backend library.
//!
//! Architecture mirrors the layered design:
//! - [`config`]: Environment parsing and production origin/secret enforcement
//! - [`domain`]: Strongly typed evaluation models, contracts, and strict validators
//! - [`ports`]: Storage, auth, clock, token, and health trait boundaries
//! - [`application`]: Framework-agnostic business services
//! - [`postgres`]: PostgreSQL migrations, repositories, native auth, and operator commands
//! - [`http`]: Axum router, middleware, rate limiting, and SPA static serving

pub mod application;
pub mod config;
pub mod crypto;
pub mod domain;
pub mod error;
pub mod http;
pub mod ports;
pub mod postgres;
pub mod rate_limit;

use std::time::Duration;

use axum::Router;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::config::Config;
use crate::error::{AppError, AppResult};
use crate::http::{HttpOptions, create_router};
use crate::postgres::postgres_dependencies;

/// Connect a PostgreSQL pool with production timeouts and connection limits.
pub async fn connect_pool(database_url: &str, max_connections: u32) -> AppResult<PgPool> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
        .map_err(|err| AppError::internal(anyhow::anyhow!("postgres connect failed: {err}")))
}

/// Compose the full production Axum application from an existing [`PgPool`] and [`Config`].
pub fn build_app(pool: PgPool, config: &Config) -> AppResult<Router> {
    let deps = postgres_dependencies(pool, config.auth_secret.clone(), config.app_url.clone())?;
    let options = HttpOptions {
        public_production: config.is_public_production(),
        static_root: config.static_root.clone(),
    };
    Ok(create_router(deps, options))
}
