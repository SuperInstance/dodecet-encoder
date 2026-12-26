# Contributing

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo build --no-default-features
```

- New mathematics needs a test against an independent way of working it out.
- A result that cannot be known is `None` or an error, never a guess.
- Say in the README what was not tried.

Found a security problem? Please use "Report a vulnerability" on the repository's Security page, and not a public issue.
