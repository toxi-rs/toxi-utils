# toxi-utils reference

Every public item, grouped by module, with the exact behavior of each.

## date

| Function | Returns |
|---|---|
| `now()` | the current time, `DateTime<Utc>` |
| `format_date(&dt, fmt)` | `dt` formatted with a chrono strftime string |
| `parse_date(s, fmt)` | `Option<DateTime<Utc>>`, `None` if `s` does not match `fmt` |
| `unix_timestamp()` | seconds since the epoch, `i64` |
| `unix_timestamp_millis()` | milliseconds since the epoch, `i64` |
| `is_expired(ts)` | `true` when the current second is at or past `ts` |

```rust
use toxi_utils::date::{is_expired, parse_date, unix_timestamp, Duration};

// The whole input has to match the format.
assert!(parse_date("2024-01-15", "%Y-%m-%d %H:%M:%S").is_none());

// A timestamp equal to the current second already counts as expired.
assert!(is_expired(unix_timestamp() - 1));

let in_a_day = unix_timestamp() + Duration::days(1).num_seconds();
assert!(!is_expired(in_a_day));
```

Things to know:

- `parse_date` reads a datetime with no time zone and treats it as UTC. An
  input with an offset such as `+02:00` does not parse. For those, use
  `chrono::DateTime::parse_from_rfc3339`.
- `format_date` passes the format to chrono. An unknown specifier panics.

## id

| Function | Output | Random bits |
|---|---|---|
| `generate_uuid()` | 36 chars, hyphenated UUIDv4 | 122 |
| `generate_id()` | 22 chars, the same UUID bytes in URL safe base64, no padding | 122 |
| `generate_short_id(n)` | `n` chars from `A-Za-z0-9` | about 6 per char |
| `generate_numeric_id(n)` | `n` digits | about 3.3 per char |

```rust
use toxi_utils::id::{generate_id, generate_numeric_id, generate_short_id};

let id = generate_id();
assert!(id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));

let code = generate_short_id(8);
assert!(code.chars().all(|c| c.is_ascii_alphanumeric()));

let pin = generate_numeric_id(6);
assert!(pin.chars().all(|c| c.is_ascii_digit()));
```

`generate_id` is safe in a URL path or query value as is.

None of these enforce a minimum length. A 6 digit code has about 20 bits,
fine for a one time code behind a rate limit, not for anything that must
resist guessing. Use `toxi_security::secure_token` for secrets.

## string

### slugify

Lowercases, turns each run of whitespace, `-` and `_` into one `-`, drops
other punctuation, and trims separators from both ends. Letters and digits
in any script are kept.

```rust
use toxi_utils::string::slugify;

assert_eq!(slugify("Hello World!"), "hello-world");
assert_eq!(slugify("snake_case-and kebab"), "snake-case-and-kebab");
assert_eq!(slugify("Café au lait"), "café-au-lait");
assert_eq!(slugify("Привет мир"), "привет-мир");
assert_eq!(slugify("!!!"), "");
```

Transliterate first if you need ASCII only slugs.

### truncate

Counts characters, so it never splits a multi byte character. The `...` is
part of the limit. With a limit of 3 or less there is no room for it, and
the string is just cut.

```rust
use toxi_utils::string::truncate;

assert_eq!(truncate("Hello", 5), "Hello");
assert_eq!(truncate("Hello World", 5), "He...");
assert_eq!(truncate("Hello World", 3), "Hel");
assert_eq!(truncate("ééééé", 4), "é...");
```

### capitalize, camel_case, snake_case

`capitalize` uppercases the first character and leaves the rest as is.
`camel_case` splits on `_`, `-` and whitespace, lowercases the first word and
capitalizes the others. `snake_case` puts `_` before every uppercase letter
and turns `-` and whitespace into `_`. It treats each capital in an acronym
as a new word.

```rust
use toxi_utils::string::{camel_case, capitalize, snake_case};

assert_eq!(capitalize("hELLO"), "HELLO");
assert_eq!(camel_case("user-name id"), "userNameId");
assert_eq!(snake_case("parseHTTPResponse"), "parse_h_t_t_p_response");
```

### random_string

`random_string(n)` returns `n` characters from `A-Za-z0-9`. Good for
filenames and test fixtures. For secrets, use `toxi_security::secure_token`.

## validation

