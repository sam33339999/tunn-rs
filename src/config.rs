use std::{env, str::FromStr};

use crate::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub db_pool_max_connections: u32,
    pub db_pool_min_connections: u32,
    pub db_pool_acquire_timeout_secs: u64,
    pub db_pool_idle_timeout_secs: u64,
    pub db_pool_max_lifetime_secs: u64,
    pub ssh_bind_address: String,
    pub ssh_port: u16,
    pub ssh_connect_host: String,
    pub ssh_host_key_path: String,
    pub web_port: u16,
    pub web_tcp_backlog: i32,
    pub http_concurrency_limit: u32,
    pub base_domain: String,
    pub jwt_secret: String,
    pub jwt_expiration: u64,
    pub cache_size: u64,
    pub cache_ttl_secs: u64,
    pub default_rate_limit_rps: u32,
    pub default_rate_limit_burst: u32,
    pub ip_block_threshold: u32,
    pub ip_block_duration_secs: u64,
    pub max_tunnels_per_user: u32,
    pub max_tunnels_per_ip: u32,
    pub max_new_connections_per_ip_per_min: u32,
    pub max_tunnels_global: u32,
    pub max_keys_per_tunnel: u32,
    pub default_idle_timeout_secs: u64,
    pub default_max_lifetime_secs: u64,
    pub cleanup_interval_secs: u64,
    pub enable_phishing_interstitial: bool,
    pub enable_security_headers: bool,
}

impl AppConfig {
    pub fn from_env() -> AppResult<Self> {
        Self::from_env_impl(true)
    }

    fn from_env_impl(load_dotenv: bool) -> AppResult<Self> {
        if load_dotenv {
            dotenvy::dotenv().ok();
        }

        let base_domain: String = env_or_default("BASE_DOMAIN", "localhost".to_string())?;
        let ssh_connect_host: String =
            env_or_default("SSH_CONNECT_HOST", format!("tunnel.{base_domain}"))?;

        let cfg = Self {
            database_url: env_or_default(
                "DATABASE_URL",
                "postgres://tunnel:tunnel_dev@localhost:5432/tunnel_service".to_string(),
            )?,
            db_pool_max_connections: env_or_default("DB_POOL_MAX_CONNECTIONS", 50)?,
            db_pool_min_connections: env_or_default("DB_POOL_MIN_CONNECTIONS", 5)?,
            db_pool_acquire_timeout_secs: env_or_default("DB_POOL_ACQUIRE_TIMEOUT_SECS", 10)?,
            db_pool_idle_timeout_secs: env_or_default("DB_POOL_IDLE_TIMEOUT_SECS", 600)?,
            db_pool_max_lifetime_secs: env_or_default("DB_POOL_MAX_LIFETIME_SECS", 3600)?,
            ssh_bind_address: env_or_default("SSH_BIND_ADDRESS", "0.0.0.0".to_string())?,
            ssh_port: env_or_default("SSH_PORT", 2222)?,
            ssh_connect_host,
            ssh_host_key_path: env_or_default(
                "SSH_HOST_KEY_PATH",
                ".data/ssh_host_key".to_string(),
            )?,
            web_port: env_or_default("WEB_PORT", 3000)?,
            web_tcp_backlog: env_or_default("WEB_TCP_BACKLOG", 2048)?,
            http_concurrency_limit: env_or_default("HTTP_CONCURRENCY_LIMIT", 0)?,
            base_domain,
            jwt_secret: env_or_default("JWT_SECRET", "".to_string())?,
            jwt_expiration: env_or_default("JWT_EXPIRATION", 86_400)?,
            cache_size: env_or_default("CACHE_SIZE", 10_000)?,
            cache_ttl_secs: env_or_default("CACHE_TTL_SECS", 300)?,
            default_rate_limit_rps: env_or_default("DEFAULT_RATE_LIMIT_RPS", 10)?,
            default_rate_limit_burst: env_or_default("DEFAULT_RATE_LIMIT_BURST", 20)?,
            ip_block_threshold: env_or_default("IP_BLOCK_THRESHOLD", 10)?,
            ip_block_duration_secs: env_or_default("IP_BLOCK_DURATION_SECS", 3_600)?,
            max_tunnels_per_user: env_or_default("MAX_TUNNELS_PER_USER", 10)?,
            max_tunnels_per_ip: env_or_default("MAX_TUNNELS_PER_IP", 3)?,
            max_new_connections_per_ip_per_min: env_or_default(
                "MAX_NEW_CONNECTIONS_PER_IP_PER_MIN",
                10,
            )?,
            max_tunnels_global: env_or_default("MAX_TUNNELS_GLOBAL", 1_000)?,
            max_keys_per_tunnel: env_or_default("MAX_KEYS_PER_TUNNEL", 10)?,
            default_idle_timeout_secs: env_or_default("DEFAULT_IDLE_TIMEOUT_SECS", 7_200)?,
            default_max_lifetime_secs: env_or_default("DEFAULT_MAX_LIFETIME_SECS", 86_400)?,
            cleanup_interval_secs: env_or_default("CLEANUP_INTERVAL_SECS", 60)?,
            enable_phishing_interstitial: env_or_default("ENABLE_PHISHING_INTERSTITIAL", true)?,
            enable_security_headers: env_or_default("ENABLE_SECURITY_HEADERS", true)?,
        };

        cfg.validate()?;
        Ok(cfg)
    }

