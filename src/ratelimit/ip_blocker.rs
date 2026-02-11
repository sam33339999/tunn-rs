use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct IpBlocker {
    violations: Arc<RwLock<HashMap<String, u32>>>,
    blocks: Arc<RwLock<HashMap<String, Instant>>>,
    threshold: u32,
    block_duration: Duration,
}

impl IpBlocker {
    pub fn new(threshold: u32, block_duration: Duration) -> Self {
        Self {
            violations: Arc::new(RwLock::new(HashMap::new())),
            blocks: Arc::new(RwLock::new(HashMap::new())),
            threshold,
            block_duration,
        }
    }

    pub fn record_violation(&self, ip: &str) {
        if self.is_blocked(ip) {
            return;
        }

        let mut violations = self.violations.write().expect("rwlock poisoned");
        let count = violations.entry(ip.to_string()).or_insert(0);
        *count += 1;

        if *count >= self.threshold {
            self.blocks
                .write()
                .expect("rwlock poisoned")
                .insert(ip.to_string(), Instant::now() + self.block_duration);
            violations.remove(ip);
        }
    }

    pub fn is_blocked(&self, ip: &str) -> bool {
        let until = self
            .blocks
            .read()
            .expect("rwlock poisoned")
            .get(ip)
            .copied();

        match until {
            Some(until) if until > Instant::now() => true,
            Some(_) => {
                self.blocks.write().expect("rwlock poisoned").remove(ip);
                false
            }
            None => false,
        }
    }

    pub fn block_remaining(&self, ip: &str) -> Option<Duration> {
        let now = Instant::now();
        self.blocks
            .read()
            .expect("rwlock poisoned")
            .get(ip)
            .copied()
            .and_then(|until| until.checked_duration_since(now))
    }

    pub fn blocked_count(&self) -> usize {
        self.blocks.read().expect("rwlock poisoned").len()
    }
}
