//! Request-level metrics registry
//!
//! Tracks request counts, success/error rates, and total duration per route.
//! Uses lock-free atomics for hot-path counters and a `RwLock` for route registration.
//!
//! # Examples
//!
//! ```rust
//! use toxi_utils::metrics::MetricsRegistry;
//!
//! let registry = MetricsRegistry::new();
//! registry.record_request("/health", 5, true);
//! let snapshot = registry.get_snapshot();
//! assert_eq!(*snapshot.get("/health").unwrap(), (1, 1, 0, 5));
//! ```

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::collections::HashMap;
use parking_lot::RwLock;
use once_cell::sync::Lazy;

/// Metrics tracked per route path
///
/// Fields use `AtomicU64` so recording metrics never blocks concurrent requests.
///
/// ```rust
/// use toxi_utils::metrics::RouteMetrics;
///
/// let m = RouteMetrics::default();
/// m.request_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
/// assert_eq!(m.request_count.load(std::sync::atomic::Ordering::Relaxed), 1);
/// ```
#[derive(Debug, Default)]
pub struct RouteMetrics {
    pub request_count: AtomicU64,
    pub success_count: AtomicU64,
    pub error_count: AtomicU64,
    pub total_duration_ms: AtomicU64,
}

/// How many distinct keys the registry will track.
///
/// The key is whatever the caller passes, and the middleware passes the
/// request path. A path carries ids, and a scanner carries whatever it likes,
/// so without a ceiling the map grows for the life of the process and every
/// new key takes the write lock across all cores. Past this many keys the
/// rest are counted together under [`OTHER_ROUTES`], which keeps the totals
/// honest while the memory stops growing.
pub const MAX_TRACKED_ROUTES: usize = 1024;

/// Where requests go once [`MAX_TRACKED_ROUTES`] distinct keys are known.
///
/// ```rust
/// use toxi_utils::metrics::{MetricsRegistry, MAX_TRACKED_ROUTES, OTHER_ROUTES};
///
/// let registry = MetricsRegistry::new();
/// for i in 0..(MAX_TRACKED_ROUTES + 10) {
///     registry.record_request(&format!("/scan/{i}"), 1, true);
/// }
///
/// let snapshot = registry.get_snapshot();
/// assert!(snapshot.contains_key(OTHER_ROUTES));
/// assert!(snapshot.len() <= MAX_TRACKED_ROUTES + 1);
/// ```
pub const OTHER_ROUTES: &str = "<other>";

/// Global registry for all monitored performance metrics
///
/// Provides concurrent access to per-route counters and a global
/// concurrent-request gauge. Keys are whatever the caller passes; the
/// registry holds at most [`MAX_TRACKED_ROUTES`] of them and counts the
/// rest under [`OTHER_ROUTES`].
///
/// ```rust
/// use toxi_utils::metrics::MetricsRegistry;
///
/// let registry = MetricsRegistry::new();
/// registry.increment_concurrent();
/// registry.record_request("/api/data", 42, true);
/// registry.decrement_concurrent();
/// assert_eq!(registry.concurrent_requests(), 0);
/// ```
#[derive(Debug)]
pub struct MetricsRegistry {
    concurrent_requests: AtomicU64,
    route_metrics: RwLock<HashMap<String, Arc<RouteMetrics>>>,
}

impl Default for MetricsRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricsRegistry {
    /// Create an empty `MetricsRegistry` with no route metrics registered
    pub fn new() -> Self {
        Self {
            concurrent_requests: AtomicU64::new(0),
            route_metrics: RwLock::new(HashMap::new()),
        }
    }

    /// Atomically increment the concurrent request counter
    ///
    /// Pair every call with [`MetricsRegistry::decrement_concurrent`] on
    /// every exit path, error included, or the gauge drifts upward and
    /// never comes back down.
    pub fn increment_concurrent(&self) {
        self.concurrent_requests.fetch_add(1, Ordering::Relaxed);
    }

    /// Atomically decrement the concurrent request counter
    ///
    /// Decrementing past zero wraps, because the counter is a `u64`.
    pub fn decrement_concurrent(&self) {
        self.concurrent_requests.fetch_sub(1, Ordering::Relaxed);
    }

    /// Read the current concurrent request count
    ///
    /// ```rust
    /// use toxi_utils::metrics::MetricsRegistry;
    ///
    /// let registry = MetricsRegistry::new();
    /// assert_eq!(registry.concurrent_requests(), 0);
    /// registry.increment_concurrent();
    /// assert_eq!(registry.concurrent_requests(), 1);
    /// ```
    pub fn concurrent_requests(&self) -> u64 {
        self.concurrent_requests.load(Ordering::Relaxed)
    }

