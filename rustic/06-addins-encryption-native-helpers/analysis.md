# Phase 6 analysis

## Confirmed findings

- `Shared/IAddinExports.h` and `Addins/DittoUtil/Exports.h` define a C++ DLL interface using C++ classes, references, `std::vector`, MFC `CString`, and virtual `IClip` interfaces. It is not a stable C ABI that Rust can safely export as-is.
- `DittoUtil` currently advertises four pre-paste functions: `PasteAnyAsText`, `ConvertPathToHtmlImageTag`, `ClearReadOnlyFlag`, and `SetReadOnlyFlag`. `RemoveLineFeeds` has an export but is commented out of the advertised list.
- `PasteAnyAsText` transfers the chosen clipboard payload into a single text format and changes every zero byte/code unit in the backing buffer to a space.
- `RemoveLineFeeds` replaces CRLF in ANSI and UTF-16 text and replaces three specific RTF line tokens.
- `ConvertPathToHtmlImageTag` supports `CF_DIB` temporary-file output and image paths from `CF_HDROP`; the file-writing/UI behavior is Windows/MFC-specific.
- `EncryptDecrypt/Encryption.cpp` uses a packed 140-byte header, SHA-256 password/master-key derivation, a configurable AES-256 ECB transformation count (normally 100,000), AES-256-CBC content encryption with block padding, and SHA-256 header/content hashes.
- The legacy `CNewRandom` seed is assembled from process/UI state and a custom PRNG, not a cryptographically secure OS random source. Rust must use OS-backed randomness while retaining serialized format compatibility.
- `focusdll/focusdll.h` exports focus and keyboard monitor start/stop functions, current focus, and keyboard-capture state. `FocusHighlight` is an MFC diagnostic executable; `ICU_Loader/icu.cpp` exports SQLite extension entry points and implements ICU SQL functions.
- The working tree was clean at Phase 6 start; Phase 5 remains in progress and its Windows test gate is not being reclassified here.

## Decisions and constraints

- Keep native C++ DLLs as the compatibility fallback; do not pretend Rust data types are binary-compatible with the MFC/C++ add-in ABI.
- Implement portable data transformations behind typed Rust APIs first. Keep Windows clipboard ownership, MFC dialog/UI, filesystem attributes, ICU loading, and DLL lifecycle integration as distinct host-specific work.
- Preserve the encrypted data's legacy serialized format and derivation rules. Generate fresh salts/IVs with an OS CSPRNG; reject malformed headers and integrity failures explicitly.
- Limit decryption to at most 1,000,000 key-transform rounds to prevent attacker-controlled headers from triggering unbounded work. The legacy default is 100,000 rounds; values above the cap are explicitly rejected.
- The legacy format uses CBC plus SHA-256 integrity hashes rather than authenticated encryption. Keep it only for stored-data compatibility; do not describe it as a new secure storage format.
- Do not claim complete encrypted-data parity until a fixture produced by the actual C++ implementation and native Windows integration tests are available.

## Native ABI and lifecycle findings

