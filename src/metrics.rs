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
/// assert!(registry.decrement_concurrent());
/// assert_eq!(registry.concurrent_requests(), 0);
///
/// // Nothing in flight, so nothing to take away.
/// assert!(!registry.decrement_concurrent());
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

    /// Atomically decrement the concurrent request counter.
    ///
    /// Returns whether there was anything in flight to decrement. A
    /// `false` is a decrement with no matching
    /// [`increment_concurrent`](MetricsRegistry::increment_concurrent),
    /// and the gauge stays at zero rather than wrapping to `u64::MAX`.
    pub fn decrement_concurrent(&self) -> bool {
        let mut current = self.concurrent_requests.load(Ordering::Relaxed);
        loop {
            let Some(next) = current.checked_sub(1) else {
                return false;
            };
            match self.concurrent_requests.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return true,
                Err(seen) => current = seen,
            }
        }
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

/// Escape a label value the way the text exposition format wants it.
///
/// A backslash, a double quote and a line feed are the three characters
/// that would otherwise end the value early or end the line.
fn escape_label(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out
}

/// Render all metrics as Prometheus text format
///
/// Renders [`GLOBAL_METRICS`], not a registry you pass in. Four series,
/// each with its own `# HELP` and `# TYPE` and all of its samples
/// together, which is the grouping the text exposition format asks for:
///
/// ```prometheus
/// # HELP toxi_requests_total Requests per route, by outcome
/// # TYPE toxi_requests_total counter
/// toxi_requests_total{path="/api/status",result="success"} 40
/// toxi_requests_total{path="/api/status",result="error"} 2
/// ```
///
/// then `toxi_request_duration_ms`, `toxi_request_count`, and one
/// `toxi_requests_concurrent` gauge for the process.
///
/// `toxi_request_duration_ms` is declared a counter, because it is a
/// running total and not an average. Divide it by `toxi_request_count`
/// over the same window for a mean.
///
/// Label values are escaped, so a key holding a quote, a backslash or a
/// newline still renders as one parseable sample on one line.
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
/// assert!(body.contains("# TYPE toxi_request_duration_ms counter"));
/// assert!(body.contains("# TYPE toxi_requests_concurrent gauge"));
/// ```
pub fn render_prometheus() -> String {
    let concurrent = GLOBAL_METRICS.concurrent_requests();
    let series: Vec<(String, (u64, u64, u64, u64))> = GLOBAL_METRICS
        .get_snapshot()
        .into_iter()
        .map(|(path, counts)| (escape_label(&path), counts))
        .collect();

    let mut output = String::new();

    output.push_str("# HELP toxi_requests_total Requests per route, by outcome\n");
    output.push_str("# TYPE toxi_requests_total counter\n");
    for (path, (_, success, errors, _)) in &series {
        output.push_str(&format!(
            "toxi_requests_total{{path=\"{}\",result=\"success\"}} {}\n",
            path, success
        ));
        output.push_str(&format!(
            "toxi_requests_total{{path=\"{}\",result=\"error\"}} {}\n",
            path, errors
        ));
    }

    output.push_str("# HELP toxi_request_duration_ms Time spent in a route, summed, in milliseconds\n");
    output.push_str("# TYPE toxi_request_duration_ms counter\n");
    for (path, (_, _, _, duration)) in &series {
        output.push_str(&format!(
            "toxi_request_duration_ms{{path=\"{}\"}} {}\n",
            path, duration
        ));
    }

    output.push_str("# HELP toxi_request_count Requests per route, both outcomes\n");
    output.push_str("# TYPE toxi_request_count counter\n");
    for (path, (count, _, _, _)) in &series {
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

#[cfg(test)]
mod exposition {
    use super::*;

    #[test]
    fn a_label_value_with_a_quote_is_escaped() {
        let key = r#"/odd"key\with
newline"#;
        GLOBAL_METRICS.record_request(key, 1, true);
        let body = render_prometheus();

        let line = body
            .lines()
            .find(|l| l.starts_with("toxi_requests_total{path=\"/odd"))
            .expect("the key was recorded");
        assert!(
            line.contains(r#"path="/odd\"key\\with\nnewline""#),
            "unparseable label: {line}"
        );
        // One sample per line, whatever the key held.
        assert_eq!(body.lines().filter(|l| l.contains("/odd")).count(), 4);
    }

    #[test]
    fn every_series_declares_itself() {
        GLOBAL_METRICS.record_request("/declared", 1, true);
        let body = render_prometheus();

        for series in [
            "toxi_requests_total",
            "toxi_request_duration_ms",
            "toxi_request_count",
            "toxi_requests_concurrent",
        ] {
            assert!(body.contains(&format!("# HELP {series} ")), "no HELP for {series}");
            assert!(body.contains(&format!("# TYPE {series} ")), "no TYPE for {series}");
        }

        assert!(body.contains("# TYPE toxi_request_duration_ms counter"));
        assert!(body.contains("# TYPE toxi_requests_concurrent gauge"));
    }
}

#[cfg(test)]
mod gauge {
    use super::*;

    #[test]
    fn an_unpaired_decrement_does_not_wrap() {
        let registry = MetricsRegistry::new();
        assert!(!registry.decrement_concurrent(), "there was nothing in flight");
        assert_eq!(registry.concurrent_requests(), 0);
    }

    #[test]
    fn a_paired_decrement_still_works() {
        let registry = MetricsRegistry::new();
        registry.increment_concurrent();
        registry.increment_concurrent();
        assert!(registry.decrement_concurrent());
        assert_eq!(registry.concurrent_requests(), 1);
    }
}
