<#
.SYNOPSIS
Builds and packages a Microsoft Store MSIX package (.msix) into dist/windows/
containing orcsync_app.exe, orcsync-daemon.exe, Flutter runtime DLLs, data/,
bundled MSVC CRT DLLs, MSIX visual assets, and a rendered AppxManifest.xml.

.DESCRIPTION
When submitting to Microsoft Partner Center, Microsoft signs the MSIX package
automatically on ingestion, so no Authenticode certificate is required for Store
upload. Supply your Partner Center identity values via parameters or environment
variables:
  -IdentityName           or ORCSYNC_MSIX_IDENTITY_NAME
  -Publisher              or ORCSYNC_MSIX_PUBLISHER
  -PublisherDisplayName   or ORCSYNC_MSIX_PUBLISHER_DISPLAY_NAME

For local sideload testing before Partner Center registration, pass
-AllowPlaceholderIdentity (and optionally -TestCertThumbprint).
#>
[CmdletBinding()]
param(
    [switch]$Rebuild,
    [string]$IdentityName = $env:ORCSYNC_MSIX_IDENTITY_NAME,
    [string]$Publisher = $env:ORCSYNC_MSIX_PUBLISHER,
    [string]$PublisherDisplayName = $env:ORCSYNC_MSIX_PUBLISHER_DISPLAY_NAME,
    [string]$TestCertThumbprint = "",
    [switch]$AllowPlaceholderIdentity
)

$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$CargoToml = Join-Path $RootDir "orcsync-core\Cargo.toml"
$DaemonBin = Join-Path $RootDir "orcsync-core\target\release\orcsync-daemon.exe"
$MsixSourceDir = Join-Path $RootDir "orcsync-app\windows\msix"
$ManifestTemplate = Join-Path $MsixSourceDir "AppxManifest.xml.template"
$AssetsDir = Join-Path $MsixSourceDir "Assets"
$DistDir = Join-Path $RootDir "dist\windows"

if ([string]::IsNullOrWhiteSpace($IdentityName) -or
    [string]::IsNullOrWhiteSpace($Publisher) -or
    [string]::IsNullOrWhiteSpace($PublisherDisplayName)) {
    if ($AllowPlaceholderIdentity) {
        if ([string]::IsNullOrWhiteSpace($IdentityName)) { $IdentityName = "ORCSoftware.ORCSync.Dev" }
        if ([string]::IsNullOrWhiteSpace($Publisher)) { $Publisher = "CN=ORCSoftware-Dev" }
        if ([string]::IsNullOrWhiteSpace($PublisherDisplayName)) { $PublisherDisplayName = "ORCSoftware" }
        Write-Warning "Using placeholder MSIX identity ($IdentityName / $Publisher) for local testing only."
    } else {
        throw @"
Missing Partner Center MSIX identity values.
Set -IdentityName, -Publisher, and -PublisherDisplayName (or env vars ORCSYNC_MSIX_IDENTITY_NAME,
ORCSYNC_MSIX_PUBLISHER, ORCSYNC_MSIX_PUBLISHER_DISPLAY_NAME) from Partner Center ->
Product management -> Product identity.

For local sideload testing before reserving the app, pass -AllowPlaceholderIdentity.
"@
    }
}

$VersionMatch = Select-String -Path $CargoToml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
$Version = if ($VersionMatch) { $VersionMatch.Matches[0].Groups[1].Value } else { "0.0.0" }
$BaseVersionParts = ($Version -split '[-+]')[0] -split '\.'
if ($BaseVersionParts.Count -lt 3) {
    throw "Could not parse semantic version from $CargoToml (got '$Version')"
}
# Microsoft Store requires a 4-part MSIX version ending in .0 (the Store reserves the 4th segment).
$MsixVersion = "$($BaseVersionParts[0]).$($BaseVersionParts[1]).$($BaseVersionParts[2]).0"

