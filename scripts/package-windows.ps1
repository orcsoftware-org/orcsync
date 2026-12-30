<#
.SYNOPSIS
Builds and packages a portable Windows x86_64 archive (.zip) into dist/windows/
containing the Flutter desktop bundle (orcsync_app.exe, DLLs, data/),
orcsync-daemon.exe, and bundled MSVC C/C++ runtime DLLs so it runs without
requiring a separate Visual C++ Redistributable installation.
#>
[CmdletBinding()]
param(
    [switch]$Rebuild
)

$ErrorActionPreference = "Stop"

foreach ($varName in @("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")) {
    $val = [Environment]::GetEnvironmentVariable($varName)
    if ($val -and ($val -match 'target-cpu=(?!x86-64(?:\s|$|\x1f))\S+')) {
        throw "$varName contains non-baseline target-cpu flags ('$val'), which breaks older x64 CPUs."
    }
}
foreach ($varName in @("CL", "_CL_", "CFLAGS", "CXXFLAGS")) {
    $val = [Environment]::GetEnvironmentVariable($varName)
    if ($val -and ($val -match '(/arch:AVX\S*|-march=(?!x86-64(?:\s|$))\S+)')) {
        throw "$varName contains non-baseline CPU flags ('$val'), which breaks older x64 CPUs."
    }
}

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$CargoToml = Join-Path $RootDir "orcsync-core\Cargo.toml"
$DaemonBin = Join-Path $RootDir "orcsync-core\target\release\orcsync-daemon.exe"
$DistDir = Join-Path $RootDir "dist\windows"

$VersionMatch = Select-String -Path $CargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
$Version = if ($VersionMatch) { $VersionMatch.Matches[0].Groups[1].Value } else { "0.0.0" }

$PkgDirName = "ORCSync-$Version"
$ArchiveName = "ORCSync-$Version-windows-x86_64.zip"
$ArchivePath = Join-Path $DistDir $ArchiveName
$ShaPath = "$ArchivePath.sha256"

function Test-InputsNewerThan {
    param(
        [string[]]$Paths,
        [string]$TargetFile
    )
    if (-not (Test-Path $TargetFile)) { return $true }
    $TargetTime = (Get-Item $TargetFile).LastWriteTimeUtc
    foreach ($p in $Paths) {
        if (-not (Test-Path $p)) { continue }
        $item = Get-Item $p
        if ($item.PSIsContainer) {
            $newer = Get-ChildItem -Path $p -Recurse -File | Where-Object { $_.LastWriteTimeUtc -gt $TargetTime } | Select-Object -First 1
            if ($newer) { return $true }
        } elseif ($item.LastWriteTimeUtc -gt $TargetTime) {
            return $true
        }
    }
    return $false
}

function Find-VcRedistDir {
    $candidates = @()
    if ($env:VCToolsRedistDir -and (Test-Path $env:VCToolsRedistDir)) {
        $candidates += $env:VCToolsRedistDir
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        if ($vsPath) {
            $redistRoot = Join-Path $vsPath "VC\Redist\MSVC"
            if (Test-Path $redistRoot) {
                $dirs = Get-ChildItem -Path $redistRoot -Directory | Sort-Object Name -Descending
                foreach ($d in $dirs) {
                    $candidates += (Join-Path $d.FullName "x64")
                }
            }
        }
    }
    foreach ($base in $candidates) {
        if (-not (Test-Path $base)) { continue }
        $crt = Get-ChildItem -Path $base -Directory -Filter "Microsoft.VC*.CRT" -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -notlike "*onecore*" } |
            Select-Object -First 1
        if ($crt) { return $crt.FullName }
    }
    return $null
}

$NeedsDaemon = $Rebuild.IsPresent -or (Test-InputsNewerThan -Paths @(
    (Join-Path $RootDir "orcsync-core\src"),
    (Join-Path $RootDir "orcsync-core\Cargo.toml"),
    (Join-Path $RootDir "orcsync-core\Cargo.lock")
) -TargetFile $DaemonBin)