| Function | Rule |
|---|---|
| `is_email` | `[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}`, whole string |
| `is_url` | `http://` or `https://`, a host, optional `:port`, optional path |
| `is_phone` | after removing `-`, spaces, `(` and `)`: optional `+` then 10 to 15 digits |
| `is_alphanumeric` | not empty, every char a letter or digit in any script |
| `is_numeric` | not empty, every char an ASCII digit `0-9` |
| `min_length(s, n)` | `s.len() >= n`, in bytes |
| `max_length(s, n)` | `s.len() <= n`, in bytes |
| `length_between(s, a, b)` | `a <= s.len() <= b`, in bytes |

```rust
use toxi_utils::validation::{is_alphanumeric, is_email, is_numeric, is_url, max_length};

assert!(is_email("a@b.co"));
assert!(!is_url("ftp://example.com"));

// ASCII digits only, while is_alphanumeric accepts any script.
assert!(!is_numeric("١٢٣"));
assert!(is_alphanumeric("١٢٣"));

// "héllo" is 5 characters but 6 bytes.
assert!(!max_length("héllo", 5));
```

Things to know:

- `is_email` checks syntax only. It rejects quoted local parts, IP address
  hosts and internationalized domains.
- `is_url` does not look up the host and accepts private and loopback
  addresses. Do not use it to decide whether a server may fetch a URL.
- For a limit a person sees, count characters with `s.chars().count()`.

## metrics

### MetricsRegistry

```rust
use toxi_utils::metrics::MetricsRegistry;

let registry = MetricsRegistry::new();

registry.increment_concurrent();
registry.record_request("/api/users", 12, true);
assert!(registry.decrement_concurrent());
assert_eq!(registry.concurrent_requests(), 0);

// A decrement with nothing to take away stays at zero and returns false.
assert!(!registry.decrement_concurrent());
```

| Method | Does |
|---|---|
| `record_request(key, ms, ok)` | adds one request with its duration and outcome |
| `get_snapshot()` | `HashMap<String, (requests, successes, errors, total_ms)>` |
| `increment_concurrent()` | one more request in flight |
| `decrement_concurrent()` | one fewer; `false` if it was already zero |
| `concurrent_requests()` | requests in flight now |

A snapshot gives totals, so the mean duration is `total_ms / requests`.
There are no histograms.

### Route limit

A registry keeps up to `MAX_TRACKED_ROUTES` (1024) keys. After that, each
new key is counted under `OTHER_ROUTES` (`"<other>"`). Totals stay correct.

```rust
use toxi_utils::metrics::{MetricsRegistry, MAX_TRACKED_ROUTES, OTHER_ROUTES};

let registry = MetricsRegistry::new();
for i in 0..(MAX_TRACKED_ROUTES * 2) {
    registry.record_request(&format!("/scan/{i}"), 1, true);
}

let snapshot = registry.get_snapshot();
assert!(snapshot.len() <= MAX_TRACKED_ROUTES + 1);
assert!(snapshot.contains_key(OTHER_ROUTES));

let counted: u64 = snapshot.values().map(|(requests, ..)| requests).sum();
assert_eq!(counted, (MAX_TRACKED_ROUTES * 2) as u64);
```

Record route patterns like `/users/{id}`. Raw paths with ids in them fill
the 1024 slots quickly and push real routes into `<other>`.

### Prometheus

`GLOBAL_METRICS` is one registry shared by the whole process. `MetricsLayer`
in `toxi-middleware` records into it. `render_prometheus()` renders that
registry as Prometheus text.

```rust
use toxi_utils::{render_prometheus, GLOBAL_METRICS};

GLOBAL_METRICS.record_request("/health", 3, true);
let body = render_prometheus();
assert!(body.contains("# TYPE toxi_request_duration_ms counter"));
assert!(body.contains("toxi_requests_concurrent"));
```

| Series | Type | Labels | Meaning |
|---|---|---|---|
| `toxi_requests_total` | counter | `path`, `result` (`success` or `error`) | requests by outcome |
| `toxi_request_count` | counter | `path` | all requests |
| `toxi_request_duration_ms` | counter | `path` | total time spent, in ms |
| `toxi_requests_concurrent` | gauge | none | requests in flight |

For mean latency, graph
`rate(toxi_request_duration_ms[5m]) / rate(toxi_request_count[5m])`.

Quotes, backslashes and newlines in a key are escaped, so any key renders
as valid Prometheus text.