    /// Record a single request's duration and success/failure status for a route path
    ///
    /// Uses a double-checked lock pattern: tries a read-lock first, then upgrades
    /// to a write-lock only if the route does not yet exist.
    ///
    /// Pass the route pattern, `/users/{id}`, rather than the path that was
    /// asked for, `/users/4192`. The registry tracks at most
    /// [`MAX_TRACKED_ROUTES`] distinct keys and counts everything after that
    /// under [`OTHER_ROUTES`], so a key carrying ids spends the budget on
    /// them.
    ///
    /// ```rust
    /// use toxi_utils::metrics::MetricsRegistry;
    ///
    /// let registry = MetricsRegistry::new();
    /// registry.record_request("/api/health", 10, true);
    /// registry.record_request("/api/health", 20, false);
    /// let snapshot = registry.get_snapshot();
    /// let (count, success, errors, _) = snapshot.get("/api/health").unwrap();
    /// assert_eq!(*count, 2);
    /// assert_eq!(*success, 1);
    /// assert_eq!(*errors, 1);
    /// ```
    pub fn record_request(&self, path: &str, duration_ms: u64, is_success: bool) {
        let route_metric: Arc<RouteMetrics> = {
            let read = self.route_metrics.read();
            if let Some(metric) = read.get(path) {
                metric.clone()
            } else {
                drop(read);
                let mut write = self.route_metrics.write();
                // Re-check: another thread may have inserted it while the
                // read lock was being traded for the write lock.
                if let Some(metric) = write.get(path) {
                    metric.clone()
                } else if write.len() >= MAX_TRACKED_ROUTES {
                    write
                        .entry(OTHER_ROUTES.to_string())
                        .or_insert_with(|| Arc::new(RouteMetrics::default()))
                        .clone()
                } else {
                    write
                        .entry(path.to_string())
                        .or_insert_with(|| Arc::new(RouteMetrics::default()))
                        .clone()
                }
            }
        };

        route_metric.request_count.fetch_add(1, Ordering::Relaxed);
        route_metric.total_duration_ms.fetch_add(duration_ms, Ordering::Relaxed);
        if is_success {
            route_metric.success_count.fetch_add(1, Ordering::Relaxed);
        } else {
            route_metric.error_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Return a snapshot of all route metrics
    ///
    /// Returns `(request_count, success_count, error_count, total_duration_ms)` per path.
    ///
    /// ```rust
    /// use toxi_utils::metrics::MetricsRegistry;
    ///
    /// let registry = MetricsRegistry::new();
    /// registry.record_request("/a", 5, true);
    /// let snapshot = registry.get_snapshot();
    /// assert_eq!(snapshot.len(), 1);
    /// ```
    pub fn get_snapshot(&self) -> HashMap<String, (u64, u64, u64, u64)> {
        let read = self.route_metrics.read();
        read.iter()
            .map(|(path, metric): (&String, &Arc<RouteMetrics>)| {
                (
                    path.clone(),
                    (
                        metric.request_count.load(Ordering::Relaxed),
                        metric.success_count.load(Ordering::Relaxed),
                        metric.error_count.load(Ordering::Relaxed),
                        metric.total_duration_ms.load(Ordering::Relaxed),
                    ),
                )
            })
            .collect()
    }
}

/// Global singleton metrics registry for application-wide use
///
/// ```rust
/// use toxi_utils::metrics::GLOBAL_METRICS;
///
/// GLOBAL_METRICS.record_request("/health", 3, true);
/// ```
pub static GLOBAL_METRICS: Lazy<MetricsRegistry> = Lazy::new(MetricsRegistry::new);

/// Render all metrics as Prometheus text format
///
/// Renders [`GLOBAL_METRICS`], not a registry you pass in. Each key becomes
/// four lines:
///
/// ```prometheus
/// toxi_requests_total{path="/api/status",result="success"} 40
/// toxi_requests_total{path="/api/status",result="error"} 2
/// toxi_request_duration_ms{path="/api/status"} 1250
/// toxi_request_count{path="/api/status"} 42
/// ```
///
/// followed by one `toxi_requests_concurrent` gauge for the process.
/// `toxi_request_duration_ms` is a running total rather than an average, so
/// divide it by `toxi_request_count` over the same window for a mean.
///
/// Label values are written as they were recorded, with no escaping, so a
/// key holding a quote, a backslash or a newline produces text Prometheus
/// will not parse.
///
/// ```rust
/// use toxi_utils::metrics::{render_prometheus, GLOBAL_METRICS};
///
/// GLOBAL_METRICS.record_request("/doc-render-example", 3, true);
/// let body = render_prometheus();
///
/// assert!(body.contains(
///     r#"toxi_requests_total{path="/doc-render-example",result="success"}"#
/// ));
/// assert!(body.contains("toxi_requests_concurrent"));
/// ```
pub fn render_prometheus() -> String {
    let snapshot = GLOBAL_METRICS.get_snapshot();
    let concurrent = GLOBAL_METRICS.concurrent_requests();
    let mut output = String::new();

    output.push_str("# HELP toxi_requests_total Total requests per route\n");
    output.push_str("# TYPE toxi_requests_total counter\n");
    for (path, (count, success, errors, duration)) in &snapshot {
        output.push_str(&format!("toxi_requests_total{{path=\"{}\",result=\"success\"}} {}\n", path, success));
        output.push_str(&format!("toxi_requests_total{{path=\"{}\",result=\"error\"}} {}\n", path, errors));
        output.push_str(&format!("toxi_request_duration_ms{{path=\"{}\"}} {}\n", path, duration));
        output.push_str(&format!("toxi_request_count{{path=\"{}\"}} {}\n", path, count));
    }

    output.push_str("# HELP toxi_requests_concurrent Current concurrent requests\n");
    output.push_str("# TYPE toxi_requests_concurrent gauge\n");
    output.push_str(&format!("toxi_requests_concurrent {}\n", concurrent));

    output
}

#[cfg(test)]
mod registry_bounds {
    use super::*;

    #[test]
    fn distinct_paths_cannot_grow_the_map_without_end() {
        let registry = MetricsRegistry::new();
        for i in 0..(MAX_TRACKED_ROUTES * 3) {
            registry.record_request(&format!("/scan/{i}"), 1, true);
        }

        let snapshot = registry.get_snapshot();
        assert!(
            snapshot.len() <= MAX_TRACKED_ROUTES + 1,
            "registry grew to {} keys",
            snapshot.len()
        );

        // Nothing is lost: the overflow is counted, just not keyed.
        let counted: u64 = snapshot.values().map(|(count, _, _, _)| *count).sum();
        assert_eq!(counted, (MAX_TRACKED_ROUTES * 3) as u64);
        assert!(snapshot.contains_key(OTHER_ROUTES));
    }
}
