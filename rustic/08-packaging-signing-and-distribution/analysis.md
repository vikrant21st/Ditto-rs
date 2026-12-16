# Phase 8 analysis

## Confirmed findings

- The x64 legacy installer reads `Release64\Ditto.exe`, includes `ICU_Loader.dll`, `Addins\DittoUtil.dll`, and legacy MFC/VC++ runtime DLLs.
- The portable batch builds a `Ditto` directory and ZIP, including executable, language, themes, and add-ins.
- GitHub and SignPath release steps are legacy/CI-dependent and are explicitly out of scope.
- ARM64 installer and targets are explicitly excluded.

## Decisions and constraints

- Add package-neutral Rust contracts before changing the legacy installer.
- Do not modify or retire the legacy installer, Chocolatey, AppX, or ARM64 paths in this phase.
- A package script may stage only an existing Rust release layout; it must not silently substitute the legacy `Ditto.exe`.
- X64 host/integration validation is blocked until a Rust executable exists and signing approval is available.

## Findings

- No Rust `[[bin]]` target currently produces `Ditto.exe`; only library crates exist.
- Existing work contains an MFC/Win32 application and should remain the fallback and source layout oracle.
- The x64 Rust artifact contract is represented in `ditto-packaging`, including resource directories and upgrade-preservation defaults.

## Validation notes

- Added `ditto-packaging` focused tests.
- `cargo test -p ditto-packaging --locked` passed with 3 tests.
- `cargo test --workspace --locked` passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` passed.
- `cargo fmt --all` passed.
- `git diff --check` passed.
- `BuildRustPortable.ps1` passed a synthetic staging smoke test that created required directories and a ZIP, with cleanup afterward.
- The script did not stage a real Rust executable because no `[[bin]]` target currently produces `Ditto.exe`.
