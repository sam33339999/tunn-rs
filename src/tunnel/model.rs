use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TunnelStatus {
    Active,
    Paused,
    Deleted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TunnelMetadata {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub subdomain: String,
    pub status: TunnelStatus,
    pub created_at: DateTime<Utc>,
}
