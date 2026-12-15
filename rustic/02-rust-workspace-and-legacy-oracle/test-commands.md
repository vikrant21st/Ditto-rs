# Phase 2 validation commands

Run from the repository root with the stable Rust toolchain:

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p ditto-legacy-oracle --target x86_64-pc-windows-msvc --locked
cargo build --workspace --target x86_64-pc-windows-msvc --locked
cargo build --workspace --target aarch64-pc-windows-msvc --locked
```

The Windows x64 CI runner executes the workspace tests, including the native legacy SQLite oracle. The ARM64 CI runner cross-builds every workspace crate; it does not attempt to run ARM64 test binaries on an x64 host.

The Phase 2 oracle covers read-only compatibility with the application's bundled SQLite engine and the documented `Main` table contract. It does not claim to bind MFC application behavior or replace later component-specific parity tests.
