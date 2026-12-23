# Changelog: `toxi-utils`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-utils](https://github.com/toxi-rs/toxi-utils/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

### Fixed

- `render_prometheus` wrote label values exactly as they were recorded, so a key holding a double quote, a backslash or a newline produced text Prometheus refuses to parse, and a newline split one sample across two lines. The three characters are escaped now, as `\\`, `\"` and `\n`.
- `render_prometheus` emitted `# HELP` and `# TYPE` for two of its four series, and interleaved all four so no family's samples were together. Each of `toxi_requests_total`, `toxi_request_duration_ms`, `toxi_request_count` and `toxi_requests_concurrent` now carries its own HELP and TYPE with its samples grouped behind it. `toxi_request_duration_ms` is declared a counter: it is a monotonic total, and without a TYPE a scraper reads it as a gauge, so a dashboard graphed the running sum where it meant a rate.
- `MetricsRegistry::decrement_concurrent` used `fetch_sub`, so a decrement with no matching increment wrapped the gauge to 18446744073709551615 and the metric stayed wrong for the life of the process. It stops at zero.

### Documentation

- The README listed most of the crate's public items by name and said what three of them did. Every public item is documented now, with a runnable example and the edge that catches people next to it: the length predicates count bytes while `truncate` counts characters, `is_numeric` is ASCII digits while `is_alphanumeric` is Unicode aware, `is_url` accepts http and https and no other scheme, `parse_date` reads a naive datetime and declares it UTC, and `random_string`, `generate_short_id` and `generate_numeric_id` enforce no minimum length. 38 lines to 345, and every example in it is compiled and run as a doctest.
- The metrics registry documents the 1024 key cap `toxi-middleware` depends on: where `<other>` comes from, that totals stay honest across it, that it bounds memory and not lock traffic, and that a caller passing a request path rather than a route pattern spends the budget on ids. `MetricsRegistry`, `OTHER_ROUTES`, `concurrent_requests` and `render_prometheus` carry their own examples, and `render_prometheus` names the four series it emits and says that the duration series is a running total rather than a mean.

### Changed

- **Breaking:** `MetricsRegistry::decrement_concurrent` returns `bool` rather than `()`, which is `false` for a decrement that had nothing to take away. Calling it as a statement is unaffected.
- `serde_json`, `thiserror` and `serde` are gone from the manifest. Nothing in the crate referred to any of them, so all three were compiled into every build that depends on toxi-utils for nothing. `chrono` and `uuid` still ask for their own `serde` features, so a `Serialize` on a `DateTime` or a `Uuid` from here is unaffected.

### Security

- `MetricsRegistry::record_request` kept a process-lifetime map keyed on the request path, so a scanner grew it until the process died. Past 1024 keys the rest count together under `<other>`, which bounds the map. An unseen key still misses the read lock and takes the write lock, so the lock traffic a scanner causes is unchanged; only the growth is fixed.
