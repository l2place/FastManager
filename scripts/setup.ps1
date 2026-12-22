<#
.SYNOPSIS
  One-command developer setup for FastManager on Windows.

.DESCRIPTION
  Checks Node.js and Rust, installs the npm dependencies, runs the frontend
  type-check/build and optionally launches the app or builds the Windows
  installers (NSIS setup + MSI) into src-tauri\target\release\bundle.

.PARAMETER Build
  Also build the release installers: npm run tauri build
.PARAMETER Dev
  After setup, start the desktop app in development mode: npm run tauri dev

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts/setup.ps1
  powershell -ExecutionPolicy Bypass -File scripts/setup.ps1 -Build
#>
param(
  [switch]$Build,
  [switch]$Dev
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
  Write-Host ""
  Write-Host "  FastManager - developer setup" -ForegroundColor White
  Write-Host ""

  function Require-Command($name, $hint) {
    if (-not (Get-Command $name -ErrorAction SilentlyContinue)) {
      Write-Host "  [missing] $name is not installed." -ForegroundColor Red
      Write-Host "            $hint" -ForegroundColor Yellow
      exit 1
    }
  }

  Require-Command "node" "Install Node.js 18+ (22 recommended) from https://nodejs.org"
  if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue)) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $cargoBin) { $env:PATH = "$cargoBin;$env:PATH" }
  }
  Require-Command "cargo" "Install Rust via https://rustup.rs (stable toolchain, then reopen the terminal)."
  Require-Command "npm" "npm ships with Node.js."

  Write-Host ("  node    : " + (node --version))
  Write-Host ("  npm     : " + (npm --version))
  Write-Host ("  rustc   : " + (rustc --version))
  Write-Host ""

  # WebView2 check (Windows 10/11 ships it; inform only).
  $wv2 = Get-ItemProperty -Path "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" -ErrorAction SilentlyContinue
  if (-not $wv2) {
    Write-Host "  hint: WebView2 runtime not detected - Tauri needs it (usually preinstalled on Windows 11)." -ForegroundColor Yellow
    Write-Host "        https://developer.microsoft.com/microsoft-edge/webview2/" -ForegroundColor Yellow
  }

  if (Test-Path "package-lock.json") {
    Write-Host "  Installing frontend dependencies (npm ci)..." -ForegroundColor Cyan
    npm ci --no-audit --no-fund
  } else {
    Write-Host "  Installing frontend dependencies (npm install)..." -ForegroundColor Cyan
    npm install --no-audit --no-fund
  }
  if ($LASTEXITCODE -ne 0) { throw "npm install failed" }

  Write-Host "  Type-checking and building frontend (npm run build)..." -ForegroundColor Cyan
  npm run build
  if ($LASTEXITCODE -ne 0) { throw "npm run build failed" }

  Write-Host ""
  Write-Host "  Frontend ready." -ForegroundColor Green

  if ($Build) {
    Write-Host "  Building installers (npm run tauri build) - the first Rust release compile takes a few minutes..." -ForegroundColor Cyan
    npm run tauri build
    if ($LASTEXITCODE -ne 0) { throw "npm run tauri build failed" }
    Write-Host ""
    Write-Host "  Installers:" -ForegroundColor Green
    Get-ChildItem "src-tauri\target\release\bundle\nsis\*.exe","src-tauri\target\release\bundle\msi\*.msi" -ErrorAction SilentlyContinue |
      ForEach-Object { Write-Host ("    " + $_.FullName) }
  } elseif ($Dev) {
    Write-Host "  Starting FastManager in development mode..." -ForegroundColor Cyan
    npm run tauri dev
  } else {
    Write-Host "  Next steps:" -ForegroundColor White
    Write-Host "    npm run tauri dev          run the desktop app in development"
    Write-Host "    npm run tauri build        build installers for this platform"
    Write-Host "    scripts\setup.ps1 -Build   setup + build installers in one go"
  }
} finally {
  Pop-Location
}
