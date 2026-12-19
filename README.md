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

What is in here: `now`, `format_date`, `parse_date`, `unix_timestamp`,
`is_expired`; `generate_uuid`, `generate_id`, `generate_short_id`,
`generate_numeric_id`; `slugify`, `truncate`, `capitalize`, `camel_case`,
`snake_case`, `random_string`; `is_email`, `is_url`, `is_phone`,
`is_numeric`, `min_length`, `max_length`, `length_between`; and
`GLOBAL_METRICS` with `render_prometheus`.

The validators are predicates, not a validation framework. They answer yes or
no and say nothing about why. `random_string` is for slugs and fixtures, not
for secrets: use `toxi-security` for those.

Since 4.0.0 the metrics registry stops at 1024 distinct paths and counts the
rest under `<other>`, so a scanner cannot grow it for the life of the process.

[Docs](https://rust-toxi.dev/docs/toxi-utils) ·
[Repo](https://github.com/toxi-rs/toxi-utils) ·
[Changelog](https://github.com/toxi-rs/toxi-utils/blob/main/CHANGELOG.md)
