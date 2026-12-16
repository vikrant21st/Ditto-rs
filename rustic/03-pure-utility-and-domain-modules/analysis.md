# Phase 3 analysis

## Confirmed findings

- Phase 2 established the workspace and a SQLite C++ oracle, but its hosted Windows x64/ARM64 CI gate has not run. The user explicitly directed that Phase 3 proceed despite this blocker; Phase 2 remains `in_progress`.
- Phase 1 maps Phase 3 to the pure-domain contract: deterministic helpers, clipboard aggregation, import/export, search/filter/group/sort/clip comparison, scripts, and add-in-facing value types.
- Rust crates exist for models, data formats, and search, but their public APIs are currently placeholders.
- Legacy helper implementations are in `src/Slugify.h`, `src/WildCardMatch.cpp`, `src/RegExFilterHelper.cpp`, and `src/Crc32Dynamic.cpp`; `CClip::GenerateCRC` in `src/Clip.cpp` initializes CRC state to `0xFFFFFFFF` and complements it after processing formats.
- Legacy text and Unicode aggregators in `src/CF_TextAggregator.cpp` and `src/CF_UnicodeTextAggregator.cpp` append separators only for accepted non-final entries, reject non-terminated payloads, and convert dropped file paths to CRLF-delimited text. `src/HTMLFormatAggregator.cpp` parses CF_HTML byte offsets and serializes fragment metadata.
- Version-1 `.dto` import/export is implemented in `src/Clip_ImportExport.cpp` and uses SQLite rows plus zlib-compressed binary format payloads. Its full contract needs further characterization before porting.
- Existing fixtures are synthetic and cover database, preferences, theme XML, and UTF-8/UTF-16 clipboard payload bytes; there are no Phase 3 legacy utility or `.dto` parity fixtures yet.
- `CClip::GenerateCRC` starts at `0xFFFFFFFF`, streams format payload bytes in order through the CRC table, then complements the state. With `AdjustClipsForCRC` enabled, it additionally normalizes RTF and limits text payload processing to the first NUL terminator.
- `CWildCardMatch::WildMatch` matches UTF-16 string units, recognizes `*`, `?`, and a preceding `^` to make the following pattern unit optional, and optionally limits characters consumed by `*`/`?`. Regex filters use `std::wregex` and whole-string `regex_match`, returning false after invalid patterns are logged.

## Decisions and constraints

- Keep all new behavior platform-neutral and testable without MFC, Win32 clipboard access, or a running application.
- Treat legacy quirks as compatibility requirements only when confirmed by source or fixtures; document unsafe or underspecified edge cases rather than silently normalizing them.
- Do not mark the Phase 3 exit gate complete until shared parity coverage exists. Local Rust tests do not substitute for the still-blocked hosted Windows matrix.
- Phase 3 is in progress by explicit user direction even though Phase 2's hosted CI gate is unresolved. This exception does not change Phase 2's status.
- Implement the legacy CRC table as a streaming update API plus the `CClip::GenerateCRC` initial/final XOR convention; keep RTF/text normalization as separate pending behavior because it depends on Windows clipboard payload semantics.
- Match wildcard behavior over UTF-16 units, not Rust Unicode scalar indices. Return regex compilation errors to callers rather than hiding them; callers can preserve the legacy false-and-log policy at an application boundary.
- Expose MD5 as lowercase hexadecimal for legacy identity compatibility; it is a deterministic format/helper hash and is not to be used as a security primitive.
- RTF CRC normalization must retain the legacy behavior of deleting only the first matching datastore group, skipping parameter tokens escaped by an immediately preceding backslash, and retaining trailing-digit parameters if the digits reach the end of the buffer.
- `aggregate_hdrop_paths` covers only the legacy path-to-text conversion used by CF_TEXT/CF_UNICODETEXT aggregation. It does not construct a Win32 `CF_HDROP` buffer; that platform-facing behavior remains out of scope here.
- Rust's `regex` crate is not a byte-for-byte implementation of `std::wregex`; anchored matching is implemented, but less common syntax and Unicode-category parity still require differential tests before claiming the broader regex contract complete.

## Validation notes

- 2026-12-16 local continuation implementation:
  - Added text whitespace/line-ending normalization and UTF-8/UTF-16LE conversion helpers.
  - Added legacy-oriented slug transliteration and separator handling.
  - Added CF_HTML parsing/serialization with byte-offset and fragment round-trip tests.
  - Added version-1 `.dto` zlib payload, text append, SQLite envelope export, and SQLite envelope import APIs with a round-trip test.
  - Added stable clip domain types plus text/group filtering, sorting, and text comparison APIs.
  - Passed `cargo test -p ditto-data-formats -p ditto-search -p ditto-models -p ditto-database --locked`.
  - Passed `cargo clippy --workspace --all-targets --locked -- --deny warnings`.
  - The remaining shared C++/Rust differential fixture step is not complete because no phase-specific captured legacy utility/serialization fixtures were available.

- Resume validation on 2026-12-16: the full Windows x64 workspace test gate passed, including 66 crate tests plus 5 legacy-oracle fixture tests; the workspace also cross-built for Windows ARM64.

- Initial inspection: Phase plan, Phase 1 contracts/fixtures/persistence docs, Phase 2 tracking, Rust crate placeholders, pull-request workflow, and relevant legacy helper/aggregator/serialization source files.
- Repository was clean on branch `rustic` at `6b514fb` before Phase 3 tracking changes.
- Passed `/home/codespace/.cargo/bin/cargo fmt --all -- --check`.
- Passed `/home/codespace/.cargo/bin/cargo clippy --workspace --all-targets --locked -- -D warnings`.
- Passed `/home/codespace/.cargo/bin/cargo test --workspace --locked`; 17 unit/integration tests passed, including CRC, MD5, RTF normalization, UTF-16 wildcard behavior, regex full matching, and clipboard text aggregation.
- Passed `git diff --check`.
- The first Clippy run flagged `chunks_exact(2)`; replaced it with `as_chunks::<2>()`, preserving the legacy behavior of ignoring an incomplete trailing UTF-16 byte. The final Clippy run passed.
- No shared C++/Rust differential tests have been added yet. The current legacy oracle still covers SQLite only; this phase's parity-suite exit criterion remains pending.
- No Windows x64/ARM64 builds were run in this environment.
- First focused tests caught two incorrect test expectations, not implementation defects: `^` makes the following pattern unit optional, and the original limit-character test inadvertently allowed `x` via the `.exe` suffix. The cases were corrected to test the legacy semantics directly.
