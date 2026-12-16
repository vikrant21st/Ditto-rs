# Phase 4 analysis

## Confirmed findings

- Phase 4 is being started at the user's direction. Phase 2 remains `in_progress` because hosted Windows x64/ARM64 CI has not run; Phase 3 remains `in_progress` with pure-domain ports and differential parity work outstanding. Neither prerequisite gate is being claimed as passed.
- The database contract is documented in `rustic/01-inventory-and-migration-contracts/persistence-contracts.md`. Main stores clips/groups and ordering metadata; Data stores clipboard format names and exact binary payloads; Types, CopyBuffers, and MainDeletes are supporting tables.
- `src/DatabaseUtilities.cpp::CreateDB` creates Main, Data, Types, CopyBuffers, and MainDeletes; the database includes ordering/shortcut indexes and two triggers. Deleting Main inserts a tombstone; deleting that tombstone removes associated CopyBuffers and Data rows.
- `src/DatabaseUtilities.cpp::ValidDB` validates Main, Data, and Types, then applies historical additive schema changes and indexes. The current upgrade sequence is not wrapped in a transaction, and several compatibility failures are swallowed locally. This behavior needs fixture characterization before it is reimplemented.
- `src/DatabaseUtilities.cpp::BackupDB` gzip-compresses the raw database file; `RestoreDB` decompresses to a temporary path, runs `ValidDB`, then moves the validated file to a new database path. Error handling and temporary-file cleanup need stronger tests before porting.
- The app links the bundled SQLite Multiple Ciphers amalgamation in `src/sqlite/sqlite3mc_amalgamation.c`; its headers expose `sqlite3_key`/`sqlite3_rekey`. The active `CppSQLite3DB::open` implementation in `src/sqlite/CppSQLite3.cpp` calls `sqlite3_open16`; keying is present only as commented examples. Do not infer that existing database files are encrypted based on the bundled extension alone.
- The Phase 2 `ditto-legacy-oracle` crate builds the bundled SQLite amalgamation and exposes fixture SQL execution and Main row counting. Its current-schema fixture now contains the core tables, indexes, and triggers; `database-legacy.sql` provides a sanitized base-schema upgrade fixture.
- The Rust workspace now includes `ditto-database`, using bundled `rusqlite`, alongside models/config/data-formats/search and the C++ SQLite oracle.
- The legacy `CppSQLite3DB::open` method currently uses the SQLiteMC `sqlite3_open16` API without setting a key; database connection setup contains no active `sqlite3_key` call. Existing database files therefore use a standard SQLite format in the observed code path.
- `ValidDB` first requires the legacy base Main, Data, and Types columns, then adds optional columns, supporting tables, triggers, and indexes. It has no encompassing transaction. For the Rust port, keep the same additive intent and value initialization, but execute the whole upgrade atomically so an error preserves the original schema/data.

## Decisions and constraints

- Use `rusqlite` with its bundled stock SQLite for the Rust database crate: the observed legacy database path does not key/encrypt the database, and the schema/data use standard SQLite constructs. Validate file and schema compatibility through C++-created fixtures; keep SQLCipher/SQLiteMC key management out of this phase unless further evidence shows it is needed for opening existing files.
- Preserve exact existing table/column names, stored format strings, and binary payload bytes; do not perform automatic destructive conversion.
- Treat legacy source and sanitized fixtures as the behavioral oracle. Characterize odd or non-transactional upgrade behavior before deciding whether a safer Rust behavior is compatible.
- Do not silently downgrade an encrypted database or treat a failed open as an empty database. The legacy open call does not configure a key, so encryption behavior remains an explicit unresolved compatibility question for further source/fixture evidence.
- Keep user-data recovery safe: corrupt or unrecognized database files must remain available, and failed restore/upgrade must not replace the only valid copy.
- Phase 4 implementation is scoped to the database/application core; Windows clipboard/window services, add-in ABI, encryption-key management, UI, and packaging remain later phases.

## Validation notes

- 2026-12-16 continuation validation:
  - The native Windows known-folder, registry import, no-replace INI migration, and read-only database work is recorded as complete.
  - Added and verified version-1 `.dto` SQLite export/import APIs and exact zlib payload round-trip coverage.
  - Passed focused database/data-format/search tests and the workspace Clippy gate locally.

- Resume validation on 2026-12-16:
  - Fixed an owned-value compile error in Windows registry subkey enumeration.
  - Fixed two Clippy `chunks_exact(2)` findings in legacy font and registry string decoding.
  - Found and fixed the Windows read-only database gate: `open_database(..., ReadWrite, ...)` now rejects a file whose Windows file permissions are read-only before opening SQLite.
  - `cargo clippy --workspace --all-targets --locked -- --deny warnings` passed.
  - `cargo test --workspace --target x86_64-pc-windows-msvc --locked` passed with 66 crate tests and 5 oracle fixture tests.
  - Windows x64 and ARM64 workspace builds passed under an initialized MSVC environment.
  - The legacy C++ solution cannot complete locally with the available Build Tools: v145 is unavailable and MFC/`afxwin.h` components remain unavailable after the Native Desktop workload attempt.

