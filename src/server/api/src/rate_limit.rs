// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! In-memory sign-in rate limit: fixed windows of attempts, counted per client
//! address, per address and e-mail address together, and per e-mail address
//! across all addresses. An attempt is counted when it starts, under the same
//! lock as the check, so concurrent guesses cannot all slip through; one that
//! succeeds is given back. State is per process and resets on restart, which
//! is acceptable for a single-instance deployment.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub window: Duration,
    /// Attempts from one client address, whatever the account.
    pub per_ip: u32,
    /// Attempts at one account from one address.
    pub per_ip_email: u32,
    /// Attempts at one account from all addresses together: high enough that
    /// nobody locks a known user out from one address.
    pub per_email: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            window: Duration::from_secs(15 * 60),
            per_ip: 30,
            per_ip_email: 5,
            per_email: 50,
        }
    }
}

impl Limits {
    /// Password reset e-mails: a few an hour for one address, so nobody's
    /// inbox is flooded, and some more from one client.
    pub const RESETS: Self = Self {
        window: Duration::from_secs(60 * 60),
        per_ip: 20,
        per_ip_email: 3,
        per_email: 5,
    };
}

#[derive(Debug)]
struct Window {
    started: Instant,
    attempts: u32,
}

/// An attempt that was counted; give it back with [`LoginLimiter::succeeded`].
#[derive(Debug)]
#[must_use = "a successful attempt is given back with LoginLimiter::succeeded"]
pub struct Attempt {
    keys: [String; 3],
    started: Instant,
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

    fn keys(ip: Option<IpAddr>, email: &str) -> [(String, u8); 3] {
        let ip = ip.map_or_else(|| "unknown".to_owned(), |ip| ip.to_string());
        let email = email.trim().to_lowercase();
        [
            (format!("ip:{ip}"), 0),
            (format!("ip+email:{ip} {email}"), 1),
            (format!("email:{email}"), 2),
        ]
    }

    fn limit(&self, kind: u8) -> u32 {
        match kind {
            0 => self.limits.per_ip,
            1 => self.limits.per_ip_email,
            _ => self.limits.per_email,
        }
    }

    /// Checks every limit and, if none is reached, counts the attempt against
    /// all of them. `Err(retry_after_secs)` if one is reached; nothing is
    /// counted then.
    pub fn attempt(&self, ip: Option<IpAddr>, email: &str) -> Result<Attempt, u64> {
        self.attempt_at(Instant::now(), ip, email)
    }

    fn attempt_at(&self, now: Instant, ip: Option<IpAddr>, email: &str) -> Result<Attempt, u64> {
        let window = self.limits.window;
        let mut windows = self.windows.lock().unwrap_or_else(|p| p.into_inner());
        let keys = Self::keys(ip, email);
        for (key, kind) in &keys {
            if let Some(w) = windows.get(key) {
                let elapsed = now.saturating_duration_since(w.started);
                if elapsed < window && w.attempts >= self.limit(*kind) {
                    return Err((window - elapsed).as_secs().max(1));
                }
            }
        }
        if windows.len() >= MAX_ENTRIES {
            windows.retain(|_, w| now.saturating_duration_since(w.started) < window);
        }
        for (key, _) in &keys {
            let w = windows.entry(key.clone()).or_insert(Window {
                started: now,
                attempts: 0,
            });
            if now.saturating_duration_since(w.started) >= window {
                *w = Window {
                    started: now,
                    attempts: 0,
                };
            }
            w.attempts += 1;
        }
        let [(a, _), (b, _), (c, _)] = keys;
        Ok(Attempt {
            keys: [a, b, c],
            started: now,
        })
    }

    /// The attempt succeeded: it no longer counts. A window that started
    /// after the attempt (the old one ran out) is left alone.
    pub fn succeeded(&self, attempt: Attempt) {
        let mut windows = self.windows.lock().unwrap_or_else(|p| p.into_inner());
        for key in &attempt.keys {
            if let Some(w) = windows.get_mut(key)
                && w.started <= attempt.started
            {
                w.attempts = w.attempts.saturating_sub(1);
            }
        }
    }
}

/// Password reveals and one-time codes: at most `limit` per user per window,
/// the two together. In memory, like [`LoginLimiter`].
#[derive(Debug)]
pub struct RevealLimiter {
    limit: u32,
    window: Duration,
    users: Mutex<HashMap<model::UserId, RevealWindow>>,
}

#[derive(Debug)]
struct RevealWindow {
    started: Instant,
    count: u32,
    /// The refusal in this window has been audited.
    reported: bool,
}

/// What [`RevealLimiter::check`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reveal {
    Allowed,
    /// Over the limit: `report` is true for the first refusal of the window,
    /// the one to audit. `retry_after` is in seconds.
    Throttled {
        report: bool,
        retry_after: u64,
    },
}

impl Default for RevealLimiter {
    fn default() -> Self {
        Self::new(60, Duration::from_secs(60))
    }
}

