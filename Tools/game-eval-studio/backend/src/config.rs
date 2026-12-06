//! Runtime configuration parsing and security policy validation.

use std::collections::HashMap;
use std::path::PathBuf;

use thiserror::Error;
use url::Url;

/// Runtime environment mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeEnv {
    Development,
    Production,
    Test,
}

/// Network exposure policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMode {
    Public,
    Ssh,
}

/// Validated backend configuration loaded from environment variables.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub auth_secret: String,
    pub app_url: String,
    pub host: String,
    pub port: u16,
    pub node_env: NodeEnv,
    pub access_mode: AccessMode,
    pub static_root: Option<PathBuf>,
    pub db_max_connections: u32,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &"[REDACTED]")
            .field("auth_secret", &"[REDACTED]")
            .field("app_url", &self.app_url)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("node_env", &self.node_env)
            .field("access_mode", &self.access_mode)
            .field("static_root", &self.static_root)
            .field("db_max_connections", &self.db_max_connections)
            .finish()
    }
}

/// Configuration validation failures.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("服务配置无效：{0}")]
    Invalid(&'static str),
    #[error("APP_URL 必须是无路径的公开 origin")]
    InvalidAppUrlOrigin,
    #[error("SSH 模式仅允许 HTTP loopback origin")]
    InvalidSshOrigin,
    #[error("公网生产环境 APP_URL 必须使用 HTTPS")]
    ProductionRequiresHttps,
}

impl Config {
    /// Load and validate configuration from process environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        let map: HashMap<String, String> = std::env::vars().collect();
        Self::from_map(&map)
    }

    /// Load and validate configuration from a key-value map.
    pub fn from_map(env: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let database_url = env.get("DATABASE_URL").cloned().unwrap_or_default();
        if Url::parse(&database_url).is_err() {
            return Err(ConfigError::Invalid("DATABASE_URL"));
        }

        let auth_secret = env.get("AUTH_SECRET").cloned().unwrap_or_default();
        if auth_secret.chars().count() < 32 || auth_secret.starts_with("replace-") {
            return Err(ConfigError::Invalid("AUTH_SECRET"));
        }

        let app_url = env.get("APP_URL").cloned().unwrap_or_default();
        let parsed_url = Url::parse(&app_url).map_err(|_| ConfigError::Invalid("APP_URL"))?;

        let port = match env.get("PORT") {
            Some(raw) if !raw.is_empty() => {
                let value: u16 = raw.parse().map_err(|_| ConfigError::Invalid("PORT"))?;
                if value == 0 {
                    return Err(ConfigError::Invalid("PORT"));
                }
                value
            }
            _ => 3000,
        };

        let host = env
            .get("HOST")
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| "0.0.0.0".to_owned());

        let node_env = match env.get("NODE_ENV").map(String::as_str) {
            None | Some("" | "development") => NodeEnv::Development,
            Some("production") => NodeEnv::Production,
            Some("test") => NodeEnv::Test,
            Some(_) => return Err(ConfigError::Invalid("NODE_ENV")),
        };

        let access_mode = match env.get("ACCESS_MODE").map(String::as_str) {
            None | Some("" | "public") => AccessMode::Public,
            Some("ssh") => AccessMode::Ssh,
            Some(_) => return Err(ConfigError::Invalid("ACCESS_MODE")),
        };

        let static_root = env
            .get("STATIC_ROOT")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);

        let db_max_connections = match env.get("DATABASE_MAX_CONNECTIONS") {
            Some(raw) if !raw.is_empty() => {
                let value: u32 = raw
                    .parse()
                    .map_err(|_| ConfigError::Invalid("DATABASE_MAX_CONNECTIONS"))?;
                if value == 0 || value > 200 {
                    return Err(ConfigError::Invalid("DATABASE_MAX_CONNECTIONS"));
                }
                value
            }
            _ => 20,
        };

        let origin = parsed_url.origin().ascii_serialization();
        if origin != app_url || !parsed_url.username().is_empty() || parsed_url.password().is_some()
        {
            return Err(ConfigError::InvalidAppUrlOrigin);
        }

        if access_mode == AccessMode::Ssh
            && (parsed_url.scheme() != "http" || parsed_url.host_str() != Some("127.0.0.1"))
        {
            return Err(ConfigError::InvalidSshOrigin);
        }

        if node_env == NodeEnv::Production
            && access_mode == AccessMode::Public
            && parsed_url.scheme() != "https"
        {
            return Err(ConfigError::ProductionRequiresHttps);
        }

        Ok(Self {
            database_url,
            auth_secret,
            app_url,
            host,
            port,
            node_env,
            access_mode,
            static_root,
            db_max_connections,
        })
    }

    /// Whether cookies should be marked `Secure` and one reverse-proxy hop should be trusted.
    pub fn is_public_production(&self) -> bool {
        self.node_env == NodeEnv::Production && self.access_mode != AccessMode::Ssh
    }
}
