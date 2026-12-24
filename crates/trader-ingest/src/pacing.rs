use std::io::{Error, ErrorKind};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub enum FeedQuota {
    Edgar,
    Finnhub,
    Tiingo,
}

impl FeedQuota {
    const fn interval(self) -> Duration {
        match self {
            Self::Edgar => Duration::from_millis(125),
            // These lower sustained rates also enforce each provider's shorter window.
            Self::Finnhub => Duration::from_secs(1),
            Self::Tiingo => Duration::from_secs(87),
        }
    }
}

/// One shared, one-token bucket per provider across all request workers.
pub struct FeedPacer {
    interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl FeedPacer {
    pub const fn new(quota: FeedQuota) -> Self {
        Self {
            interval: quota.interval(),
            last_request: Mutex::new(None),
        }
    }

    /// Call immediately before sending, including for retries and redirects.
    pub fn try_acquire(&self) -> Result<(), Error> {
        self.acquire_at(Instant::now)
    }

    fn acquire_at(&self, now: impl FnOnce() -> Instant) -> Result<(), Error> {
        let mut last = self
            .last_request
            .lock()
            .map_err(|_| Error::other("feed pacing state poisoned"))?;
        let now = now();
        if last.is_some_and(|previous| now.saturating_duration_since(previous) < self.interval) {
            return Err(Error::new(ErrorKind::WouldBlock, "feed rate limit reached"));
        }
        *last = Some(now);
        Ok(())
    }
}

pub struct EdgarUserAgent(String);

impl EdgarUserAgent {
    /// Supply the real application name and monitored operator contact.
    pub fn new(application: &str, email: &str) -> Result<Self, Error> {
        let is_token = |value: &str| {
            !value.is_empty()
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        };
        let is_mailbox = email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && local
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
                && domain.contains('.')
                && domain.split('.').all(is_token)
        });
        if !is_token(application) || !is_mailbox {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "EDGAR requires an application name and operator contact email",
            ));
        }
        Ok(Self(format!("{application}/0.1 ({email})")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_bucket_caps_each_provider_window_and_does_not_accumulate_bursts() {
        let start = Instant::now();
        for (quota, accepted_per_window, window_ms, retry_ms) in [
            (FeedQuota::Edgar, 8, 1_000, 125),
            (FeedQuota::Finnhub, 60, 60_000, 1_000),
            (FeedQuota::Tiingo, 994, 86_400_000, 87_000),
        ] {
            let pacer = FeedPacer::new(quota);
            let mut accepted = 0;
            for offset in (0..window_ms).step_by(retry_ms as usize) {
                let at = start + Duration::from_millis(offset);
                pacer.acquire_at(|| at).unwrap();
                accepted += 1;
                let early = at + Duration::from_millis(retry_ms - 1);
                assert_eq!(
                    pacer.acquire_at(|| early).unwrap_err().kind(),
                    ErrorKind::WouldBlock
                );
            }
            assert_eq!(accepted, accepted_per_window);
        }
    }

    #[test]
    fn edgar_user_agent_requires_header_safe_operator_contact() {
        assert_eq!(
            EdgarUserAgent::new("centaRadar", "operator+sec@example.test")
                .unwrap()
                .as_str(),
            "centaRadar/0.1 (operator+sec@example.test)"
        );
        assert!(EdgarUserAgent::new("centaRadar", "not-an-email").is_err());
        assert!(EdgarUserAgent::new("centaRadar\r\n", "a@example.test").is_err());
    }
}