if ($NeedsDaemon) {
    Write-Host "Building orcsync-daemon.exe (release)..."
    Push-Location (Join-Path $RootDir "orcsync-core")
    try {
        cargo build --release --bin orcsync-daemon
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

$BundleCandidates = @(
    (Join-Path $RootDir "orcsync-app\build\windows\x64\runner\Release"),
    (Join-Path $RootDir "orcsync-app\build\windows\runner\Release")
)
$ExistingBundle = $BundleCandidates | Where-Object { Test-Path (Join-Path $_ "orcsync_app.exe") } | Select-Object -First 1
$NeedsApp = $Rebuild.IsPresent -or (-not $ExistingBundle) -or (Test-InputsNewerThan -Paths @(
    (Join-Path $RootDir "orcsync-app\lib"),
    (Join-Path $RootDir "orcsync-app\windows"),
    (Join-Path $RootDir "orcsync-app\assets"),
    (Join-Path $RootDir "orcsync-app\pubspec.yaml")
) -TargetFile (Join-Path $ExistingBundle "orcsync_app.exe"))

if ($NeedsApp) {
    Write-Host "Building ORCSync App (Windows release)..."
    Push-Location (Join-Path $RootDir "orcsync-app")
    try {
        flutter build windows --release
        if ($LASTEXITCODE -ne 0) { throw "flutter build windows failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

$BundleDir = $BundleCandidates | Where-Object { Test-Path (Join-Path $_ "orcsync_app.exe") } | Select-Object -First 1
if (-not $BundleDir) {
    throw "Could not locate built Windows runner Release directory."
}

$StageParent = Join-Path ([System.IO.Path]::GetTempPath()) ("orcsync-win-stage-" + [System.Guid]::NewGuid().ToString("N"))
$StageDir = Join-Path $StageParent $PkgDirName
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

try {
    Copy-Item -Path (Join-Path $BundleDir "*") -Destination $StageDir -Recurse -Force
    Copy-Item -Path $DaemonBin -Destination (Join-Path $StageDir "orcsync-daemon.exe") -Force

    # Bundle MSVC C/C++ runtime DLLs next to orcsync_app.exe so the portable zip runs
    # on fresh Windows 10/11 installations without needing VC++ Redistributable installed.
    $CrtDLLs = @("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "concrt140.dll")
    $VcRedistDir = Find-VcRedistDir
    if ($VcRedistDir) {
        Write-Host "Bundling MSVC CRT runtime DLLs from $VcRedistDir"
        Get-ChildItem -Path $VcRedistDir -Filter "*.dll" | ForEach-Object {
            Copy-Item -Path $_.FullName -Destination (Join-Path $StageDir $_.Name) -Force
        }
    } else {
        Write-Warning "VCToolsRedistDir not found via vswhere; falling back to System32 CRT DLLs."
        foreach ($dll in $CrtDLLs) {
            $sysDll = Join-Path $env:SystemRoot "System32\$dll"
            if (Test-Path $sysDll) {
                Copy-Item -Path $sysDll -Destination (Join-Path $StageDir $dll) -Force
            }
        }
    }

    foreach ($req in @("vcruntime140.dll", "msvcp140.dll")) {
        if (-not (Test-Path (Join-Path $StageDir $req))) {
            throw "Required portable runtime DLL '$req' is missing from $StageDir"
        }
    }

    $ReadmeContent = @"
ORCSync $Version (Portable Windows x86_64)

Quick Start:
  Double-click orcsync_app.exe

Optional flags (from PowerShell or Command Prompt):
  .\orcsync_app.exe --display-name "My PC" --data-dir "$env:LOCALAPPDATA\orcsync"

Notes:
  - Self-contained portable folder: includes orcsync_app.exe, Flutter runtime,
    orcsync-daemon.exe, and MSVC runtime DLLs. No installation or external
    dependencies are required on Windows 10/11 (x64).
  - Data is stored under %LOCALAPPDATA%\orcsync by default.
  - Firewall: If other devices on Wi-Fi cannot connect to this PC, allow
    orcsync-daemon.exe (inbound TCP port 49210 and UDP port 42024) on both
    Private and Public networks in Windows Defender Firewall.
"@
    Set-Content -Path (Join-Path $StageDir "README.txt") -Value $ReadmeContent -Encoding UTF8

    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
    Remove-Item -Path $ArchivePath, $ShaPath -Force -ErrorAction SilentlyContinue

    Compress-Archive -Path $StageDir -DestinationPath $ArchivePath -CompressionLevel Optimal
    $Hash = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -Path $ShaPath -Value "$Hash  $ArchiveName" -Encoding Ascii

    Write-Host "Packaged portable Windows archive:"
    Write-Host "  $ArchivePath"
    Write-Host "  $ShaPath"
} finally {
    Remove-Item -Path $StageParent -Recurse -Force -ErrorAction SilentlyContinue
}
