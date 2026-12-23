# toxi-utils

Small helpers the rest of Toxi uses: dates, ids, string munging, validation
predicates and a request metrics registry. No HTTP, no async, no dependency
on the rest of the framework.

```toml
[dependencies]
toxi-utils = "4"
```

Through the facade it is the `utils` feature, which is on by default.

```rust
use toxi_utils::{generate_uuid, is_email, slugify};

let id = generate_uuid();
assert!(is_email("user@example.com"));
assert_eq!(slugify("Hello World!"), "hello-world");
```

Everything is a free function except the metrics registry. Nothing allocates
a runtime, nothing opens a file, nothing reads an environment variable.

## Contents

| Module | What is in it |
|---|---|
| [`date`](#date) | `now`, `format_date`, `parse_date`, `unix_timestamp`, `unix_timestamp_millis`, `is_expired`, `Duration` |
| [`id`](#id) | `generate_uuid`, `generate_id`, `generate_short_id`, `generate_numeric_id` |
| [`string`](#string) | `slugify`, `truncate`, `capitalize`, `random_string`, `camel_case`, `snake_case` |
| [`validation`](#validation) | `is_email`, `is_url`, `is_phone`, `is_alphanumeric`, `is_numeric`, `min_length`, `max_length`, `length_between` |
| [`metrics`](#metrics) | `MetricsRegistry`, `RouteMetrics`, `GLOBAL_METRICS`, `render_prometheus`, `MAX_TRACKED_ROUTES`, `OTHER_ROUTES` |

Everything above is re-exported at the crate root except `MAX_TRACKED_ROUTES`
and `OTHER_ROUTES`, which live on `toxi_utils::metrics`.

## date

Thin wrappers over `chrono`, all in UTC. `chrono::Duration` is re-exported so
you do not have to add chrono yourself to do expiry arithmetic.

```rust
use toxi_utils::date::{format_date, is_expired, now, parse_date, unix_timestamp};

// now() is chrono::Utc::now()
let today = format_date(&now(), "%Y-%m-%d");
assert_eq!(today.len(), 10);

// parse_date takes the same strftime vocabulary and returns None on a miss
let dt = parse_date("2024-01-15 10:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
assert_eq!(dt.timestamp(), 1_705_314_600);
assert!(parse_date("2024-01-15", "%Y-%m-%d %H:%M:%S").is_none());

// is_expired compares against unix_timestamp(), in seconds
assert!(is_expired(unix_timestamp() - 1));
assert!(!is_expired(unix_timestamp() + 3600));
```

Things worth knowing:

- `parse_date` parses a **naive** datetime and then declares it UTC. A string
  carrying an offset does not shift the result, it fails to parse, because
  the format has to match the whole input. If your input has a zone, parse it
  with `chrono::DateTime::parse_from_rfc3339` instead.
- `is_expired` is `>=`, so a timestamp equal to the current second counts as
  expired. For a token that should be valid through its last second, store
  the end of that second.
- `unix_timestamp` is seconds and `unix_timestamp_millis` is milliseconds.
  Both are `i64`, both call the clock afresh, so two calls in one expression
  can straddle a second boundary.
- `format_date` hands the format string straight to chrono. An unknown
  specifier panics there rather than returning an error here.

## id

Four generators, all drawing from `rand::rng()` or `uuid::Uuid::new_v4()`.

```rust
use toxi_utils::id::{generate_id, generate_numeric_id, generate_short_id, generate_uuid};

let uuid = generate_uuid();            // 36 chars, hyphenated
assert_eq!(uuid.len(), 36);

let short = generate_id();             // same 128 bits, 22 chars
assert_eq!(short.len(), 22);

let code = generate_short_id(8);       // 8 chars from A-Za-z0-9
assert_eq!(code.len(), 8);
assert!(code.chars().all(|c| c.is_ascii_alphanumeric()));

let pin = generate_numeric_id(6);      // 6 digits
assert!(pin.chars().all(|c| c.is_ascii_digit()));
```

| Function | Output | Entropy |
|---|---|---|
| `generate_uuid()` | 36 chars, `8-4-4-4-12` hex | 122 bits |
| `generate_id()` | 22 chars, URL safe base64 of the same UUID bytes | 122 bits |
| `generate_short_id(n)` | `n` chars from a 62 character alphabet | about 5.95 bits per char |
| `generate_numeric_id(n)` | `n` ASCII digits | about 3.32 bits per char |

`generate_id` is a UUIDv4 re-encoded, not a separate draw, so it carries the
same 122 bits in 22 characters instead of 36. It uses the URL safe alphabet
with no padding, so it is safe in a path segment and in a query value.

`generate_short_id` and `generate_numeric_id` take the length you ask for and
do not enforce a floor. A six digit numeric id has about twenty bits in it,
which is fine for a one time code with a rate limit in front of it and not
fine for anything an attacker can enumerate offline. For a token that must
resist guessing, use `toxi_security::secure_token`, which refuses to produce
one under 16 bytes.

## string

```rust
use toxi_utils::string::{camel_case, capitalize, slugify, snake_case, truncate};

assert_eq!(slugify("Hello World!"), "hello-world");
assert_eq!(slugify("  Multiple   Spaces  "), "multiple-spaces");
assert_eq!(truncate("Hello World", 8), "Hello...");
assert_eq!(capitalize("hello"), "Hello");
assert_eq!(camel_case("hello_world"), "helloWorld");
assert_eq!(snake_case("UserName"), "user_name");
```

**`slugify`** lowercases, turns every run of whitespace, `-` and `_` into a
single `-`, drops everything else that is not alphanumeric, and trims leading
and trailing separators. "Alphanumeric" is `char::is_alphanumeric`, which is
Unicode aware, so accented letters and non Latin scripts survive rather than
being transliterated or dropped:

```rust
use toxi_utils::string::slugify;

assert_eq!(slugify("Café au lait"), "café-au-lait");
assert_eq!(slugify("Привет мир"), "привет-мир");
assert_eq!(slugify("!!!"), "");
```

If you need ASCII only slugs, transliterate before calling this.

**`truncate`** counts characters, not bytes, so it never splits a multi byte
character. The `"..."` is included in the budget, and at a `max_len` of 3 or
less there is no room for it, so the string is just cut:

```rust
use toxi_utils::string::truncate;

assert_eq!(truncate("Hello", 5), "Hello");      // fits, untouched
assert_eq!(truncate("Hello World", 5), "He...");  // 2 chars plus the ellipsis
assert_eq!(truncate("Hello World", 3), "Hel");    // no room for an ellipsis
assert_eq!(truncate("ééééé", 4), "é...");         // characters, not bytes
```

**`capitalize`** uppercases the first character and leaves the rest alone, so
`"hELLO"` stays `"hELLO"`. It uses `char::to_uppercase`, which can produce
more than one character for some scripts.

**`camel_case`** splits on `_`, `-` and whitespace, lowercases the first word
and capitalizes the rest. **`snake_case`** inserts `_` before each uppercase
character and turns `-` and whitespace into `_`. They are not inverses of
each other, and `snake_case` has no notion of an acronym:

```rust
use toxi_utils::string::{camel_case, snake_case};

assert_eq!(snake_case("parseHTTPResponse"), "parse_h_t_t_p_response");

// a leading capital survives snake_case and does not come back
assert_eq!(snake_case("UserName"), "user_name");
assert_eq!(camel_case("user_name"), "userName");
```

**`random_string(n)`** draws `n` characters from `A-Za-z0-9` using
`rand::rng()`. That generator is a CSPRNG, but this function is here for
slugs, fixtures and filenames: it has no minimum length and no guidance
baked in. Secrets belong in `toxi_security::secure_token`.

## validation

Predicates. They answer yes or no and say nothing about why, which is the
whole design: this is not a validation framework and there is no error type
to collect.

```rust
use toxi_utils::validation::{is_alphanumeric, is_email, is_numeric, is_phone, is_url, length_between};

assert!(is_email("user.name+tag@domain.co.uk"));
assert!(is_url("http://localhost:3000/path"));
assert!(is_phone("(123) 456-7890"));
assert!(is_alphanumeric("hello123"));
assert!(is_numeric("12345"));
assert!(length_between("hello", 3, 10));
```

What each one actually matches:

| Function | Rule |
|---|---|
| `is_email` | `[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}`, anchored |
| `is_url` | `http://` or `https://`, then a host, an optional `:port` and an optional path |
| `is_phone` | strips `-`, space, `(` and `)`, then matches an optional `+` and 10 to 15 digits |
| `is_alphanumeric` | non empty and every char passes `char::is_alphanumeric` (Unicode aware) |
| `is_numeric` | non empty and every char is an ASCII digit |
| `min_length` / `max_length` / `length_between` | **bytes**, via `str::len` |

The edges that catch people:

- `is_email` is a syntax check and nothing more. It accepts
  `a@b.co` and rejects a quoted local part, an IP literal host and anything
  with an internationalised domain. The only way to know an address exists is
  to send to it.
- `is_url` rejects every scheme that is not http or https, `ftp://example.com`
  included. It does not resolve the host and does not reject a loopback or a
  private address, so it is not an SSRF guard.
- `is_alphanumeric` is Unicode aware and `is_numeric` is not. `is_numeric` is
  ASCII digits only, so Eastern Arabic numerals return false by design:
  `is_numeric("١٢٣")` is `false` while `is_alphanumeric("١٢٣")` is `true`.
- The length predicates count **bytes**, which is not what a user counts.
  `max_length("héllo", 5)` is `false`, because that string is six bytes. If
  you are enforcing a field limit a person sees, count
  `s.chars().count()` yourself.

## metrics

A process wide counter registry, fed by `toxi-middleware`'s `MetricsLayer`
and readable as Prometheus text.

```rust
use toxi_utils::metrics::MetricsRegistry;

let registry = MetricsRegistry::new();
registry.increment_concurrent();
registry.record_request("/api/users", 12, true);
registry.record_request("/api/users", 40, false);
assert!(registry.decrement_concurrent());

let snapshot = registry.get_snapshot();
let (count, success, errors, total_ms) = snapshot["/api/users"];
assert_eq!((count, success, errors, total_ms), (2, 1, 1, 52));
assert_eq!(registry.concurrent_requests(), 0);

// A decrement with no matching increment stops at zero and says so.
assert!(!registry.decrement_concurrent());
assert_eq!(registry.concurrent_requests(), 0);
```

`record_request` takes a key, a duration in milliseconds and a success flag.
`get_snapshot` returns `HashMap<String, (requests, successes, errors,
total_duration_ms)>`. There is no histogram and no per request latency: what
you can compute from a snapshot is a mean, by dividing the total by the
count.

Per key counters are `AtomicU64` behind an `Arc`, so recording is a handful
of relaxed fetch-adds under a read lock. A key that has been seen before
costs one read lock acquisition. A key that has not been seen takes the write
lock to insert it.

### The 1024 key cap

```rust
use toxi_utils::metrics::{MetricsRegistry, MAX_TRACKED_ROUTES, OTHER_ROUTES};

assert_eq!(MAX_TRACKED_ROUTES, 1024);
assert_eq!(OTHER_ROUTES, "<other>");

let registry = MetricsRegistry::new();
for i in 0..(MAX_TRACKED_ROUTES * 2) {
    registry.record_request(&format!("/scan/{i}"), 1, true);
}

let snapshot = registry.get_snapshot();
assert!(snapshot.len() <= MAX_TRACKED_ROUTES + 1);
assert!(snapshot.contains_key(OTHER_ROUTES));

// nothing is lost, only the keying
let counted: u64 = snapshot.values().map(|(requests, ..)| requests).sum();
assert_eq!(counted, (MAX_TRACKED_ROUTES * 2) as u64);
```

The registry holds at most `MAX_TRACKED_ROUTES` distinct keys plus
`OTHER_ROUTES`. Once that many are known, every further new key is counted
under `<other>` instead of getting an entry of its own. Totals stay honest,
the map stops growing, and a caller inventing URLs cannot grow it for the
life of the process.

This cap is the reason `toxi-middleware` depends on toxi-utils 4.
`MetricsLayer` passes `req.uri().path()` as the key, which is attacker
controlled: anyone can ask for `/<random>` as many times as they like. The
cap is what makes that bounded. If you call `record_request` yourself, pass
the **route pattern**, `/users/{id}`, not the path, `/users/4192`, or you
will spend the budget on ids and everything real will land in `<other>`.

The cap bounds memory, not lock traffic. A key the registry has not seen
misses the read lock and takes the write lock, and that is still true after
the map is full, because the miss is what tells it to use `<other>`.

### GLOBAL_METRICS and Prometheus

`GLOBAL_METRICS` is a lazily created `MetricsRegistry` shared by the whole
process, and `render_prometheus` renders **that one**, not a registry you
pass in.

```rust
use toxi_utils::{render_prometheus, GLOBAL_METRICS};

GLOBAL_METRICS.record_request("/health", 3, true);
let body = render_prometheus();

assert!(body.contains(r#"toxi_requests_total{path="/health",result="success"}"#));
assert!(body.contains("toxi_requests_concurrent"));
```

The series it emits, each with its own `# HELP` and `# TYPE` and all of
its samples together:

| Series | Type | Labels | Meaning |
|---|---|---|---|
| `toxi_requests_total` | counter | `path`, `result` (`success` or `error`) | requests by outcome |
| `toxi_request_count` | counter | `path` | requests, both outcomes |
| `toxi_request_duration_ms` | counter | `path` | summed duration, not an average |
| `toxi_requests_concurrent` | gauge | none | in flight right now |

Serving it is three lines:

```rust
# fn serve(body: String) {}
use toxi_utils::render_prometheus;

// in a handler mounted at GET /metrics
serve(render_prometheus());
```

`toxi_request_duration_ms` is declared a counter, because it is a running
total and not an average, so graph
`rate(toxi_request_duration_ms[5m]) / rate(toxi_request_count[5m])` for a
mean rather than the raw value.

Label values are escaped: a backslash becomes `\\`, a double quote `\"`
and a line feed `\n`, so a key holding any of them still renders as one
parseable sample on one line. Request paths cannot carry those characters,
but a key you invent can.

## 4.0.0

The metrics registry stops at 1024 distinct keys and counts the rest under
`<other>`. See [CHANGELOG.md](CHANGELOG.md).

[Docs](https://rust-toxi.dev/docs/toxi-utils) ·
[Repo](https://github.com/toxi-rs/toxi-utils) ·
[Changelog](https://github.com/toxi-rs/toxi-utils/blob/main/CHANGELOG.md)
