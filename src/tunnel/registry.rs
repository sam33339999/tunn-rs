use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64},
    },
    time::Instant,
};

use tokio::sync::RwLock;

use crate::{AppError, AppResult};

#[derive(Clone)]
pub struct TunnelRegistry {
    inner: Arc<RwLock<HashMap<String, Arc<Tunnel>>>>,
    max_tunnels: u32,
}

pub struct Tunnel {
    pub subdomain: String,
    pub secret_token: String,
    pub local_port: u16,
    pub created_at: Instant,
    pub last_activity: Arc<AtomicU64>,
    pub stats: Arc<TunnelStats>,
    pub shutdown: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct TunnelStats {
    pub total_requests: AtomicU64,
    pub total_bytes_in: AtomicU64,
    pub total_bytes_out: AtomicU64,
    pub active_connections: AtomicU32,
    pub error_count: AtomicU64,
    pub websocket_upgrades: AtomicU64,
}

impl TunnelRegistry {
    pub fn new(max_tunnels: u32) -> Self {
        Self {
            inner: Arc::new(RwLock::new(HashMap::new())),
            max_tunnels,
        }
    }

    pub async fn register(&self, tunnel: Tunnel) -> AppResult<()> {
        let mut tunnels = self.inner.write().await;
        if tunnels.len() as u32 >= self.max_tunnels {
            return Err(AppError::MaxTunnelsReached);
        }
        tunnels.insert(tunnel.subdomain.clone(), Arc::new(tunnel));
        Ok(())
    }

    pub async fn remove(&self, subdomain: &str) -> Option<Arc<Tunnel>> {
        self.inner.write().await.remove(subdomain)
    }

    pub async fn get(&self, subdomain: &str) -> Option<Arc<Tunnel>> {
        self.inner.read().await.get(subdomain).cloned()
    }

    pub async fn count(&self) -> usize {
        self.inner.read().await.len()
    }

    pub async fn list_all(&self) -> Vec<Arc<Tunnel>> {
        self.inner.read().await.values().cloned().collect()
    }
}
