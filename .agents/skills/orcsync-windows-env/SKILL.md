---
name: Orcsync Windows Environment Setup
description: Check, install, and verify Windows build prerequisites for Orcsync (MSVC Build Tools, Rust toolchain >=1.85, Flutter SDK ^3.14.0, and package restore)
---

# Orcsync Windows Environment Setup

Use this skill when setting up or diagnosing the Windows development environment for `orcsync-core` (Rust) and `orcsync-app` (Flutter).

## Required Tooling

| Component | Requirement | Notes |
| --- | --- | --- |
| **Visual Studio C++ Build Tools** | `Microsoft.VisualStudio.Component.VC.Tools.x86.x64`, Windows 10/11 SDK, CMake | Required by both Rust (`x86_64-pc-windows-msvc`) and `flutter build windows`, plus CRT DLL bundling in `scripts/package-windows.ps1`. |
| **Rust** | `rustup` + `stable-x86_64-pc-windows-msvc` (`rustc` / `cargo` MSRV `>= 1.85`, Edition `2024`) | Check `orcsync-core/Cargo.toml` `rust-version`. |
| **Flutter SDK** | Stable channel, Dart SDK `^3.14.0` | Required by `orcsync-app/pubspec.yaml`. |
| **Git & GitHub CLI** | `git`, `gh` | Already used for repo access and CI checks. |

## Step 1: Audit Current Environment

Run in PowerShell (refresh `PATH` from registry first if tools were recently installed):

```powershell
$env:Path = [System.Environment]::GetEnvironmentVariable("Path","Machine") + ";" + [System.Environment]::GetEnvironmentVariable("Path","User")
foreach ($cmd in @("git", "gh", "rustup", "rustc", "cargo", "flutter", "dart", "cmake", "cl")) {
  $found = Get-Command $cmd -ErrorAction SilentlyContinue
  if ($found) { "$cmd -> $($found.Source)" } else { "$cmd -> MISSING" }
}
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
  & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
```

## Step 2: Install Missing Components via `winget`

Check exact `winget` package IDs before installing, and pass `--accept-package-agreements --accept-source-agreements`:

1. **Visual Studio 2022 Build Tools (Desktop development with C++)**:
   - Install `Microsoft.VisualStudio.2022.BuildTools` with C++ workload (`--override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`), which provides MSVC `cl.exe`, Windows SDK, CMake, Ninja, and `VC\Redist\MSVC\...\x64\Microsoft.VC*.CRT` needed by `scripts/package-windows.ps1`.
   - Note: VS installer requires elevation (UAC prompt) and takes several minutes.
2. **Rust (`Rustlang.Rustup`)**:
   - Install via `winget install --id Rustlang.Rustup -e --accept-package-agreements --accept-source-agreements`.
   - Ensure the default toolchain is installed and `>= 1.85`:
     ```powershell
     rustup default stable-x86_64-pc-windows-msvc
     rustc --version
     cargo --version
     ```
- **Flutter SDK**:
   - Check if `winget` has an official/clean Flutter package or install via `git clone https://github.com/flutter/flutter.git -b stable C:\src\flutter` (if `winget` only offers third-party or outdated bundles, prefer official git/archive under `C:\src\flutter` and add `C:\src\flutter\bin` to User `PATH`).
   - Verify Dart SDK satisfies `^3.14.0`:
     ```powershell
     flutter --version
     flutter config --enable-windows-desktop
     flutter doctor -v
     ```
   - **Windows Developer Mode**: `orcsync-app` uses Flutter plugins (`file_selector`), so `flutter build windows` / `flutter run -d windows` requires symlink support. If `AllowDevelopmentWithoutDevLicense` is not `1`, enable **Developer Mode** in Windows Settings (`start ms-settings:developers`).

## Step 3: Restore Dependencies & Smoke-Check

From `orcsync/`:

```powershell
cd orcsync-app
flutter pub get
cd ..\orcsync-core
cargo fetch
```

Verify both `rustc --version` (`>= 1.85.0`) and `flutter doctor` report Windows toolchain + Visual Studio C++ ready with no blocking errors.
