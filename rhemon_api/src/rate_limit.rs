// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    collections::HashMap,
    hash::Hash,
    net::{IpAddr, Ipv6Addr},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

const MAX_TRACKED_CLIENTS: usize = 100_000;
const IPV6_CLIENT_PREFIX_MASK: u128 = !0 << 64;

pub struct RateLimiter<K = IpAddr> {
    max_requests: u32,
    window: Duration,
    capacity: usize,
    overflow: Overflow,
    windows: Mutex<HashMap<K, RequestWindow>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overflow {
    Reject,
    Admit,
}

struct RequestWindow {
    started_at: Instant,
    requests: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimited {
    pub retry_after: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateQuota {
    pub limit: u32,
    pub remaining: u32,
    pub reset_after: Duration,
}

impl<K: Hash + Eq> RateLimiter<K> {
    pub fn new(max_requests: u32, window: Duration) -> Self {
        Self::with_capacity(max_requests, window, MAX_TRACKED_CLIENTS)
    }

    fn with_capacity(max_requests: u32, window: Duration, capacity: usize) -> Self {
        Self {
            max_requests,
            window,
            capacity,
            overflow: Overflow::Reject,
            windows: Mutex::new(HashMap::new()),
        }
    }

    pub fn admitting_untracked_keys_when_full(self) -> Self {
        Self {
            overflow: Overflow::Admit,
            ..self
        }
    }

    pub fn record_key(&self, key: K) -> Result<(), RateLimited> {
        self.record_key_at(key, Instant::now()).map(drop)
    }

    pub fn record_key_with_quota(&self, key: K) -> Result<RateQuota, RateLimited> {
        self.record_key_at(key, Instant::now())
    }

    pub fn check_key(&self, key: &K) -> Result<(), RateLimited> {
        let now = Instant::now();
        let windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        match windows.get(key) {
            Some(window)
                if now.duration_since(window.started_at) < self.window
                    && window.requests >= self.max_requests =>
            {
                Err(RateLimited {
                    retry_after: self
                        .window
                        .saturating_sub(now.duration_since(window.started_at)),
                })
            }
            _ => Ok(()),
        }
    }

    fn record_key_at(&self, key: K, now: Instant) -> Result<RateQuota, RateLimited> {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);

        if !windows.contains_key(&key) && windows.len() >= self.capacity {
            windows.retain(|_, window| now.duration_since(window.started_at) < self.window);
            if windows.len() >= self.capacity {
                return match self.overflow {
                    Overflow::Reject => Err(RateLimited {
                        retry_after: self.window,
                    }),
                    Overflow::Admit => Ok(RateQuota {
                        limit: self.max_requests,
                        remaining: self.max_requests,
                        reset_after: self.window,
                    }),
                };
            }
        }

        let window = windows.entry(key).or_insert(RequestWindow {
            started_at: now,
            requests: 0,
        });
        let elapsed = now.duration_since(window.started_at);
        if elapsed >= self.window {
            *window = RequestWindow {
                started_at: now,
                requests: 0,
            };
        } else if window.requests >= self.max_requests {
            return Err(RateLimited {
                retry_after: self.window.saturating_sub(elapsed),
            });
        }

        window.requests += 1;
        Ok(RateQuota {
            limit: self.max_requests,
            remaining: self.max_requests.saturating_sub(window.requests),
            reset_after: self
                .window
                .saturating_sub(now.duration_since(window.started_at)),
        })
    }
}

impl RateLimiter<IpAddr> {
    pub fn record_request(&self, client: IpAddr) -> Result<(), RateLimited> {
        self.record_request_at(client, Instant::now())
    }

    pub fn check_request(&self, client: IpAddr) -> Result<(), RateLimited> {
        self.check_key(&rate_limit_key(client))
    }