- Read the phase plan, Phase 2 tracking, Phase 3 tracking, persistence contracts, fixture plan, current SQLite fixture/oracle, and the relevant `DatabaseUtilities.cpp` and `CppSQLite3.cpp` source.
- Repository was clean on branch `rustic` at `a961342` before Phase 4 tracking changes.
- Confirmed stock SQLite compatibility is appropriate for the observed active DB open path; no active key call is made.
- Added `ditto-database` with bundled `rusqlite`, a current-schema initializer, read-only current-schema validator, and a refusal path for non-empty databases.
- Expanded the sanitized legacy fixture to include the full current tables, indexes, and delete-cleanup triggers. Tests compare Rust-created and legacy-fixture schema objects and table columns, and open legacy fixture data through Rust while checking exact UTF-16 payload bytes.
- Verified the Rust delete triggers create tombstones and remove associated format/copy-buffer rows when the tombstone is deleted; verified schema creation refuses to overwrite an existing table and row.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-database --locked` (3 tests).
- Passed `/home/codespace/.cargo/bin/cargo test --workspace --locked` (20 unit/integration tests).
- Passed `/home/codespace/.cargo/bin/cargo clippy --workspace --all-targets --locked -- -D warnings`.
- Passed `/home/codespace/.cargo/bin/cargo fmt --all -- --check` and `git diff --check`.
- Windows x64/ARM64 Rust targets are not installed in this Linux session. The hosted Phase 2 CI gate remains outstanding; Phase 4 is still incomplete.
- The base-schema upgrade uses an injectable Unix timestamp for deterministic `lastPasteDate` initialization and runs as an atomic transaction.
- Added `upgrade_schema` for the established base Main/Data/Types schema. It adds missing order/shortcut/paste/sticky columns, initializes values from `lDate` or the supplied time, creates missing supporting tables/indexes/triggers, and removes obsolete indexes inside one immediate transaction.
- Added `database-legacy.sql`, executed through the SQLite C++ oracle. Migration tests verify preserved rows and binary payloads, deterministic zero-date initialization, current-schema structure, and rollback of DDL/data when an injected trigger rejects migration updates.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-database --locked` (5 tests). One initial assertion expected SQLite REAL-affinity values to decode as integers; it was corrected to read the values as `f64`, matching the schema's declared REAL type.
- `CClip::AddToDB` writes Main and Data rows separately, stores formats in reverse array order so descending Data IDs recover source order, checks duplicates only for negative parent IDs, and updates only `clipOrder` when a duplicate is found. The Rust API represents the legacy global/static duplicate conditions as an explicit `DuplicatePolicy` argument and makes the Main/Data insert atomic.
- `CClip::ModifyMainTable`, `SaveFromEditWnd`, `DeleteClipData.cpp`, and `Misc.cpp` establish the metadata update, payload replacement, trigger-driven delete/tombstone, and group-row contracts. Rust tests cover quote-safe binding, exact binary payloads, duplicate policies, group sentinel values, and rollback when Data insertion fails.
- `COptionsStats::OnInitDialog` reports `COUNT(lID)` from Main and Data. `CClip::GetNewOrder`/`GetNewLastOrder` and sticky-order helpers use extrema with legacy empty-list/default behavior; the Rust crate implements those row counts and extrema.
- Implemented clip/group insertion, metadata update, payload replacement, trigger-driven delete, checksum duplicate policies, row counts, and ordering extrema. `NewClip`/`ClipUpdate` map the fields used by `AddToMainTable` and `ModifyMainTable`; duplicate state is passed explicitly because the C++ behavior partly depends on process-global last-added fields.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-database --locked` (9 tests) and `cargo clippy -p ditto-database --all-targets --locked -- -D warnings`.
- `BackupDB` gzip-compresses the raw database file. `RestoreDB` decompresses into a temp file, validates/upgrades it through `ValidDB`, then moves it to a new name. The Rust implementation will retain gzip compatibility while using a temporary sibling file and no-replace publication so bad or concurrent restore attempts cannot overwrite an existing DB.
- Implemented gzip backup and restore. Restore checks gzip integrity, SQLite `quick_check`, base schema validity, and atomic upgrade before no-replace publication; RAII cleanup removes failed temporary files. Tests verify gzip magic, current schema/data round-trip, exact binary payload preservation, truncated input rejection, and preservation of an existing destination.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-database --locked` (11 tests).
- `GetDefaultDBName`, `CheckDBExists`, `GetDBPath`, and the portable marker check in `Options.cpp` establish path behavior: portable installs store beside the executable/current directory; otherwise defaults are under app data; a missing UNC or non-C drive database is not auto-created; default names increment from `Ditto.db` to `Ditto_1.db`, etc.
- Rust path handling now classifies Windows UNC/drive roots independent of host OS, defers missing network/non-C-drive locations, chooses unoccupied default names, detects the `portable` marker, creates a default database fallback only after preferred-path creation fails, supports explicit read-only opens without creating files, and safely renames unrecognized database files without replacing an existing backup name.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-database --locked` (15 tests), covering path fallback/defer behavior, portable detection, read-only access, and unrecognized-file retention/collision.
- `Options.cpp` stores database path under `DBPath3` in the `Ditto` INI section or registry, initializes copy/paste counters with zero defaults, and sets first-use dates when counters are incremented. `CP_Main.cpp` initializes per-run sent/received counts to zero and captures a startup timestamp.
- The config crate now models `DBPath3`, persisted trip/total copy and paste counters, and per-run sent/received/start-time state. Counter parsing errors and overflow are explicit; mutation tests verify first-use dates, reset semantics, preservation of unrelated values, and no partial counter update on overflow.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-config --locked` (3 tests).
- At this point in the initial implementation, Windows registry APIs, native AppData discovery, and Windows ACL/read-only integration were still pending; the platform-neutral INI/source-selection logic alone did not replace those adapters.
- Added a UTF-8/UTF-16 INI document reader and UTF-16LE writer, preserving unrelated sections and settings while translating preference values. Added settings-source precedence for portable/local INI, package-specific app-data INI, existing app-data INI, and registry fallback; path expansion keeps unresolved variables intact.
- Added sanitized corrupt-database input and tests for corrupt restore retention and concurrent read/write visibility. The existing suite also covers read-only open behavior, failed-upgrade rollback, backup/restore, current and legacy schema fixtures.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-config --locked` (6 tests), `/home/codespace/.cargo/bin/cargo test -p ditto-database -p ditto-config --locked` (23 tests), and `/home/codespace/.cargo/bin/cargo test --workspace --locked`.
- Passed `/home/codespace/.cargo/bin/cargo clippy --workspace --all-targets --locked -- -D warnings`, `/home/codespace/.cargo/bin/cargo fmt --all -- --check`, and `git diff --check`.
- Attempted `/home/codespace/.cargo/bin/cargo check --workspace --locked --target x86_64-pc-windows-gnu`; it could not find the target's `core` crate. Only the `stable-x86_64-unknown-linux-gnu` toolchain is installed, and the standalone `rustup` executable is unavailable.
- The native Windows adapters were still outstanding at the last pre-continuation checkpoint; their implementation and current validation status are recorded below.
- Confirmed the legacy package markers are executable-adjacent `WindowsApp` and `chocolatey` files. Standard installs use roaming AppData; Store and Chocolatey layouts use local AppData with `Ditto_WindowsApp` and `Ditto_ChocolateyApp` suffixes.
- Confirmed legacy registry settings live at `HKCU\\Software\\Ditto`; DWORD and string values are read from the key, while child keys are used as INI sections. Registry values are not deleted by the legacy preference path when settings move to INI.
- The database already requests SQLite read-only or read-write access explicitly and does not create missing files when opening. Windows still needs a platform test that a filesystem read-only database cannot be reopened for writes.
- Implemented Windows known-folder discovery with `SHGetKnownFolderPath`, using executable-adjacent package markers to select roaming versus local AppData. Portable, Windows App, Chocolatey, local INI, AppData INI, and registry precedence continue to use the established selector.
- Added Windows registry enumeration for `HKCU\\Software\\Ditto` and child sections. `REG_SZ`, `REG_EXPAND_SZ`, `REG_DWORD`, and `REG_QWORD` are translated to INI strings; the legacy `DisplayFont6` REG_BINARY `LOGFONTW` blob is converted to the legacy font section fields. Unknown types or malformed values fail explicitly, and the registry is never deleted or rewritten.
- Registry import writes UTF-16LE settings through a same-directory temporary file and `MoveFileW`, which does not replace an existing destination. Missing selected INI files are created with the same no-replace publication behavior.
- Added Windows-gated tests for legacy font conversion/integer registry handling and for read-only file access. These tests are present but could not be executed on this Linux host.
- Added an interrupted-transaction test: closing an uncommitted connection leaves the last committed row intact and `PRAGMA quick_check` reports `ok`.
- Passed `/home/codespace/.cargo/bin/cargo test --workspace --locked` (42 tests), `/home/codespace/.cargo/bin/cargo clippy --workspace --all-targets --locked -- -D warnings`, `/home/codespace/.cargo/bin/cargo fmt --all -- --check`, and `git diff --check`.
- Attempted `/home/codespace/.cargo/bin/cargo check --workspace --locked --target x86_64-pc-windows-gnu`; compilation stopped because the Windows target's `core` crate is not installed. Native Windows code and the x64/ARM64 builds therefore remain unverified; the phase remains in progress.
