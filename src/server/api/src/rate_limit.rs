// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! In-memory login rate limit: fixed windows of failed attempts, counted per
//! client IP and per e-mail address. State is per process and resets on restart,
//! which is acceptable for a single-instance deployment.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub window: Duration,
    pub per_ip: u32,
    pub per_email: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            window: Duration::from_secs(15 * 60),
            per_ip: 30,
            per_email: 5,
        }
    }
}

#[derive(Debug)]
struct Window {
    started: Instant,
    failures: u32,
}

#[derive(Debug)]
pub struct LoginLimiter {
    limits: Limits,
    windows: Mutex<HashMap<String, Window>>,
}

const MAX_ENTRIES: usize = 50_000;

impl LoginLimiter {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            windows: Mutex::new(HashMap::new()),
        }
    }

    fn keys(ip: Option<IpAddr>, email: &str) -> [(String, bool); 2] {
        let ip = ip.map_or_else(|| "unknown".to_owned(), |ip| ip.to_string());
        [
            (format!("ip:{ip}"), true),
            (format!("email:{}", email.trim().to_lowercase()), false),
        ]
    }

    /// `Err(retry_after_secs)` if either the IP or the e-mail is locked out.
    pub fn check(&self, ip: Option<IpAddr>, email: &str) -> Result<(), u64> {
        self.check_at(Instant::now(), ip, email)
    }

    fn check_at(&self, now: Instant, ip: Option<IpAddr>, email: &str) -> Result<(), u64> {
        let windows = self.windows.lock().unwrap_or_else(|p| p.into_inner());
        for (key, is_ip) in Self::keys(ip, email) {
            let limit = if is_ip {
                self.limits.per_ip
            } else {
                self.limits.per_email
            };
            if let Some(w) = windows.get(&key) {
                let elapsed = now.saturating_duration_since(w.started);
                if elapsed < self.limits.window && w.failures >= limit {
                    return Err((self.limits.window - elapsed).as_secs().max(1));
                }
            }
        }
        Ok(())
    }

    /// Counts a failed attempt against the IP and the e-mail address.
    pub fn record_failure(&self, ip: Option<IpAddr>, email: &str) {
        self.record_failure_at(Instant::now(), ip, email);
    }

    fn record_failure_at(&self, now: Instant, ip: Option<IpAddr>, email: &str) {
        let mut windows = self.windows.lock().unwrap_or_else(|p| p.into_inner());
        if windows.len() >= MAX_ENTRIES {
            let window = self.limits.window;
            windows.retain(|_, w| now.saturating_duration_since(w.started) < window);
        }
        for (key, _) in Self::keys(ip, email) {
            let w = windows.entry(key).or_insert(Window {
                started: now,
                failures: 0,
            });
            if now.saturating_duration_since(w.started) >= self.limits.window {
                *w = Window {
                    started: now,
                    failures: 0,
                };
            }
            w.failures += 1;
        }
    }

    /// Clears the e-mail counter after a successful login. The IP counter is
    /// kept, so one valid account cannot be used to reset guessing at others.
    pub fn record_success(&self, email: &str) {
        let mut windows = self.windows.lock().unwrap_or_else(|p| p.into_inner());
        windows.remove(&format!("email:{}", email.trim().to_lowercase()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limiter() -> LoginLimiter {
        LoginLimiter::new(Limits {
            window: Duration::from_secs(60),
            per_ip: 4,
            per_email: 2,
        })
    }

    #[test]
    fn email_locks_after_limit_and_window_expires() {
        let l = limiter();
        let t0 = Instant::now();
        let ip = Some("192.0.2.1".parse().unwrap());
        assert!(l.check_at(t0, ip, "a@x").is_ok());
        l.record_failure_at(t0, ip, "a@x");
        l.record_failure_at(t0, ip, "A@X ");
        let retry = l.check_at(t0, ip, "a@x").unwrap_err();
        assert!(retry > 0 && retry <= 60);
        // A different e-mail from the same IP is still allowed (IP limit is 4).
        assert!(l.check_at(t0, ip, "b@x").is_ok());
        // After the window, the lock is gone.
        assert!(l.check_at(t0 + Duration::from_secs(61), ip, "a@x").is_ok());
    }

    #[test]
    fn ip_locks_across_emails() {
        let l = limiter();
        let t0 = Instant::now();
        let ip = Some("192.0.2.2".parse().unwrap());
        for e in ["a@x", "b@x", "c@x", "d@x"] {
            l.record_failure_at(t0, ip, e);
        }
        assert!(l.check_at(t0, ip, "fresh@x").is_err());
        assert!(
            l.check_at(t0, Some("192.0.2.3".parse().unwrap()), "fresh@x")
                .is_ok()
        );
    }

    #[test]
    fn success_clears_email_counter() {
        let l = limiter();
        let ip = Some("192.0.2.4".parse().unwrap());
        l.record_failure(ip, "a@x");
        l.record_failure(ip, "a@x");
        assert!(l.check(ip, "a@x").is_err());
        l.record_success("a@x");
        assert!(l.check(ip, "a@x").is_ok());
    }
}
