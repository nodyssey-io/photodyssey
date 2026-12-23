//! In-memory limit on failed password sign-ins.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use jiff::{SignedDuration, Timestamp};

use crate::domain::{Clock, Username};

const WINDOW: SignedDuration = SignedDuration::from_mins(15);
pub const FAILURES_PER_ADDRESS: usize = 10;
/// Much looser than per address, so that a stranger cannot easily lock an admin out.
pub const FAILURES_PER_USERNAME: usize = 100;
/// Above this number of entries, the outdated ones are dropped.
const PRUNING_THRESHOLD: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    Address(IpAddr),
    Username(String),
}

type Failures = Arc<Mutex<HashMap<Key, Vec<Timestamp>>>>;

#[derive(Clone)]
pub struct SignInLimiter {
    failures: Failures,
    clock: Clock,
}

/// One attempt, counted as a failure unless [`Attempt::succeeded`] is called.
/// Counting before verifying stops simultaneous requests from exceeding the limit.
#[must_use]
pub struct Attempt {
    failures: Failures,
    keys: [Key; 2],
    instant: Timestamp,
}

impl Attempt {
    pub fn succeeded(self) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        for key in &self.keys {
            if let Some(instants) = failures.get_mut(key)
                && let Some(position) = instants.iter().position(|&instant| instant == self.instant)
            {
                instants.remove(position);
            }
        }
    }
}

impl SignInLimiter {
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        Self {
            failures: Failures::default(),
            clock,
        }
    }

    /// Starts an attempt, or says how many seconds to wait.
    pub fn attempt(&self, address: IpAddr, username: &str) -> Result<Attempt, u64> {
        let now = (self.clock)();
        let oldest_counted = now - WINDOW;
        let keys = [
            Key::Address(address),
            Key::Username(Username::key_of(username)),
        ];
        let limits = [FAILURES_PER_ADDRESS, FAILURES_PER_USERNAME];

        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        if failures.len() > PRUNING_THRESHOLD {
            failures.retain(|_, instants| instants.iter().any(|&i| i > oldest_counted));
        }
        let mut retry_after = None;
        for (key, limit) in keys.iter().zip(limits) {
            if let Some(instants) = failures.get_mut(key) {
                instants.retain(|&instant| instant > oldest_counted);
                if instants.len() >= limit {
                    // The oldest failure that has to expire before another attempt is allowed.
                    let blocking = instants[instants.len() - limit];
                    let wait = (blocking + WINDOW).duration_since(now).as_secs() + 1;
                    let wait = u64::try_from(wait).unwrap_or(1);
                    retry_after = retry_after.max(Some(wait));
                }
            }
        }
        if let Some(seconds) = retry_after {
            return Err(seconds);
        }
        for key in &keys {
            failures.entry(key.clone()).or_default().push(now);
        }
        Ok(Attempt {
            failures: Arc::clone(&self.failures),
            keys,
            instant: now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limiter() -> (SignInLimiter, Arc<Mutex<Timestamp>>) {
        let now = Arc::new(Mutex::new(Timestamp::UNIX_EPOCH));
        let shared = Arc::clone(&now);
        let limiter = SignInLimiter::new(Arc::new(move || *shared.lock().unwrap()));
        (limiter, now)
    }

    fn address(last: u8) -> IpAddr {
        IpAddr::from([192, 0, 2, last])
    }

    #[test]
    fn an_address_is_blocked_after_too_many_failures_until_the_window_passes() {
        let (limiter, now) = limiter();
        for _ in 0..FAILURES_PER_ADDRESS {
            assert!(limiter.attempt(address(1), "ada").is_ok());
        }
        assert_eq!(limiter.attempt(address(1), "other").err(), Some(901));
        assert!(limiter.attempt(address(2), "ada").is_ok());
        *now.lock().unwrap() += WINDOW;
        assert!(limiter.attempt(address(1), "ada").is_ok());
    }

    #[test]
    fn successes_are_not_counted() {
        let (limiter, _now) = limiter();
        for _ in 0..FAILURES_PER_ADDRESS * 3 {
            limiter.attempt(address(1), "ada").unwrap().succeeded();
        }
    }

    #[test]
    fn a_username_is_blocked_across_addresses_ignoring_case() {
        let (limiter, _now) = limiter();
        for index in 0..FAILURES_PER_USERNAME {
            let last = u8::try_from(index).unwrap();
            assert!(limiter.attempt(address(last), "ada").is_ok());
        }
        assert!(limiter.attempt(address(200), "ADA").is_err());
        assert!(limiter.attempt(address(200), "grace").is_ok());
    }
}
