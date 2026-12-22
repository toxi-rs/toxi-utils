//! # Toxi Utils
//!
//! Small helpers the rest of Toxi uses: dates, ids, string munging,
//! validation predicates and a request metrics registry. No HTTP, no async,
//! no dependency on the rest of the framework.
//!
//! ```rust
//! use toxi_utils::generate_uuid;
//!
//! let id = generate_uuid();
//! assert_eq!(id.len(), 36);
//! ```
//!
//! ## Where to look
//!
//! | Module | What is in it |
//! |---|---|
//! | [`date`] | `now`, `format_date`, `parse_date`, timestamps, `is_expired` |
//! | [`id`] | UUIDs, short ids, numeric ids |
//! | [`string`] | `slugify`, `truncate`, `capitalize`, case conversion |
//! | [`validation`] | email, URL, phone, alphanumeric and length predicates |
//! | [`metrics`] | per route counters and Prometheus rendering |
//!
//! ## What this crate is not
//!
//! The validators are predicates, not a validation framework: they answer
//! yes or no and carry no reason. [`string::random_string`],
//! [`id::generate_short_id`] and [`id::generate_numeric_id`] are for slugs,
//! fixtures and one time codes, and none of them enforces a minimum length;
//! a token that has to resist guessing belongs in
//! `toxi_security::secure_token`. Nothing here opens a socket, reads a file
//! or touches an environment variable.
//!
//! The README has the long form, including every edge the predicates have.

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeExamples;

/// Date and time utilities, `now`, `format_date`, `parse_date`, timestamps, expiry checks
///
/// ```rust
/// use toxi_utils::date::{now, unix_timestamp, is_expired};
///
/// let ts = unix_timestamp();
/// assert!(!is_expired(ts + 3600));
/// ```
pub mod date;

/// ID generation, UUIDv4, short IDs, numeric IDs
///
/// ```rust
/// use toxi_utils::id::generate_uuid;
///
/// let id = generate_uuid();
/// assert!(id.contains('-'));
/// ```
pub mod id;

/// String manipulation, slugify, truncate, capitalize, random strings, case conversion
///
/// ```rust
/// use toxi_utils::string::slugify;
///
/// assert_eq!(slugify("Hello World"), "hello-world");
/// ```
pub mod string;

/// Validation helpers, email, URL, phone, alphanumeric, length checks
///
/// ```rust
/// use toxi_utils::validation::is_email;
///
/// assert!(is_email("user@example.com"));
/// ```
pub mod validation;

pub use date::{
    now, format_date, parse_date, unix_timestamp, unix_timestamp_millis, is_expired, Duration,
};
pub use id::{generate_id, generate_uuid, generate_short_id, generate_numeric_id};
pub use string::{slugify, truncate, capitalize, random_string, camel_case, snake_case};
pub use validation::{
    is_email, is_url, is_phone, is_alphanumeric, is_numeric, min_length, max_length,
    length_between,
};

/// Request-level metrics registry, route counts, durations, error tracking
///
/// ```rust
/// use toxi_utils::metrics::{MetricsRegistry, RouteMetrics};
///
/// let registry = MetricsRegistry::new();
/// registry.record_request("/api/health", 42, true);
/// let snapshot = registry.get_snapshot();
/// assert_eq!(snapshot.get("/api/health"), Some(&(1u64, 1u64, 0u64, 42u64)));
/// ```
pub mod metrics;
pub use metrics::{GLOBAL_METRICS, MetricsRegistry, RouteMetrics, render_prometheus};
