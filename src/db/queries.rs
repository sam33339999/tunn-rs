use std::{future::Future, time::Instant};

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppResult,
    db::models::{
        AuthorizedKey, ConnectionLog, IpBlock, ReservedSubdomain, TrafficStat, Tunnel,
        TunnelStatus, User,
    },
};

#[derive(Debug, Clone)]
pub struct CreateUserInput {
    pub email: String,
    pub username: String,
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct CreateTunnelInput {
    pub owner_id: Uuid,
    pub subdomain: String,
    pub secret_token: String,
    pub rate_limit_rps: Option<i32>,
    pub rate_limit_burst: Option<i32>,
    pub idle_timeout_secs: Option<i32>,
    pub max_lifetime_secs: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateTunnelInput {
    pub rate_limit_rps: Option<i32>,
    pub rate_limit_burst: Option<i32>,
    pub idle_timeout_secs: Option<i32>,
    pub max_lifetime_secs: Option<i32>,
    pub status: Option<TunnelStatus>,
}

#[derive(Debug, Clone)]
pub struct AddKeyInput {
    pub tunnel_id: Uuid,
    pub key_name: String,
    pub ssh_public_key: String,
    pub fingerprint: String,
    pub is_owner: bool,
}

#[derive(Debug, Clone)]
pub struct CreateLogInput {
    pub tunnel_id: Uuid,
    pub key_fingerprint: String,
    pub client_ip: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpsertDailyStatsInput {
    pub tunnel_id: Uuid,
    pub date: NaiveDate,
    pub request_count_inc: i64,
    pub bytes_transferred_inc: i64,
    pub error_count_inc: i64,
    pub websocket_upgrades_inc: i64,
    pub unique_ips: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct BlockIpInput {
    pub ip_address: String,
    pub reason: String,
    pub violation_count: i32,
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct DbQueries {
    pool: PgPool,
}

impl DbQueries {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    async fn timed_query<T, F>(&self, query_name: &'static str, fut: F) -> AppResult<T>
    where
        F: Future<Output = Result<T, sqlx::Error>>,
    {
        let start = Instant::now();
        let result = fut.await;

        if let Some(metrics) = crate::metrics::global() {
            metrics.observe_db_query(query_name, result.is_ok(), start.elapsed());
        }

        result.map_err(Into::into)
    }

    // Users

    pub async fn create_user(&self, input: CreateUserInput) -> AppResult<User> {
        let user = self
            .timed_query(
                "create_user",
                sqlx::query_as::<_, User>(
                    r#"
            INSERT INTO users (email, username, password_hash)
            VALUES ($1, $2, $3)
            RETURNING id, email, username, password_hash, created_at, updated_at
            "#,
                )
                .bind(input.email)
                .bind(input.username)
                .bind(input.password_hash)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(user)
    }

    pub async fn find_user_by_email(&self, email: &str) -> AppResult<Option<User>> {
        let user = self
            .timed_query(
                "find_user_by_email",
                sqlx::query_as::<_, User>(
                    r#"
            SELECT id, email, username, password_hash, created_at, updated_at
            FROM users
            WHERE email = $1
            "#,
                )
                .bind(email)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(user)
    }

    pub async fn find_user_by_username(&self, username: &str) -> AppResult<Option<User>> {
        let user = self
            .timed_query(
                "find_user_by_username",
                sqlx::query_as::<_, User>(
                    r#"
            SELECT id, email, username, password_hash, created_at, updated_at
            FROM users
            WHERE username = $1
            "#,
                )
                .bind(username)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(user)
    }

    pub async fn find_user_by_id(&self, user_id: Uuid) -> AppResult<Option<User>> {
        let user = self
            .timed_query(
                "find_user_by_id",
                sqlx::query_as::<_, User>(
                    r#"
            SELECT id, email, username, password_hash, created_at, updated_at
            FROM users
            WHERE id = $1
            "#,
                )
                .bind(user_id)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(user)
    }

    // Tunnels

    pub async fn create_tunnel(&self, input: CreateTunnelInput) -> AppResult<Tunnel> {
        let tunnel = self
            .timed_query(
                "create_tunnel",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            INSERT INTO tunnels (
                owner_id, subdomain, secret_token,
                rate_limit_rps, rate_limit_burst, idle_timeout_secs, max_lifetime_secs
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            "#,
                )
                .bind(input.owner_id)
                .bind(input.subdomain)
                .bind(input.secret_token)
                .bind(input.rate_limit_rps)
                .bind(input.rate_limit_burst)
                .bind(input.idle_timeout_secs)
                .bind(input.max_lifetime_secs)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(tunnel)
    }

    pub async fn find_tunnel_by_subdomain(&self, subdomain: &str) -> AppResult<Option<Tunnel>> {
        let tunnel = self
            .timed_query(
                "find_tunnel_by_subdomain",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            SELECT
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            FROM tunnels
            WHERE subdomain = $1
            "#,
                )
                .bind(subdomain)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(tunnel)
    }

    pub async fn find_active_tunnel_by_subdomain(
        &self,
        subdomain: &str,
    ) -> AppResult<Option<Tunnel>> {
        let tunnel = self
            .timed_query(
                "find_active_tunnel_by_subdomain",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            SELECT
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            FROM tunnels
            WHERE subdomain = $1 AND status = 'active'
            "#,
                )
                .bind(subdomain)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(tunnel)
    }

    pub async fn list_tunnels_by_owner(&self, owner_id: Uuid) -> AppResult<Vec<Tunnel>> {
        let tunnels = self
            .timed_query(
                "list_tunnels_by_owner",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            SELECT
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            FROM tunnels
            WHERE owner_id = $1 AND status <> 'deleted'
            ORDER BY created_at DESC
            "#,
                )
                .bind(owner_id)
                .fetch_all(&self.pool),
            )
            .await?;

        Ok(tunnels)
    }

    pub async fn update_tunnel(
        &self,
        tunnel_id: Uuid,
        input: UpdateTunnelInput,
    ) -> AppResult<Option<Tunnel>> {
        let tunnel = self
            .timed_query(
                "update_tunnel",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            UPDATE tunnels
            SET
                rate_limit_rps = COALESCE($2, rate_limit_rps),
                rate_limit_burst = COALESCE($3, rate_limit_burst),
                idle_timeout_secs = COALESCE($4, idle_timeout_secs),
                max_lifetime_secs = COALESCE($5, max_lifetime_secs),
                status = COALESCE($6, status),
                updated_at = NOW()
            WHERE id = $1
            RETURNING
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            "#,
                )
                .bind(tunnel_id)
                .bind(input.rate_limit_rps)
                .bind(input.rate_limit_burst)
                .bind(input.idle_timeout_secs)
                .bind(input.max_lifetime_secs)
                .bind(input.status.map(TunnelStatus::as_str))
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(tunnel)
    }

    pub async fn delete_tunnel(&self, tunnel_id: Uuid) -> AppResult<Option<Tunnel>> {
        let deleted_subdomain = build_deleted_subdomain_label(tunnel_id);
        let tunnel = self
            .timed_query(
                "delete_tunnel",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            UPDATE tunnels
            SET status = 'deleted', subdomain = $2, updated_at = NOW()
            WHERE id = $1
            RETURNING
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            "#,
                )
                .bind(tunnel_id)
                .bind(deleted_subdomain)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(tunnel)
    }

    pub async fn rotate_tunnel_token(
        &self,
        tunnel_id: Uuid,
        new_secret_token: &str,
    ) -> AppResult<Option<Tunnel>> {
        let tunnel = self
            .timed_query(
                "rotate_tunnel_token",
                sqlx::query_as::<_, Tunnel>(
                    r#"
            UPDATE tunnels
            SET secret_token = $2, updated_at = NOW()
            WHERE id = $1
            RETURNING
                id, owner_id, subdomain, secret_token, status,
                rate_limit_rps, rate_limit_burst,
                idle_timeout_secs, max_lifetime_secs,
                created_at, updated_at, last_connected_at
            "#,
                )
                .bind(tunnel_id)
                .bind(new_secret_token)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(tunnel)
    }

    // Authorized keys

    pub async fn add_key(&self, input: AddKeyInput) -> AppResult<AuthorizedKey> {
        let key = self
            .timed_query(
                "add_key",
                sqlx::query_as::<_, AuthorizedKey>(
                    r#"
            INSERT INTO tunnel_authorized_keys (
                tunnel_id, key_name, ssh_public_key, fingerprint, is_owner
            )
            VALUES ($1, $2, $3, $4, $5)
            RETURNING
                id, tunnel_id, key_name, ssh_public_key, fingerprint,
                is_owner, created_at, last_used_at
            "#,
                )
                .bind(input.tunnel_id)
                .bind(input.key_name)
                .bind(input.ssh_public_key)
                .bind(input.fingerprint)
                .bind(input.is_owner)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(key)
    }

    pub async fn remove_key(&self, tunnel_id: Uuid, key_id: Uuid) -> AppResult<bool> {
        let result = self
            .timed_query(
                "remove_key",
                sqlx::query(
                    r#"
            DELETE FROM tunnel_authorized_keys
            WHERE tunnel_id = $1 AND id = $2
            "#,
                )
                .bind(tunnel_id)
                .bind(key_id)
                .execute(&self.pool),
            )
            .await?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn list_keys_by_tunnel(&self, tunnel_id: Uuid) -> AppResult<Vec<AuthorizedKey>> {
        let keys = self
            .timed_query(
                "list_keys_by_tunnel",
                sqlx::query_as::<_, AuthorizedKey>(
                    r#"
            SELECT
                id, tunnel_id, key_name, ssh_public_key, fingerprint,
                is_owner, created_at, last_used_at
            FROM tunnel_authorized_keys
            WHERE tunnel_id = $1
            ORDER BY created_at ASC
            "#,
                )
                .bind(tunnel_id)
                .fetch_all(&self.pool),
            )
            .await?;

        Ok(keys)
    }

    pub async fn find_key_by_fingerprint_and_tunnel(
        &self,
        tunnel_id: Uuid,
        fingerprint: &str,
    ) -> AppResult<Option<AuthorizedKey>> {
        let key = self
            .timed_query(
                "find_key_by_fingerprint_and_tunnel",
                sqlx::query_as::<_, AuthorizedKey>(
                    r#"
            SELECT
                id, tunnel_id, key_name, ssh_public_key, fingerprint,
                is_owner, created_at, last_used_at
            FROM tunnel_authorized_keys
            WHERE tunnel_id = $1 AND fingerprint = $2
            "#,
                )
                .bind(tunnel_id)
                .bind(fingerprint)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(key)
    }

    // Connection logs

    pub async fn create_log(&self, input: CreateLogInput) -> AppResult<ConnectionLog> {
        let log = self
            .timed_query(
                "create_log",
                sqlx::query_as::<_, ConnectionLog>(
                    r#"
            INSERT INTO connection_logs (tunnel_id, key_fingerprint, client_ip)
            VALUES ($1, $2, $3::inet)
            RETURNING
                id, tunnel_id, key_fingerprint, connected_at, disconnected_at,
                client_ip::text AS client_ip, bytes_sent, bytes_received
            "#,
                )
                .bind(input.tunnel_id)
                .bind(input.key_fingerprint)
                .bind(input.client_ip)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(log)
    }

    pub async fn update_disconnect(
        &self,
        log_id: Uuid,
        bytes_sent: i64,
        bytes_received: i64,
    ) -> AppResult<Option<ConnectionLog>> {
        let log = self
            .timed_query(
                "update_disconnect",
                sqlx::query_as::<_, ConnectionLog>(
                    r#"
            UPDATE connection_logs
            SET disconnected_at = NOW(), bytes_sent = $2, bytes_received = $3
            WHERE id = $1
            RETURNING
                id, tunnel_id, key_fingerprint, connected_at, disconnected_at,
                client_ip::text AS client_ip, bytes_sent, bytes_received
            "#,
                )
                .bind(log_id)
                .bind(bytes_sent)
                .bind(bytes_received)
                .fetch_optional(&self.pool),
            )
            .await?;

        Ok(log)
    }

    pub async fn list_logs_by_tunnel(&self, tunnel_id: Uuid) -> AppResult<Vec<ConnectionLog>> {
        let logs = self
            .timed_query(
                "list_logs_by_tunnel",
                sqlx::query_as::<_, ConnectionLog>(
                    r#"
            SELECT
                id, tunnel_id, key_fingerprint, connected_at, disconnected_at,
                client_ip::text AS client_ip, bytes_sent, bytes_received
            FROM connection_logs
            WHERE tunnel_id = $1
            ORDER BY connected_at DESC
            "#,
                )
                .bind(tunnel_id)
                .fetch_all(&self.pool),
            )
            .await?;

        Ok(logs)
    }

    // Traffic stats

    pub async fn upsert_daily_stats(&self, input: UpsertDailyStatsInput) -> AppResult<TrafficStat> {
        let stat = self
            .timed_query(
                "upsert_daily_stats",
                sqlx::query_as::<_, TrafficStat>(
                    r#"
            INSERT INTO traffic_stats (
                tunnel_id, date, request_count, bytes_transferred,
                error_count, websocket_upgrades, unique_ips
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (tunnel_id, date) DO UPDATE
            SET
                request_count = traffic_stats.request_count + EXCLUDED.request_count,
                bytes_transferred = traffic_stats.bytes_transferred + EXCLUDED.bytes_transferred,
                error_count = traffic_stats.error_count + EXCLUDED.error_count,
                websocket_upgrades = traffic_stats.websocket_upgrades + EXCLUDED.websocket_upgrades,
                unique_ips = (
                    SELECT to_jsonb(array_agg(DISTINCT ip))
                    FROM jsonb_array_elements_text(
                        COALESCE(traffic_stats.unique_ips, '[]'::jsonb) ||
                        COALESCE(EXCLUDED.unique_ips, '[]'::jsonb)
                    ) AS ip
                )
            RETURNING
                id, tunnel_id, date, request_count,
                bytes_transferred, error_count, websocket_upgrades, unique_ips
            "#,
                )
                .bind(input.tunnel_id)
                .bind(input.date)
                .bind(input.request_count_inc)
                .bind(input.bytes_transferred_inc)
                .bind(input.error_count_inc)
                .bind(input.websocket_upgrades_inc)
                .bind(input.unique_ips)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(stat)
    }

    pub async fn get_stats_by_date_range(
        &self,
        tunnel_id: Uuid,
        start: NaiveDate,
        end: NaiveDate,
    ) -> AppResult<Vec<TrafficStat>> {
        let stats = self
            .timed_query(
                "get_stats_by_date_range",
                sqlx::query_as::<_, TrafficStat>(
                    r#"
            SELECT
                id, tunnel_id, date, request_count,
                bytes_transferred, error_count, websocket_upgrades, unique_ips
            FROM traffic_stats
            WHERE tunnel_id = $1
              AND date >= $2
              AND date <= $3
            ORDER BY date ASC
            "#,
                )
                .bind(tunnel_id)
                .bind(start)
                .bind(end)
                .fetch_all(&self.pool),
            )
            .await?;

        Ok(stats)
    }

    // IP blocks

    pub async fn block_ip(&self, input: BlockIpInput) -> AppResult<IpBlock> {
        let block = self
            .timed_query(
                "block_ip",
                sqlx::query_as::<_, IpBlock>(
                    r#"
            INSERT INTO ip_blocks (ip_address, reason, violation_count, expires_at)
            VALUES ($1::inet, $2, $3, $4)
            ON CONFLICT (ip_address) DO UPDATE
            SET
                reason = EXCLUDED.reason,
                violation_count = EXCLUDED.violation_count,
                blocked_at = NOW(),
                expires_at = EXCLUDED.expires_at
            RETURNING
                id,
                ip_address::text AS ip_address,
                reason,
                violation_count,
                blocked_at,
                expires_at
            "#,
                )
                .bind(input.ip_address)
                .bind(input.reason)
                .bind(input.violation_count)
                .bind(input.expires_at)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(block)
    }

    pub async fn unblock_ip(&self, ip_address: &str) -> AppResult<bool> {
        let result = self
            .timed_query(
                "unblock_ip",
                sqlx::query(
                    r#"
            DELETE FROM ip_blocks
            WHERE ip_address = $1::inet
            "#,
                )
                .bind(ip_address)
                .execute(&self.pool),
            )
            .await?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn is_ip_blocked(&self, ip_address: &str) -> AppResult<bool> {
        let is_blocked = self
            .timed_query(
                "is_ip_blocked",
                sqlx::query_scalar::<_, bool>(
                    r#"
            SELECT EXISTS (
                SELECT 1
                FROM ip_blocks
                WHERE ip_address = $1::inet AND expires_at > NOW()
            )
            "#,
                )
                .bind(ip_address)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(is_blocked)
    }

    pub async fn cleanup_expired_blocks(&self) -> AppResult<u64> {
        let result = self
            .timed_query(
                "cleanup_expired_blocks",
                sqlx::query(
                    r#"
            DELETE FROM ip_blocks
            WHERE expires_at <= NOW()
            "#,
                )
                .execute(&self.pool),
            )
            .await?;

        Ok(result.rows_affected())
    }

    // Reserved subdomains

    pub async fn is_reserved(&self, subdomain: &str) -> AppResult<bool> {
        let exists = self
            .timed_query(
                "is_reserved",
                sqlx::query_scalar::<_, bool>(
                    r#"
            SELECT EXISTS (
                SELECT 1 FROM reserved_subdomains WHERE subdomain = $1
            )
            "#,
                )
                .bind(subdomain)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(exists)
    }

    pub async fn add_reserved(
        &self,
        subdomain: &str,
        reason: &str,
    ) -> AppResult<ReservedSubdomain> {
        let reserved = self
            .timed_query(
                "add_reserved",
                sqlx::query_as::<_, ReservedSubdomain>(
                    r#"
            INSERT INTO reserved_subdomains (subdomain, reason)
            VALUES ($1, $2)
            ON CONFLICT (subdomain) DO UPDATE
            SET reason = EXCLUDED.reason
            RETURNING subdomain, reason, created_at
            "#,
                )
                .bind(subdomain)
                .bind(reason)
                .fetch_one(&self.pool),
            )
            .await?;

        Ok(reserved)
    }

    pub async fn remove_reserved(&self, subdomain: &str) -> AppResult<bool> {
        let result = self
            .timed_query(
                "remove_reserved",
                sqlx::query(
                    r#"
            DELETE FROM reserved_subdomains
            WHERE subdomain = $1
            "#,
                )
                .bind(subdomain)
                .execute(&self.pool),
            )
            .await?;

        Ok(result.rows_affected() == 1)
    }
}

fn build_deleted_subdomain_label(tunnel_id: Uuid) -> String {
    format!("z{tunnel_id}-deleted")
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::build_deleted_subdomain_label;
    use crate::tunnel::subdomain::validate_subdomain;

    #[test]
    fn test_deleted_subdomain_label_is_valid_and_unique() {
        let first = build_deleted_subdomain_label(Uuid::from_u128(1));
        let second = build_deleted_subdomain_label(Uuid::from_u128(2));

        assert_ne!(first, second);
        assert!(first.len() <= 63);
        assert!(validate_subdomain(&first).is_ok());
        assert!(validate_subdomain(&second).is_ok());
    }
}
