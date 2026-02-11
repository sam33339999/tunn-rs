use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ServerStats {
    pub active_tunnels: usize,
    pub max_tunnels: u32,
    pub cache_entries: u64,
    pub cache_hit_ratio: f64,
}

#[derive(Default, Clone)]
pub struct StatsService;

impl StatsService {
    pub fn collect_server_stats(
        &self,
        active_tunnels: usize,
        max_tunnels: u32,
        cache_entries: u64,
        cache_hit_ratio: f64,
    ) -> ServerStats {
        ServerStats {
            active_tunnels,
            max_tunnels,
            cache_entries,
            cache_hit_ratio,
        }
    }
}
