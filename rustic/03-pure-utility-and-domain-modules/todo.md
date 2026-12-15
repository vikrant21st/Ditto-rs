# Phase 3 - Pure utility and domain modules

Status: in_progress

Objective: port deterministic utility and domain behavior into the Rust workspace with legacy-compatible formats and ordering, without adding live clipboard, window, or platform-service dependencies.

Dependency: Phase 2 created the Rust workspace and oracle; its hosted Windows x64/ARM64 CI exit gate remains blocked. Phase 3 is being started at the user's direction. Do not mark Phase 2 complete or claim Windows target validation.

Exit gate: utility and domain parity tests pass with no known format or behavior regressions.

- [done] Characterize legacy pure-helper contracts and identify reusable Phase 1 fixtures before implementing ports.
- [done] Port CRC32/MD5 compatibility helpers and RTF CRC normalization with focused tests.
- [done] Port regex matching and legacy wildcard matching with focused tests.
- [pending] Port the remaining text normalization, slug generation, and encoding conversion helpers with focused contract tests.
- [done] Add pure CF_TEXT, CF_UNICODETEXT, and file-drop-to-text aggregation functions with payload-contract tests.
- [pending] Port CF_HTML parsing/serialization and complete clipboard format models.
- [pending] Port version-1 `.dto` import/export serialization and append semantics without accessing a live clipboard or database.
- [pending] Port search, filtering, grouping, sorting, and clip comparison behavior using stable domain types.
- [pending] Identify and port script/add-in-facing value and domain types that belong in this phase.
- [pending] Extend the shared test harness to compare Rust results with legacy behavior on sanitized fixtures, then run format, lint, test, and target builds where available.