- `DittoUtil` is a DynamicLibrary exporting `DittoAddin(const CDittoInfo&, CDittoAddinInfo&)`, `SupportedFunctions(const CDittoInfo&, FunctionType, std::vector<CFunction>&)`, and function hooks taking `const CDittoInfo&` plus `IClip*`. Although declared `extern "C"`, those C++ class/reference/vector types make this unsuitable as a Rust C ABI. Preserve the existing DLL until the application's add-in loader boundary is explicitly redesigned.
- Its current metadata is "Ditto Utils", add-in version 1, private version 1. The advertised pre-paste hooks are `PasteAnyAsText`, `ConvertPathToHtmlImageTag`, `ClearReadOnlyFlag`, and `SetReadOnlyFlag`. `RemoveLineFeeds` is exported but not advertised in `SupportedFunctions`.
- `IEncryption.h` declares `CreateEncryptionInterface()` and `GetInterfaceVersion()` exports and an `IEncryption` virtual interface (`Release`, `Encrypt`, `Decrypt`, `FreeBuffer`). `EncryptDecrypt.vcxproj` builds a StaticLibrary; no factory definitions are present in the tracked tree, and `src/RecieveSocket.cpp` directly constructs `CEncryption`. Do not treat the Rust crate as a replacement DLL/vtable implementation.
- `focusdll` is a DynamicLibrary. Its `WINAPI` exports are `MonitorFocusChanges(HWND, UINT)`, `StopMonitoringFocusChanges()`, `MonitorKeyboardChanges(HWND, UINT)`, `StopMonitoringKeyboardChanges()`, `GetCurrentFocus()`, `SetCaptureKeys(bool)`, and `GetCaptureKeys()`. Start functions unhook prior hooks and return `TRUE` without checking hook creation; stop functions unhook and clear only selected shared state. Those behaviors and failure semantics need Windows integration tests before replacement.
- `ICU_Loader` is a DynamicLibrary exporting `sqlite3_icu_init(sqlite3*, char**, const sqlite3_api_routines*)` and `sqlite3_icu_regex_flags(int)`. Initialization registers ICU collation, regexp, upper/lower, and LIKE functions. `FocusHighlight` is an MFC Application diagnostic, not a DLL contract.
- Rust equivalents now provide typed metadata/function descriptors; clipboard payload replacement, ANSI/UTF-16/RTF line-feed transforms, UTF conversion, CF_DIB-to-BMP serialization, image-path HTML, read-only path extraction, and a Windows-only `SetFileAttributesW` adapter. The Windows attribute test is cfg-gated and was not executed on this Linux host. UI selection, clipboard ownership, temporary-file lifecycle, complete third-party ABI loading, ICU extension integration, and focus/keyboard hook lifecycle remain unported.

## Validation notes

- Added workspace crates `ditto-addins` and `ditto-encryption`.
- An independent OpenSSL-generated deterministic vector verifies exact 140-byte header serialization, SHA-256 derivation, one AES-256 ECB transform round, CBC/PKCS#7 ciphertext, and byte-for-byte Rust output for the same fixed material. This is a synthetic format vector, not a captured C++ application fixture.
- Encryption tests cover binary/text round trips, default 100,000 rounds, wrong passwords, modified ciphertext, malformed input, empty inputs, and excessive rounds.
- Add-in tests cover exported metadata/function names, ANSI and UTF-16 paste payloads, line-feed replacements, invalid UTF-16, DIB wrapping, image paths/attribute escaping, and legacy read-only path selection.
- Passed `/home/codespace/.cargo/bin/cargo test -p ditto-addins -p ditto-encryption --locked`.
- Passed `/home/codespace/.cargo/bin/cargo test --workspace --locked`.
- Passed `/home/codespace/.cargo/bin/cargo clippy --workspace --all-targets --locked -- -D warnings`.
- Passed `/home/codespace/.cargo/bin/cargo fmt --all -- --check` and `git diff --check`.
- Native MFC/Win32 add-in/helper loading and Windows x64/ARM64 integration remain unverified. Phase 6 remains in progress; the legacy C++ implementations remain the required fallback.

## Resume validation - 2026-12-15

- `git status --short --branch` showed a clean worktree on branch `rustic`.
- Re-ran `/home/codespace/.cargo/bin/cargo test -p ditto-addins -p ditto-encryption --locked`: 14 focused unit tests passed.
- Re-ran `/home/codespace/.cargo/bin/cargo test --workspace --locked`: all workspace unit and integration test targets passed.
- Re-ran `/home/codespace/.cargo/bin/cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- Re-ran `/home/codespace/.cargo/bin/cargo fmt --all -- --check`: passed.
- Cross-checked `ditto-addins` and `ditto-encryption` for both `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`: both passed.
- Confirmed both Windows targets are installed locally, but no Windows host/runner or captured third-party helper/add-in fixtures are available. Native DLL loading and lifecycle execution cannot be completed in this Linux environment.

## Resume validation - 2026-12-16

- Re-ran and passed `cargo clippy --workspace --all-targets --locked -- --deny warnings`.
- Re-ran and passed `cargo test --workspace --target x86_64-pc-windows-msvc --locked`.
- Windows x64 and ARM64 Rust workspace builds passed under an initialized MSVC environment.
- Captured third-party add-in/helper DLL fixtures are still unavailable.
- Native DLL lifecycle remains blocked on a Windows integration host and real helper/add-in binaries.
