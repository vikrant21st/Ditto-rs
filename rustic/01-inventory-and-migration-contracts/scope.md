# Scope, exclusions, dependencies, risks, and owners

## Confirmed scope

- Inventory and contract definition only for migration planning.
- Main application and all named solution projects.
- Database, settings, registry, XML, resources, clipboard formats, add-in ABI, native helpers, installers, portable/AppX/Chocolatey paths, and GitHub/SignPath release paths.
- Preservation of local-first behavior and existing user data.

## Exclusions

- No Rust implementation in Phase 1.
- No C++ removal or legacy fallback removal.
- No behavior changes to the C++ application.
- No speculative third-party add-in rewrite.
- No production database extraction or inclusion of real user data.
- No release or signing operations.

## Dependencies

1. Phase 2 requires a Rust workspace and test harness.
2. Phase 3 depends on named domain contracts.
3. Phase 4 depends on database and fixture contracts.
4. Phases 5 and 6 depend on stable platform and ABI contracts after the database core.
5. Phase 7 depends on core/platform/add-in contracts.
6. Phase 8 depends on Rust artifacts and supported architectures.
7. Phase 9 depends on all prior gates.

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| No real database fixtures in repository | Unknown migration/schema edge cases | Acquire sanitized representative databases in Phase 2 |
| MFC/Win32 behavior is complex | UI/platform parity is hard to automate | Use legacy oracle and documented Windows smoke workflows |
| Mixed x86/x64/ARM64 helper ABI | Loading or structure mismatch | Capture exact exported symbols/structure sizes and test every architecture |
| Encryption compatibility | Data loss or unreadable stored/network payload | Fixture-driven round trips and no format changes |
| Registry/INI migration ambiguity | Settings loss | Test registry, INI, portable, Store, and Chocolatey layouts |
| Clipboard custom formats | Binary format loss | Byte-preserving fixtures and unknown-format tests |
| Release packaging sprawl | Regressed upgrade/uninstall paths | Gate each package separately and preserve rollback |

## Owners

Because named repository owners are not present in the plan or metadata:

- Migration lead: overall scope and contract review
- Database owner: database compatibility fixtures
- Windows platform owner: Win32/platform parity
- Add-in/native owner: ABI/helper/encryption compatibility
- UI owner: resources, themes, localization, workflows
- Release owner: packaging, signing, publishing, rollback