function Find-WindowsSdkTool {
    param([string]$ToolName)
    $cmd = Get-Command $ToolName -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $kitRoot = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
    if (Test-Path $kitRoot) {
        $found = Get-ChildItem -Path $kitRoot -Filter $ToolName -Recurse -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($found) { return $found.FullName }
    }
    throw "Could not locate $ToolName. Install the Windows 10/11 SDK."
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

function Escape-XmlValue {
    param([string]$Value)
    return [System.Security.SecurityElement]::Escape($Value)
}

if (-not (Test-Path $ManifestTemplate)) {
    throw "Missing MSIX manifest template: $ManifestTemplate"
}
if (-not (Test-Path $AssetsDir)) {
    throw "Missing MSIX Assets directory: $AssetsDir"
}

$MakeAppx = Find-WindowsSdkTool -ToolName "makeappx.exe"
Write-Host "Using makeappx: $MakeAppx"

# Reuse package-windows.ps1 build logic or build if missing / -Rebuild requested
$BundleCandidates = @(
    (Join-Path $RootDir "orcsync-app\build\windows\x64\runner\Release"),
    (Join-Path $RootDir "orcsync-app\build\windows\runner\Release")
)
$ExistingBundle = $BundleCandidates | Where-Object { Test-Path (Join-Path $_ "orcsync_app.exe") } | Select-Object -First 1

if ($Rebuild.IsPresent -or (-not (Test-Path $DaemonBin))) {
    Write-Host "Building orcsync-daemon.exe (release)..."
    Push-Location (Join-Path $RootDir "orcsync-core")
    try {
        cargo build --release --bin orcsync-daemon
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

if ($Rebuild.IsPresent -or (-not $ExistingBundle)) {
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

$StageDir = Join-Path ([System.IO.Path]::GetTempPath()) ("orcsync-msix-stage-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

try {
    Copy-Item -Path (Join-Path $BundleDir "*") -Destination $StageDir -Recurse -Force
    Copy-Item -Path $DaemonBin -Destination (Join-Path $StageDir "orcsync-daemon.exe") -Force

    # Bundle MSVC CRT runtime DLLs so the MSIX runs cleanly without separate VC++ Redistributable.
    $VcRedistDir = Find-VcRedistDir
    if ($VcRedistDir) {
        Write-Host "Bundling MSVC CRT runtime DLLs from $VcRedistDir"
        Get-ChildItem -Path $VcRedistDir -Filter "*.dll" | ForEach-Object {
            Copy-Item -Path $_.FullName -Destination (Join-Path $StageDir $_.Name) -Force
        }
    } else {
        Write-Warning "VCToolsRedistDir not found via vswhere; falling back to System32 CRT DLLs."
        foreach ($dll in @("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "concrt140.dll")) {
            $sysDll = Join-Path $env:SystemRoot "System32\$dll"
            if (Test-Path $sysDll) {
                Copy-Item -Path $sysDll -Destination (Join-Path $StageDir $dll) -Force
            }
        }
    }

    foreach ($req in @("orcsync_app.exe", "orcsync-daemon.exe", "flutter_windows.dll", "vcruntime140.dll", "msvcp140.dll")) {
        if (-not (Test-Path (Join-Path $StageDir $req))) {
            throw "Required MSIX payload file '$req' is missing from $StageDir"
        }
    }

    $StagedAssets = Join-Path $StageDir "Assets"
    Copy-Item -Path $AssetsDir -Destination $StagedAssets -Recurse -Force

    $ManifestContent = Get-Content -Path $ManifestTemplate -Raw -Encoding UTF8
    $ManifestContent = $ManifestContent.Replace("__IDENTITY_NAME__", (Escape-XmlValue $IdentityName))
    $ManifestContent = $ManifestContent.Replace("__PUBLISHER__", (Escape-XmlValue $Publisher))
    $ManifestContent = $ManifestContent.Replace("__PUBLISHER_DISPLAY_NAME__", (Escape-XmlValue $PublisherDisplayName))
    $ManifestContent = $ManifestContent.Replace("__VERSION__", (Escape-XmlValue $MsixVersion))

    $StagedManifest = Join-Path $StageDir "AppxManifest.xml"
    [System.IO.File]::WriteAllText($StagedManifest, $ManifestContent, (New-Object System.Text.UTF8Encoding($false)))

    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
    $MsixName = "ORCSync-$Version-windows-x64.msix"
    $MsixPath = Join-Path $DistDir $MsixName
    $ShaPath = "$MsixPath.sha256"
    Remove-Item -Path $MsixPath, $ShaPath -Force -ErrorAction SilentlyContinue

    & $MakeAppx pack /d $StageDir /p $MsixPath /o
    if ($LASTEXITCODE -ne 0) {
        throw "makeappx.exe pack failed with exit code $LASTEXITCODE"
    }

    if (-not [string]::IsNullOrWhiteSpace($TestCertThumbprint)) {
        $SignTool = Find-WindowsSdkTool -ToolName "signtool.exe"
        Write-Host "Signing MSIX for local sideload testing using cert thumbprint $TestCertThumbprint..."
        & $SignTool sign /fd SHA256 /sha1 $TestCertThumbprint $MsixPath
        if ($LASTEXITCODE -ne 0) {
            throw "signtool.exe failed with exit code $LASTEXITCODE"
        }
    }

    $Hash = (Get-FileHash -Path $MsixPath -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -Path $ShaPath -Value "$Hash  $MsixName" -Encoding Ascii

    Write-Host "Packaged Windows MSIX:"
    Write-Host "  $MsixPath (Identity Version: $MsixVersion)"
    Write-Host "  $ShaPath"
} finally {
    Remove-Item -Path $StageDir -Recurse -Force -ErrorAction SilentlyContinue
}
