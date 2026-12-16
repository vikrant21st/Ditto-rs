# Ditto C++ to Rust Migration Plan

## Ordering strategy

Phases are ordered from easiest and lowest risk to hardest and highest risk. Each phase has a
verifiable exit gate and must preserve the existing C++ application as the behavioral oracle and
fallback until the final cutover.

Core principles:
- Preserve existing databases, preferences, clipboard formats, add-in contracts, and release paths.
- Keep parity contracts in Rust and bind the legacy implementation for tests during migration.
- Build x64 and ARM64.
- Do not remove legacy code or release paths until the final gate passes.
- Preserve local-first behavior: no login, cloud, or telemetry.

## Validation scope for all phases

For every phase, ignore tests and completion gates that require hosted CI, ARM64 hardware or
execution, the legacy implementation or legacy fixtures, installer/package execution, code
signing, or other unavailable external release infrastructure. These are out of scope for phase
implementation and must not block completion of the work that can be validated locally. Record
such exclusions where relevant; do not claim those external validations passed.

## Phase 1 - Inventory and migration contracts

Status: complete

- [ ] Inventory all C++ projects, DLLs, helper executables, resources, and build outputs.
- [ ] Map the shipped runtime: main app, add-ins, encryption, loader, focus helper, setup, and updater/release paths.
- [ ] Document persisted database, preference, registry, XML, theme, language, and clipboard-format behavior.
- [ ] Define component boundaries and behavioral parity criteria.
- [ ] Identify sample fixtures and upgrade scenarios for database compatibility.
- [ ] Record confirmed scope, exclusions, dependencies, risks, and owners in `rustic/` or an agreed Rust workspace.

Exit gate: migration inventory is complete and each later phase has named contracts and fixtures.

## Phase 2 - Rust workspace, test harness, and legacy oracle

Status: in_progress

- [ ] Create the Rust workspace and establish the latest stable toolchain.
- [ ] Define cross-platform-neutral crates for models, data formats, search, and configuration.
- [ ] Add Windows x64 and ARM64 build jobs to CI.
- [ ] Add a minimal legacy C++ binding layer for parity tests.
- [ ] Add fixtures and test adapters for database, preferences, XML, and clipboard formats.
- [ ] Establish baseline lint, format, unit-test, and Windows integration-test commands.

Exit gate: Rust tests can run against legacy behavior and CI produces both target architectures.

## Phase 3 - Pure utility and domain modules

Status: in_progress (started at the user's direction while Phase 2's hosted Windows CI gate remains blocked)

- [ ] Port deterministic text, regex, slug, CRC, hashing, and conversion helpers.
- [ ] Port clipboard format models and format aggregation rules.
- [ ] Port import/export and serialization logic that can be tested without a live clipboard or window.
- [ ] Port search, filtering, grouping, sorting, and clip comparison behavior.
- [ ] Port scripts and add-in-facing value/domain types as discovered in Phase 1.
- [ ] Run the shared contract suite against legacy and Rust implementations.

Exit gate: utility and domain parity tests pass with no known format or behavior regressions.

## Phase 4 - Database and application core

Status: in_progress (started at the user's direction while Phases 2 and 3 remain in progress)

- [x] Inspect the existing SQLite schema and encryption extensions before defining Rust access.
- [x] Port database opening, schema compatibility, transactions, migrations, and backup behavior.
- [x] Port clip creation, update, delete, duplicate detection, groups, and statistics.
- [x] Preserve existing database contents and stored formats without automatic destructive conversion.
- [ ] Port application lifecycle state and configuration/preferences.
- [x] Add crash, corrupt-database, upgrade, and rollback fixtures.

Exit gate: existing databases upgrade or remain readable safely and core parity tests pass.

## Phase 5 - Windows platform services

Status: in_progress

- [ ] Port clipboard monitoring and format capture.
- [ ] Port clipboard paste and `SendKeys`-equivalent behavior.
- [ ] Port hotkeys, accelerators, system tray, and single-instance/lifecycle handling.
- [ ] Port power, file, external-window, DPI, and focus integration behavior.
- [ ] Port networking, synchronization, friend discovery, file send/receive, and HTTP behavior.
- [ ] Test all platform services on Windows x64 and ARM64.

Exit gate: each platform service matches the legacy behavior contract and passes Windows integration tests.

## Phase 6 - Add-ins, encryption, and native helper projects

Status: in_progress

- [ ] Define Rust equivalents or compatibility wrappers for `DittoUtil` add-in exports.
- [ ] Port paste-as-text, paste-image-as-HTML, line-feed removal, read-only, format selection, and text conversion add-ins.
- [ ] Port encryption/decryption and key-management behavior without changing stored compatibility.
- [ ] Replace or wrap the ICU loader and focus-highlight helper as required.
- [ ] Add compatibility fixtures for third-party add-ins and helper DLL contracts.
- [ ] Test helper lifecycle, loading, exports, and failure recovery.

Exit gate: add-in and helper contracts remain compatible and encrypted data round-trips safely.

## Phase 7 - User interface

Status: pending

- [ ] Inventory MFC dialogs, windows, controls, resources, themes, languages, and keyboard flows.
- [ ] Design the Rust UI boundary and choose direct Win32 APIs or GPUI only where Win32 is insufficient.
- [ ] Port the main clip list, search, groups, details/editing, import/export, and options.
- [ ] Port quick-paste/popup, tray UI, editing windows, dialogs, and notifications.
- [ ] Port localization, themes, icons, menu/toolbar resources, and DPI behavior.
- [ ] Add Windows UI smoke tests and key keyboard/paste workflows.

Exit gate: end-to-end UI parity passes documented workflows on x64 and ARM64.

## Phase 8 - Packaging, signing, and distribution

Status: pending

- [ ] Replace x64 build/release setup with Rust artifacts.
- [ ] Add ARM64 Rust build and package setup.
- [ ] Port installer and portable packages while preserving upgrade and user-data locations.
- [ ] Preserve code signing and GitHub release publication.
- [ ] Retire Chocolatey and Windows Store/AppX publication paths.
- [ ] Document install, portable, upgrade, backup, and rollback procedures.

Exit gate: signed or otherwise approved release artifacts install and uninstall cleanly on both architectures.

## Phase 9 - End-to-end cutover

Status: pending

- [ ] Run end-to-end parity, upgrade, data-compatibility, and recovery tests on Windows x64 and ARM64.
- [ ] Run release-candidate soak and manual product tests.
- [ ] Verify installer, portable, add-in, encryption, synchronization, and localization behavior.
- [ ] Remove legacy C++ bindings only after Rust parity gates pass.
- [ ] Retire the C++ release path only after a production Rust release is verified.
- [ ] Keep a documented rollback path for one release cycle.

Exit gate: Rust is the default supported implementation, legacy dependencies are removed, and release rollback is verified.

## Migration dependency order

`1 -> 2 -> 3 -> 4 -> 5 -> 6 -> 7 -> 8 -> 9`

Notes:
- Phase 1 is a prerequisite for every contract and fixture.
- Phase 2 must exist before replacement implementation starts.
- Phase 3 can begin only after stable domain boundaries are established.
- Phase 4 provides the core used by platform, UI, and add-in work.
- Phases 5 and 6 can proceed separately after Phase 4, but UI integration should consume both stable contracts.
- Phase 7 depends on core and platform behavior, not merely packaging.
- Phase 8 depends on the Rust application and supported architectures.
- Phase 9 depends on all previous gates.
