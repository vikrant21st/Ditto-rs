# Phase 4 - Database and application core

Status: in_progress

Objective: port database and application-core behavior while preserving existing Ditto database files, stored formats, and safe recovery semantics.

Dependencies: Phase 3 remains in progress, and Phase 2's hosted Windows x64/ARM64 CI gate remains blocked. Phase 4 is starting at the user's direction. Do not mark predecessor phases complete or treat their exit gates as passed.

Exit gate: existing databases remain readable or upgrade safely without data loss, and database/application-core parity tests pass.

- [done] Inspect the existing SQLite schema, upgrade path, open behavior, and bundled encryption extension before defining Rust database access.
- [done] Select and establish a Rust SQLite access layer, validating that it opens unencrypted legacy-format databases and does not silently convert or overwrite them.
- [done] Model and create the current Ditto schema, including tables, indexes, and delete-cleanup triggers, with parity tests against the legacy oracle.
- [done] Implement database validation, additive schema upgrades, transaction handling, and safe failure/rollback behavior.
- [done] Implement clip and format-payload creation, update, deletion, duplicate detection, and group operations.
- [done] Implement clip statistics and ordering behavior needed by the core.
- [done] Implement database backup and restore, validating compressed backups and refusing invalid or truncated input without losing existing data.
- [done] Preserve database location fallback, portable-path detection, read-only/network-share behavior, and unrecognized-database retention.
- [done] Port persistence-neutral database-path preferences, usage counters, and application-session state.
- [done] Add Unicode INI read/write, typed preference conversion, settings-source precedence, and environment-variable expansion.
- [done] Add package-specific AppData directory mapping and source-selection coverage.
- [done] Implement native Windows known-folder discovery, registry import, and no-replace INI migration.
- [done] Add Windows coverage for denied write access and successful read-only database access.
- [done] Add sanitized current, legacy-upgrade, and corrupt fixtures plus read-only, backup/restore, rollback, and concurrent-open tests.
- [done] Add interrupted-transaction recovery coverage for the last committed database state.
- [done] Run the focused shared parity suite and workspace format, lint, and test suites.
- [done] Revalidate native Windows x64 registry/AppData/read-only tests and the workspace build.
- [done] Cross-build the workspace for Windows ARM64.
- [blocked] Execute ARM64 native integration binaries: an ARM64 cross-build passes, but no ARM64 Windows host is available locally.
