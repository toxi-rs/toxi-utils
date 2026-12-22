# Changelog: `toxi-utils`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-utils](https://github.com/toxi-rs/toxi-utils/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

### Documentation

- The README listed most of the crate's public items by name and said what three of them did. Every public item is documented now, with a runnable example and the edge that catches people next to it: the length predicates count bytes while `truncate` counts characters, `is_numeric` is ASCII digits while `is_alphanumeric` is Unicode aware, `is_url` accepts http and https and no other scheme, `parse_date` reads a naive datetime and declares it UTC, and `random_string`, `generate_short_id` and `generate_numeric_id` enforce no minimum length. 38 lines to 345, and every example in it is compiled and run as a doctest.
- The metrics registry documents the 1024 key cap `toxi-middleware` depends on: where `<other>` comes from, that totals stay honest across it, that it bounds memory and not lock traffic, and that a caller passing a request path rather than a route pattern spends the budget on ids. `MetricsRegistry`, `OTHER_ROUTES`, `concurrent_requests` and `render_prometheus` carry their own examples, and `render_prometheus` names the four series it emits and says that the duration series is a running total rather than a mean.

### Security

- `MetricsRegistry::record_request` kept a process-lifetime map keyed on the request path, so a scanner grew it until the process died. Past 1024 keys the rest count together under `<other>`, which bounds the map. An unseen key still misses the read lock and takes the write lock, so the lock traffic a scanner causes is unchanged; only the growth is fixed.
