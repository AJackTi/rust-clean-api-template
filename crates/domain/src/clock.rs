//! Time port used by use cases and adapters.

use time::OffsetDateTime;

/// Time source port.
///
/// Use cases depend on this trait instead of calling `OffsetDateTime::now_utc()` directly so
/// that tests can inject a deterministic clock.
pub trait Clock: Send + Sync {
    /// Returns the current UTC time.
    fn now(&self) -> OffsetDateTime;
}