    #[cfg(test)]
    fn from_process_env_for_test() -> AppResult<Self> {
        Self::from_env_impl(false)
    }

    fn validate(&self) -> AppResult<()> {
        if self.jwt_secret.trim().is_empty() {
            return Err(AppError::Validation("JWT_SECRET cannot be empty".into()));
        }

        if self.web_port == 0 || self.ssh_port == 0 {
            return Err(AppError::Validation("port cannot be zero".into()));
        }

        if self.ssh_connect_host.trim().is_empty() {
            return Err(AppError::Validation(
                "SSH_CONNECT_HOST cannot be empty".into(),
            ));
        }

        if self.db_pool_max_connections == 0 {
            return Err(AppError::Validation(
                "DB_POOL_MAX_CONNECTIONS must be greater than zero".into(),
            ));
        }

        if self.db_pool_min_connections > self.db_pool_max_connections {
            return Err(AppError::Validation(
                "DB_POOL_MIN_CONNECTIONS cannot exceed DB_POOL_MAX_CONNECTIONS".into(),
            ));
        }

        if self.db_pool_acquire_timeout_secs == 0 {
            return Err(AppError::Validation(
                "DB_POOL_ACQUIRE_TIMEOUT_SECS must be greater than zero".into(),
            ));
        }

        if self.web_tcp_backlog <= 0 {
            return Err(AppError::Validation(
                "WEB_TCP_BACKLOG must be greater than zero".into(),
            ));
        }

        Ok(())
    }
}

