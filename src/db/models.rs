use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TunnelStatus {
    Active,
    Paused,
    Deleted,
}

impl TunnelStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Deleted => "deleted",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Tunnel {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub subdomain: String,
    pub secret_token: String,
    pub status: String,
    pub rate_limit_rps: Option<i32>,
    pub rate_limit_burst: Option<i32>,
    pub idle_timeout_secs: Option<i32>,
    pub max_lifetime_secs: Option<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_connected_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AuthorizedKey {
    pub id: Uuid,
    pub tunnel_id: Uuid,
    pub key_name: String,
    pub ssh_public_key: String,
    pub fingerprint: String,
    pub is_owner: bool,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ConnectionLog {
    pub id: Uuid,
    pub tunnel_id: Uuid,
    pub key_fingerprint: String,
    pub connected_at: DateTime<Utc>,
    pub disconnected_at: Option<DateTime<Utc>>,
    pub client_ip: Option<String>,
    pub bytes_sent: i64,
    pub bytes_received: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct TrafficStat {
    pub id: Uuid,
    pub tunnel_id: Uuid,
    pub date: chrono::NaiveDate,
    pub request_count: i64,
    pub bytes_transferred: i64,
    pub error_count: i64,
    pub websocket_upgrades: i64,
    pub unique_ips: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct IpBlock {
    pub id: Uuid,
    pub ip_address: String,
    pub reason: String,
    pub violation_count: i32,
    pub blocked_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ReservedSubdomain {
    pub subdomain: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}
