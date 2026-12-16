# Phase 2 - Rust workspace, test harness, and legacy oracle

Status: in_progress

Objective: establish the Rust workspace, test foundation, fixture adapters, and a minimal binding to a legacy component without starting Phase 3 ports.

Dependencies: Phase 1 inventory and contracts are complete. Preserve the C++ application as the behavioral oracle and fallback.

Exit gate: Rust tests run against legacy behavior, and CI builds both Windows x64 and ARM64 targets.

- [done] Create a stable-toolchain Cargo workspace with cross-platform-neutral crates for models, data formats, search, and configuration.
- [done] Add a minimal C ABI adapter over Ditto's bundled SQLite component and exercise it from Rust tests.
- [done] Add sanitized fixtures and test adapters for database, preferences, XML, and clipboard-format inputs.
- [done] Add Windows x64 and ARM64 Rust build jobs to pull-request CI without changing release behavior.
- [done] Establish documented format, lint, test, and Windows integration-test commands.
- [done] Run all locally available x64 gate activities: format, lint, workspace tests, and the exact Windows x64 target build attempt.
- [done] Revalidate locally on Windows x64: format, Clippy, workspace tests, and workspace build all pass.
- [done] Cross-build the workspace locally for Windows ARM64 with MSVC.
- [blocked] Confirm hosted Windows CI builds both MSVC targets; this requires a pull-request run on Windows runners, which has not been triggered.
