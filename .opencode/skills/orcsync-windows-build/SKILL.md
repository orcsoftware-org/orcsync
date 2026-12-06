---
name: Orcsync Windows Build & Run
description: Build, test, run, and package Orcsync on Windows using PowerShell equivalents of Makefile targets and scripts/package-windows.ps1
---

# Orcsync Windows Build & Run

Use this skill when compiling, testing, running, or packaging Orcsync on Windows. `Makefile` targets assume bash/GNU make, so run the PowerShell equivalents below directly from the repository root (`orcsync/`).

## Windows Equivalents of `Makefile` Targets

### 1. Rust Core Tests (`make test-core`)
```powershell
Push-Location orcsync-core
cargo test
Pop-Location
```
CI release pipeline (`release-packages.yml`) specifically runs on Windows:
```powershell
Push-Location orcsync-core
cargo test --lib --test spec_compliance_tests --test adr0006_core_features_tests
Pop-Location
```

### 2. Release Daemon (`make daemon`)
Desktop app (`DesktopIpcBackend`) spawns `orcsync-daemon.exe` and checks `binary_mtime_ms` in `daemon_info.json` to replace stale daemons automatically.
```powershell
Push-Location orcsync-core
cargo build --release --bin orcsync-daemon
Pop-Location
```
Output: `orcsync-core\target\release\orcsync-daemon.exe`.

### 3. Flutter Analyze & Tests (`make analyze`, `make test-app`)
Ensure `orcsync-daemon.exe` is built first so e2e tests find it:
```powershell
Push-Location orcsync-app
flutter analyze
flutter test
Pop-Location
```

### 4. Full Verification (`make check` equivalent)
Run in order:
1. `flutter analyze` (in `orcsync-app`)
2. Contract checks (`orcsync-contracts` skill)
3. `cargo test` (in `orcsync-core`)
4. `cargo build --release --bin orcsync-daemon` (in `orcsync-core`)
5. `flutter test` (in `orcsync-app`)

### 5. Build & Package Portable Windows Bundle (`make windows-package`)
```powershell
pwsh -File .\scripts\package-windows.ps1 -Rebuild
```
(Or `powershell -ExecutionPolicy Bypass -File .\scripts\package-windows.ps1 -Rebuild` if PowerShell 7 `pwsh` is not installed.)
This builds:
- `orcsync-core\target\release\orcsync-daemon.exe`
- `orcsync-app\build\windows\x64\runner\Release\orcsync_app.exe`
- Portable zip + `.sha256` in `dist\windows\ORCSync-<version>-windows-x86_64.zip` with bundled MSVC CRT DLLs (`vcruntime140.dll`, `msvcp140.dll`, etc.).

### 6. Run Locally in Dev Mode
Build `orcsync-daemon.exe` first, then run Flutter Windows with `ORCSYNC_DAEMON_BIN` pointing to it (or alongside the runner):
```powershell
$env:ORCSYNC_DAEMON_BIN = (Resolve-Path "orcsync-core\target\release\orcsync-daemon.exe").Path
Push-Location orcsync-app
flutter run -d windows
Pop-Location
```

## Windows-Specific Gotchas
- **File locking & permissions**: Windows fails with `PermissionDenied` when replacing/renaming open files or flushing read-only staging handles; keep atomic rename / retry / file-handle lifetimes tight.
- **File identity**: Zero-byte and hardlink/rename detection on Windows uses `windows-sys` (`Win32_Foundation`, `Win32_Storage_FileSystem`) rather than Unix `ino`/`dev`.
- **Paths**: Handle backslashes, drive letters (`C:\`), case-insensitivity, and `\\?\` extended paths cleanly without breaking Linux/macOS/Android path normalization.