impl RevealLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            limit,
            window,
            users: Mutex::new(HashMap::new()),
        }
    }

    /// Counts a reveal by `user`, unless they are over the limit.
    pub fn check(&self, user: model::UserId) -> Reveal {
        self.check_at(Instant::now(), user)
    }

    fn check_at(&self, now: Instant, user: model::UserId) -> Reveal {
        let window = self.window;
        let mut users = self.users.lock().unwrap_or_else(|p| p.into_inner());
        if users.len() >= MAX_ENTRIES {
            users.retain(|_, w| now.saturating_duration_since(w.started) < window);
        }
        let w = users.entry(user).or_insert(RevealWindow {
            started: now,
            count: 0,
            reported: false,
        });
        let elapsed = now.saturating_duration_since(w.started);
        if elapsed >= window {
            *w = RevealWindow {
                started: now,
                count: 0,
                reported: false,
            };
        }
        if w.count >= self.limit {
            let report = !w.reported;
            w.reported = true;
            let retry_after = (window - now.saturating_duration_since(w.started))
                .as_secs()
                .max(1);
            return Reveal::Throttled {
                report,
                retry_after,
            };
        }
        w.count += 1;
        Reveal::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limiter() -> LoginLimiter {
        LoginLimiter::new(Limits {
            window: Duration::from_secs(60),
            per_ip: 6,
            per_ip_email: 2,
            per_email: 4,
        })
    }

    fn ip(n: u8) -> Option<IpAddr> {
        Some(IpAddr::from([192, 0, 2, n]))
    }

    #[test]
    fn a_pair_locks_after_its_limit_and_the_window_expires() {
        let l = limiter();
        let t0 = Instant::now();
        assert!(l.attempt_at(t0, ip(1), "a@x").is_ok());
        assert!(l.attempt_at(t0, ip(1), "A@X ").is_ok());
        let retry = l.attempt_at(t0, ip(1), "a@x").unwrap_err();
        assert!(retry > 0 && retry <= 60);
        // Another account from the same address, and the same account from
        // another address, still go through.
        assert!(l.attempt_at(t0, ip(1), "b@x").is_ok());
        assert!(l.attempt_at(t0, ip(2), "a@x").is_ok());
        // After the window, the lock is gone.
        assert!(
            l.attempt_at(t0 + Duration::from_secs(61), ip(1), "a@x")
                .is_ok()
        );
    }

    #[test]
    fn refused_attempts_are_not_counted() {
        let l = limiter();
        let t0 = Instant::now();
        let _ = l.attempt_at(t0, ip(1), "a@x").unwrap();
        let _ = l.attempt_at(t0, ip(1), "a@x").unwrap();
        for _ in 0..10 {
            assert!(l.attempt_at(t0, ip(1), "a@x").is_err());
        }
        // The address has used 2 of its 6, not 12.
        for e in ["b@x", "c@x", "d@x", "e@x"] {
            assert!(l.attempt_at(t0, ip(1), e).is_ok(), "{e}");
        }
        assert!(l.attempt_at(t0, ip(1), "f@x").is_err());
    }

    #[test]
    fn an_account_locks_across_addresses_at_its_own_limit() {
        let l = limiter();
        let t0 = Instant::now();
        for n in 1..=4 {
            let _ = l.attempt_at(t0, ip(n), "a@x").unwrap();
        }
        assert!(l.attempt_at(t0, ip(9), "a@x").is_err());
        assert!(l.attempt_at(t0, ip(9), "b@x").is_ok());
    }

    #[test]
    fn an_address_locks_across_accounts() {
        let l = limiter();
        let t0 = Instant::now();
        for e in ["a@x", "b@x", "c@x", "d@x", "e@x", "f@x"] {
            let _ = l.attempt_at(t0, ip(3), e).unwrap();
        }
        assert!(l.attempt_at(t0, ip(3), "fresh@x").is_err());
        assert!(l.attempt_at(t0, ip(4), "fresh@x").is_ok());
    }

    #[test]
    fn success_gives_the_attempt_back() {
        let l = limiter();
        let first = l.attempt(ip(5), "a@x").unwrap();
        let _ = l.attempt(ip(5), "a@x").unwrap();
        assert!(l.attempt(ip(5), "a@x").is_err());
        l.succeeded(first);
        let again = l.attempt(ip(5), "a@x").unwrap();
        assert!(l.attempt(ip(5), "a@x").is_err());
        l.succeeded(again);
    }

    #[test]
    fn reveals_are_limited_per_user_and_reported_once_a_window() {
        let limiter = RevealLimiter::new(3, Duration::from_secs(60));
        let (ada, grace) = (model::UserId::new(), model::UserId::new());
        let t = Instant::now();
        for _ in 0..3 {
            assert_eq!(limiter.check_at(t, ada), Reveal::Allowed);
        }
        assert_eq!(
            limiter.check_at(t, ada),
            Reveal::Throttled {
                report: true,
                retry_after: 60
            }
        );
        assert_eq!(
            limiter.check_at(t + Duration::from_secs(30), ada),
            Reveal::Throttled {
                report: false,
                retry_after: 30
            }
        );
        assert_eq!(limiter.check_at(t, grace), Reveal::Allowed);
        // A new window: allowed again, and a later refusal is reported again.
        let later = t + Duration::from_secs(61);
        for _ in 0..3 {
            assert_eq!(limiter.check_at(later, ada), Reveal::Allowed);
        }
        assert!(matches!(
            limiter.check_at(later, ada),
            Reveal::Throttled { report: true, .. }
        ));
    }
}
