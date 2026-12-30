# Changelog: `toxi-utils`

Per-crate history extracted from the monolith changelog
([toxi-rs/toxi-utils](https://github.com/toxi-rs/toxi-utils/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

Metrics with bounded memory however many paths you serve, and cleaner Prometheus output.

### Changed

- **Breaking:** `MetricsRegistry::decrement_concurrent` returns `bool`: `false` when there was nothing to take away. The gauge never goes below zero. Calling it as a statement still works.
- A `MetricsRegistry` tracks up to 1024 keys. Further new keys are counted together under `<other>`, so memory stays bounded however many distinct paths are requested.
- `render_prometheus` gives each series its own `# HELP` and `# TYPE` with its samples grouped together. `toxi_request_duration_ms` is typed as a counter.
- `render_prometheus` escapes `\`, `"` and newlines in label values.
- Removed the unused `serde`, `serde_json` and `thiserror` dependencies.
- The minimum supported Rust version is now 1.89.

### Documentation

- Every public item has a runnable example, and the README covers each module with its edge cases.