fn env_or_default<T>(key: &str, default: T) -> AppResult<T>
where
    T: Clone + FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(key) {
        Ok(raw) => raw
            .parse::<T>()
            .map_err(|err| AppError::Config(format!("{key} parse error: {err}"))),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(err) => Err(AppError::Config(format!("{key} read error: {err}"))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use once_cell::sync::Lazy;

    use super::AppConfig;

    static ENV_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

    fn reset_test_env() {
        for key in [
            "JWT_SECRET",
            "WEB_PORT",
            "SSH_PORT",
            "SSH_CONNECT_HOST",
            "SSH_HOST_KEY_PATH",
            "DEFAULT_RATE_LIMIT_RPS",
            "DEFAULT_RATE_LIMIT_BURST",
            "WEB_TCP_BACKLOG",
            "HTTP_CONCURRENCY_LIMIT",
            "DB_POOL_MAX_CONNECTIONS",
            "DB_POOL_MIN_CONNECTIONS",
            "DB_POOL_ACQUIRE_TIMEOUT_SECS",
            "DB_POOL_IDLE_TIMEOUT_SECS",
            "DB_POOL_MAX_LIFETIME_SECS",
        ] {
            // SAFETY: tests hold a process-wide mutex around env mutations.
            unsafe {
                std::env::remove_var(key);
            }
        }
    }

    #[test]
    fn test_default_config() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();
        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "dev-secret");
        }

        let cfg = AppConfig::from_process_env_for_test().expect("config should load");
        assert_eq!(cfg.web_port, 3000);
        assert_eq!(cfg.web_tcp_backlog, 2048);
        assert_eq!(cfg.http_concurrency_limit, 0);
        assert_eq!(cfg.ssh_port, 2222);
        assert_eq!(cfg.ssh_connect_host, "tunnel.localhost");
        assert_eq!(cfg.db_pool_max_connections, 50);
        assert_eq!(cfg.db_pool_min_connections, 5);
        assert_eq!(cfg.default_rate_limit_rps, 10);
        assert_eq!(cfg.default_rate_limit_burst, 20);
    }

    #[test]
    fn test_config_from_env() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();

        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "abc123");
            std::env::set_var("WEB_PORT", "4000");
            std::env::set_var("WEB_TCP_BACKLOG", "4096");
            std::env::set_var("HTTP_CONCURRENCY_LIMIT", "8192");
            std::env::set_var("SSH_HOST_KEY_PATH", "/tmp/tunn-rs-host-key");
            std::env::set_var("SSH_CONNECT_HOST", "127.0.0.1");
            std::env::set_var("DEFAULT_RATE_LIMIT_RPS", "50");
            std::env::set_var("DB_POOL_MAX_CONNECTIONS", "80");
            std::env::set_var("DB_POOL_MIN_CONNECTIONS", "10");
        }

        let cfg = AppConfig::from_process_env_for_test().expect("config should load");
        assert_eq!(cfg.web_port, 4000);
        assert_eq!(cfg.web_tcp_backlog, 4096);
        assert_eq!(cfg.http_concurrency_limit, 8192);
        assert_eq!(cfg.ssh_host_key_path, "/tmp/tunn-rs-host-key");
        assert_eq!(cfg.ssh_connect_host, "127.0.0.1");
        assert_eq!(cfg.default_rate_limit_rps, 50);
        assert_eq!(cfg.db_pool_max_connections, 80);
        assert_eq!(cfg.db_pool_min_connections, 10);
        assert_eq!(cfg.jwt_secret, "abc123");
    }

    #[test]
    fn test_config_validation_empty_jwt() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();

        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "");
        }

        let error =
            AppConfig::from_process_env_for_test().expect_err("expected config validation to fail");
        assert!(error.to_string().contains("JWT_SECRET"));
    }

    #[test]
    fn test_config_validation_invalid_port() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();

        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "dev-secret");
            std::env::set_var("WEB_PORT", "0");
        }

        let error =
            AppConfig::from_process_env_for_test().expect_err("expected port validation to fail");
        assert!(error.to_string().contains("port"));
    }

    #[test]
    fn test_config_validation_invalid_backlog() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();

        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "dev-secret");
            std::env::set_var("WEB_TCP_BACKLOG", "0");
        }

        let error =
            AppConfig::from_process_env_for_test().expect_err("expected backlog validation fail");
        assert!(error.to_string().contains("WEB_TCP_BACKLOG"));
    }

    #[test]
    fn test_config_validation_invalid_db_pool_bounds() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();

        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "dev-secret");
            std::env::set_var("DB_POOL_MAX_CONNECTIONS", "5");
            std::env::set_var("DB_POOL_MIN_CONNECTIONS", "6");
        }

        let error = AppConfig::from_process_env_for_test()
            .expect_err("expected DB pool bounds validation fail");
        assert!(error.to_string().contains("DB_POOL_MIN_CONNECTIONS"));
    }

    #[test]
    fn test_config_invalid_http_concurrency_limit_parse() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|poison| poison.into_inner());
        reset_test_env();

        // SAFETY: tests hold a process-wide mutex around env mutations.
        unsafe {
            std::env::set_var("JWT_SECRET", "dev-secret");
            std::env::set_var("HTTP_CONCURRENCY_LIMIT", "oops");
        }

        let error = AppConfig::from_process_env_for_test()
            .expect_err("expected HTTP concurrency limit validation fail");
        assert!(error.to_string().contains("HTTP_CONCURRENCY_LIMIT"));
    }
}
