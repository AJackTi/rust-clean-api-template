//! System clock adapter.

use example_api_domain::Clock;
use time::OffsetDateTime;

/// [`Clock`] adapter backed by the operating system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
}
