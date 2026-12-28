# toxi-utils

Small helpers for everyday web work: dates, ids, slugs, simple validation
checks and request metrics you can serve to Prometheus. Plain functions, no
async, no runtime, no other Toxi crate needed.

## Install

```toml
[dependencies]
toxi-utils = "4"
```

If you use the `toxi` facade crate, it is already there: the `utils` feature
is on by default.

## Quick start

```rust
use toxi_utils::{generate_uuid, is_email, slugify, truncate};

let id = generate_uuid();
assert_eq!(id.len(), 36);

assert!(is_email("user@example.com"));
assert_eq!(slugify("Hello World!"), "hello-world");
assert_eq!(truncate("Hello World", 8), "Hello...");
```

Everything is re-exported at the crate root, and also grouped by module:
`date`, `id`, `string`, `validation` and `metrics`.

## Dates and timestamps

All times are UTC. `Duration` is `chrono::Duration`, re-exported so you do
not need chrono yourself.

```rust
use toxi_utils::{format_date, is_expired, now, parse_date, unix_timestamp};

let today = format_date(&now(), "%Y-%m-%d");
assert_eq!(today.len(), 10);

let dt = parse_date("2024-01-15 10:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
assert_eq!(dt.timestamp(), 1_705_314_600);

// Seconds since the epoch. A timestamp in the past is expired.
let expires_at = unix_timestamp() + 3600;
assert!(!is_expired(expires_at));
```

`parse_date` returns `None` when the input does not match the format.

## Ids

```rust
use toxi_utils::{generate_id, generate_numeric_id, generate_short_id, generate_uuid};

let uuid = generate_uuid();        // "3f2b...-...", 36 chars
let id = generate_id();            // same UUID, 22 URL safe chars
let code = generate_short_id(8);   // 8 chars from A-Za-z0-9
let pin = generate_numeric_id(6);  // 6 digits

assert_eq!((uuid.len(), id.len(), code.len(), pin.len()), (36, 22, 8, 6));
```

For secret tokens (password resets, API keys) use
`toxi_security::secure_token` instead. The generators here take any length,
and a short one is easy to guess.

## Strings

```rust
use toxi_utils::{camel_case, capitalize, random_string, slugify, snake_case, truncate};

assert_eq!(slugify("  Multiple   Spaces  "), "multiple-spaces");
assert_eq!(truncate("Hello World", 5), "He...");
assert_eq!(capitalize("hello"), "Hello");
assert_eq!(camel_case("hello_world"), "helloWorld");
assert_eq!(snake_case("UserName"), "user_name");
assert_eq!(random_string(12).len(), 12);
```

`slugify` keeps non ASCII letters (`"Café"` becomes `"café"`).
`truncate` counts characters, and the `...` counts toward the limit.

## Validation

Yes or no checks for form input.

```rust
use toxi_utils::{is_alphanumeric, is_email, is_numeric, is_phone, is_url, length_between};

assert!(is_email("user.name+tag@domain.co.uk"));
assert!(is_url("https://example.com/path"));
assert!(is_phone("(123) 456-7890"));
assert!(is_alphanumeric("hello123"));
assert!(is_numeric("12345"));
assert!(length_between("hello", 3, 10));
```

These check the shape of a value only. `is_email` does not prove an address
exists, and `is_url` accepts only `http` and `https`. The length checks count
bytes, not characters.

## Request metrics

`MetricsRegistry` counts requests, errors and time per route.
`toxi-middleware`'s `MetricsLayer` records into the shared `GLOBAL_METRICS`
for you, and `render_prometheus` turns it into Prometheus text.

```rust
use toxi_utils::MetricsRegistry;

let registry = MetricsRegistry::new();
registry.record_request("/users/{id}", 12, true);
registry.record_request("/users/{id}", 40, false);

let (requests, successes, errors, total_ms) = registry.get_snapshot()["/users/{id}"];
assert_eq!((requests, successes, errors, total_ms), (2, 1, 1, 52));
```

Serve the shared registry from a `GET /metrics` handler:

```rust
use toxi_utils::{render_prometheus, GLOBAL_METRICS};

GLOBAL_METRICS.record_request("/health", 3, true);
let body = render_prometheus();
assert!(body.contains(r#"toxi_requests_total{path="/health",result="success"}"#));
```

A registry tracks up to 1024 routes. Further new keys are counted together
under `<other>`, so record the route pattern (`/users/{id}`), not the raw
path (`/users/4192`).

## Feature flags

None. Everything is always available.

## More

- [docs/reference.md](https://github.com/toxi-rs/toxi-utils/blob/main/docs/reference.md): every function, the exact rules
  each check uses, and the Prometheus series.

[Docs](https://rust-toxi.dev/docs/toxi-utils) ·
[Repo](https://github.com/toxi-rs/toxi-utils) ·
[Changelog](https://github.com/toxi-rs/toxi-utils/blob/main/CHANGELOG.md)