    fn record_request_at(&self, client: IpAddr, now: Instant) -> Result<(), RateLimited> {
        self.record_key_at(rate_limit_key(client), now).map(drop)
    }
}

fn rate_limit_key(client: IpAddr) -> IpAddr {
    match client.to_canonical() {
        IpAddr::V6(address) => IpAddr::V6(Ipv6Addr::from_bits(
            address.to_bits() & IPV6_CLIENT_PREFIX_MASK,
        )),
        address => address,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(60);

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    #[test]
    fn allows_requests_up_to_the_limit() {
        let limiter = RateLimiter::new(2, WINDOW);
        let now = Instant::now();

        assert!(limiter.record_request_at(ip("198.51.100.7"), now).is_ok());
        assert!(limiter.record_request_at(ip("198.51.100.7"), now).is_ok());
        assert_eq!(
            limiter.record_request_at(ip("198.51.100.7"), now + Duration::from_secs(20)),
            Err(RateLimited {
                retry_after: Duration::from_secs(40)
            })
        );
    }

    #[test]
    fn tracks_clients_separately() {
        let limiter = RateLimiter::new(1, WINDOW);
        let now = Instant::now();

        assert!(limiter.record_request_at(ip("198.51.100.7"), now).is_ok());
        assert!(limiter.record_request_at(ip("198.51.100.8"), now).is_ok());
        assert!(limiter.record_request_at(ip("198.51.100.7"), now).is_err());
    }

    #[test]
    fn starts_a_new_window_after_expiry() {
        let limiter = RateLimiter::new(1, WINDOW);
        let now = Instant::now();

        assert!(limiter.record_request_at(ip("198.51.100.7"), now).is_ok());
        assert!(
            limiter
                .record_request_at(ip("198.51.100.7"), now + WINDOW)
                .is_ok()
        );
    }

    #[test]
    fn groups_ipv6_clients_by_64_bit_prefix() {
        let limiter = RateLimiter::new(1, WINDOW);
        let now = Instant::now();

        assert!(
            limiter
                .record_request_at(ip("2001:db8:1:2::1"), now)
                .is_ok()
        );
        assert!(
            limiter
                .record_request_at(ip("2001:db8:1:2:ffff::9"), now)
                .is_err()
        );
        assert!(
            limiter
                .record_request_at(ip("2001:db8:1:3::1"), now)
                .is_ok()
        );
    }

    #[test]
    fn treats_ipv4_mapped_addresses_as_ipv4() {
        let limiter = RateLimiter::new(1, WINDOW);
        let now = Instant::now();

        assert!(limiter.record_request_at(ip("198.51.100.7"), now).is_ok());
        assert!(
            limiter
                .record_request_at(ip("::ffff:198.51.100.7"), now)
                .is_err()
        );
    }

    #[test]
    fn reports_the_remaining_quota() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));

        let first = limiter.record_key_with_quota("jane").unwrap();
        assert_eq!((first.limit, first.remaining), (2, 1));
        assert!(first.reset_after <= Duration::from_secs(60));
        let second = limiter.record_key_with_quota("jane").unwrap();
        assert_eq!(second.remaining, 0);
        assert!(limiter.record_key_with_quota("jane").is_err());
    }

    #[test]
    fn checks_without_recording() {
        let limiter = RateLimiter::new(1, Duration::from_secs(60));

        assert!(limiter.check_request(ip("192.0.2.1")).is_ok());
        assert!(limiter.check_request(ip("192.0.2.1")).is_ok());
        limiter.record_request(ip("192.0.2.1")).unwrap();
        assert!(limiter.check_request(ip("192.0.2.1")).is_err());
        assert!(limiter.check_request(ip("192.0.2.2")).is_ok());
    }

    #[test]
    fn limits_arbitrary_keys() {
        let limiter = RateLimiter::new(1, WINDOW);
        let now = Instant::now();

        assert!(limiter.record_key_at("jane", now).is_ok());
        assert!(limiter.record_key_at("john", now).is_ok());
        assert!(limiter.record_key_at("jane", now).is_err());
    }

    #[test]
    fn bounds_the_number_of_tracked_clients() {
        let limiter = RateLimiter::with_capacity(5, WINDOW, 2);
        let now = Instant::now();

        assert!(limiter.record_request_at(ip("198.51.100.1"), now).is_ok());
        assert!(limiter.record_request_at(ip("198.51.100.2"), now).is_ok());
        assert!(limiter.record_request_at(ip("198.51.100.3"), now).is_err());
        assert!(limiter.record_request_at(ip("198.51.100.1"), now).is_ok());

        let later = now + WINDOW;
        assert!(limiter.record_request_at(ip("198.51.100.3"), later).is_ok());
        assert!(limiter.windows.lock().unwrap().len() <= 2);
    }

    #[test]
    fn admits_untracked_keys_when_full_if_configured() {
        let limiter = RateLimiter::with_capacity(1, WINDOW, 1).admitting_untracked_keys_when_full();
        let now = Instant::now();

        assert!(limiter.record_key_at("jane", now).is_ok());
        assert!(limiter.record_key_at("john", now).is_ok());
        assert!(limiter.record_key_at("john", now).is_ok());
        assert!(limiter.record_key_at("jane", now).is_err());
        assert_eq!(limiter.windows.lock().unwrap().len(), 1);
    }
}
