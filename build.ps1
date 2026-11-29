#!/usr/bin/env pwsh
<#
.SYNOPSIS
    Build and manage aicontrol-browser on Windows (PowerShell alternative to Makefile).

.DESCRIPTION
    Provides the same targets as the Makefile for Windows users without make:
      build   - Download Aicontrol + yt-dlp, then build the Docker image.
      up      - Build (if needed) and run the container.
      down    - Stop and remove the container.
      reset   - Full rebuild from scratch.
      clean   - Remove downloaded binaries.
      fetch   - Download Aicontrol + yt-dlp binaries only.

.PARAMETER Target
    The action to perform: build, up, down, reset, clean, fetch (default: build).

.PARAMETER Arch
    Target architecture: x86_64 or aarch64 (default: x86_64).

.PARAMETER AicontrolVersion
    Aicontrol version (default: 152.0.4).

.PARAMETER AicontrolRelease
    Aicontrol release channel (default: beta.30).

.PARAMETER ContainerName
    Docker container name (default: aicontrol-browser).

.PARAMETER HostPort
    Host port to map (default: 9377).

.EXAMPLE
    .\build.ps1 up          # Build + run
    .\build.ps1 down        # Stop container
    .\build.ps1 fetch       # Download binaries only
#>

param(
    [ValidateSet('build', 'up', 'down', 'reset', 'clean', 'fetch')]
    [string]$Target = 'build',

    [ValidateSet('x86_64', 'aarch64')]
    [string]$Arch = 'x86_64',

    [string]$AicontrolVersion = '152.0.4',
    [string]$AicontrolRelease = 'beta.30',
    [string]$ContainerName = 'aicontrol-browser',
    [int]$HostPort = 9377
)

$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSCommandPath
$DistDir = Join-Path $ProjectRoot 'dist'
$AicontrolTgz = Join-Path $DistDir "aicontrol-$AicontrolVersion-$AicontrolRelease-lin.$AicontrolArch.tar.gz"
$AicontrolSha = "$AicontrolTgz.sha256"
$YtDlpBin = Join-Path $DistDir "yt-dlp-$Arch"
$ImageTag = "aicontrol-browser:$AicontrolVersion-$Arch"
$ContainerPort = 9377

# Map architecture to Phase A release bundle filenames
if ($Arch -eq 'aarch64') {
    $AicontrolArch = 'arm64'
    $YtDlpSuffix = '_aarch64'
} else {
    $AicontrolArch = 'x86_64'
    $YtDlpSuffix = ''
}

$AicontrolTgz = Join-Path $DistDir "aicontrol-$AicontrolVersion-$AicontrolRelease-lin.$AicontrolArch.tar.gz"
$AicontrolSha = "$AicontrolTgz.sha256"
$AicontrolUrl = "https://github.com/gogibeta/aicontrol-browser/releases/download/browser-v$AicontrolVersion-$AicontrolRelease/aicontrol-$AicontrolVersion-$AicontrolRelease-lin.$AicontrolArch.tar.gz"
$AicontrolShaUrl = "$AicontrolUrl.sha256"
$YtDlpUrl = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux$YtDlpSuffix"

function Write-Step {
    param([string]$Message)
    Write-Host ">>> $Message" -ForegroundColor Cyan
}

function Invoke-Fetch {
    Write-Step "Creating dist directory..."
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null

    if (-not (Test-Path $AicontrolTgz)) {
        Write-Step "Downloading Aicontrol release bundle ($AicontrolArch)..."
        Write-Host "  URL: $AicontrolUrl"
        curl.exe -fSL -o $AicontrolTgz $AicontrolUrl
        curl.exe -fSL -o $AicontrolSha $AicontrolShaUrl
        $expectedHash = (Get-Content $AicontrolSha | Select-Object -First 1).Split(' ')[0].Trim().ToLower()
        $actualHash = (Get-FileHash -Algorithm SHA256 $AicontrolTgz).Hash.ToLower()
        if ($actualHash -ne $expectedHash) {
            Remove-Item -Force $AicontrolTgz
            throw "SHA256 mismatch for $AicontrolTgz (expected $expectedHash, got $actualHash)"
        }
        Write-Host "  Verified SHA256: $actualHash"
        Write-Host "  Downloaded: $(Get-Item $AicontrolTgz | Select-Object -ExpandProperty Length) bytes"
    } else {
        Write-Host "  [SKIP] Aicontrol bundle already downloaded"
    }

    if (-not (Test-Path $YtDlpBin)) {
        Write-Step "Downloading yt-dlp ($Arch)..."
        Write-Host "  URL: $YtDlpUrl"
        curl.exe -L -o $YtDlpBin $YtDlpUrl
        Write-Host "  Downloaded: $(Get-Item $YtDlpBin | Select-Object -ExpandProperty Length) bytes"
    } else {
        Write-Host "  [SKIP] yt-dlp already downloaded"
    }
}

function Invoke-Build {
    Invoke-Fetch

    Write-Step "Building Docker image: $ImageTag"
    docker build `
        --build-arg "ARCH=$Arch" `
        --build-arg "AICONTROL_VERSION=$AicontrolVersion" `
        --build-arg "AICONTROL_RELEASE=$AicontrolRelease" `
        -t $ImageTag `
        -f (Join-Path $ProjectRoot 'Dockerfile') `
        $ProjectRoot
}

function Invoke-Up {
    # Check if image exists
    $imageExists = docker images -q $ImageTag 2>$null
    if (-not $imageExists) {
        Write-Step "Image not found — building first..."
        Invoke-Build
    }

    # Stop & remove existing container
    docker stop $ContainerName 2>$null | Out-Null
    docker rm $ContainerName 2>$null | Out-Null

    Write-Step "Starting container: $ContainerName on port $HostPort"
    docker run -d `
        --restart unless-stopped `
        --name $ContainerName `
        -p "${HostPort}:${ContainerPort}" `
        $ImageTag

    Write-Host "Container started. Server should be available at http://localhost:$HostPort" -ForegroundColor Green
    Write-Host "Check logs: docker logs $ContainerName" -ForegroundColor Gray
}

function Invoke-Down {
    Write-Step "Stopping container: $ContainerName"
    docker stop $ContainerName 2>$null
    docker rm $ContainerName 2>$null
    Write-Host "Container stopped and removed." -ForegroundColor Green
}

function Invoke-Reset {
    Invoke-Down

    Write-Step "Removing Docker image: $ImageTag"
    docker rmi $ImageTag 2>$null

    Invoke-Build
    Invoke-Up
}

function Invoke-Clean {
    Write-Step "Removing dist directory..."
    if (Test-Path $DistDir) {
        Remove-Item -Recurse -Force $DistDir
        Write-Host "Removed: $DistDir" -ForegroundColor Green
    } else {
        Write-Host "Nothing to clean." -ForegroundColor Yellow
    }
}

# --- Main dispatch ---
switch ($Target) {
    'build'  { Invoke-Build }
    'up'     { Invoke-Up }
    'down'   { Invoke-Down }
    'reset'  { Invoke-Reset }
    'clean'  { Invoke-Clean }
    'fetch'  { Invoke-Fetch }
}
