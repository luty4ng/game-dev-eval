//! Bounded in-memory fixed-window IP rate limiter for HTTP and registration endpoints.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MAX_TRACKED_KEYS: usize = 50_000;

struct Bucket {
    window_start: Instant,
    count: u32,
}

/// Thread-safe fixed-window rate limiter keyed by client IP.
pub struct IpRateLimiter {
    window: Duration,
    max_requests: u32,
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl IpRateLimiter {
    pub fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            window,
            max_requests,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Record one request for `key`; returns `true` if allowed, `false` if rate-limited.
    pub fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut guard = self.buckets.lock().expect("rate limiter mutex poisoned");

        // Evict expired entries lazily if table grows large to bound memory usage.
        if guard.len() >= MAX_TRACKED_KEYS {
            guard.retain(|_, bucket| now.duration_since(bucket.window_start) < self.window);
        }

        if let Some(bucket) = guard.get_mut(key) {
            if now.duration_since(bucket.window_start) >= self.window {
                bucket.window_start = now;
                bucket.count = 1;
                true
            } else if bucket.count < self.max_requests {
                bucket.count += 1;
                true
            } else {
                false
            }
        } else {
            guard.insert(
                key.to_owned(),
                Bucket {
                    window_start: now,
                    count: 1,
                },
            );
            true
        }
    }
}
