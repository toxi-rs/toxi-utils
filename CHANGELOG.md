# Changelog: `toxi-utils`

Per-crate history extracted from the monolith changelog
([meshackbahati/toxi](https://github.com/meshackbahati/toxi/blob/main/CHANGELOG.md)),
which remains the full documentation hub.

## 4.0.0 - 2026-12-18

### Security

- `MetricsRegistry::record_request` kept a process-lifetime map keyed on the request path, so a scanner grew it until the process died. Past 1024 keys the rest count together under `<other>`, which bounds the map. An unseen key still misses the read lock and takes the write lock, so the lock traffic a scanner causes is unchanged; only the growth is fixed.
