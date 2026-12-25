---
name: Orcsync CI & Release Hygiene
description: Verify cross-platform compatibility across Linux, Windows, macOS, and Android via GitHub Actions and enforce Orcsync commit/version rules
---

# Orcsync CI & Release Hygiene

Use this skill before committing or pushing changes made on Windows so Linux, macOS, and Android targets stay green.

## Version & Commit Rules (`AGENTS.md`, `release-packages.yml`)
- **Version parity**: `orcsync-core/Cargo.toml` (`version`) and `orcsync-app/pubspec.yaml` (`version` before `+build`) MUST match—`release-packages.yml` fails immediately on mismatch.
- **Commit per ADR/plan phase**: Verify tests + static analysis before committing each phase independently.
- **Separate refactors from features**: Keep mechanical/structural refactors in dedicated commits with zero behavioral change.
- **Docs sync**: When changing SQLite migrations, `ManagementRequest`/`PeerRequest` variants, FFI/MethodChannel APIs, or shipping user-visible fixes, update `docs/agent/*.md` and `CHANGELOG.md`.

## Local Pre-Push Gate (Windows)
Run before pushing:
1. `cd orcsync-app && flutter analyze`
2. Contract drift & round-trip checks (`orcsync-contracts` skill)
3. `cd orcsync-core && cargo test`
4. `cd orcsync-app && flutter test`
5. Optional release packaging smoke test: `pwsh -File .\scripts\package-windows.ps1 -Rebuild`

## Remote Cross-Platform Verification (`gh`)
Because `ci.yml` runs full `make check` on `ubuntu-latest` and `release-packages.yml` builds Linux, Windows, macOS, and Android:
```powershell
gh pr status
gh pr checks --watch
gh run list --limit 5
gh run view <run-id> --log-failed
```
If modifying `orcsync-core` or `orcsync-app` platform code on Windows, verify the PR's `Analyze, Contracts & Tests` (`ci.yml`) check passes on `ubuntu-latest` before merging.
