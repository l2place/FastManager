<#
.SYNOPSIS
  Installs the FastManager native messaging host for Chrome, Edge, Brave, Chromium and Firefox.

.DESCRIPTION
  Writes launcher + host manifests under %LOCALAPPDATA%\FastManager\native-host and registers the
  Chromium registry keys (HKCU) and the Firefox manifest under %APPDATA%\Mozilla\NativeMessagingHosts.
  The unpacked Chrome build is pinned to extension ID pepkijaknnhboebbcehcmkjenjpdnnja via its manifest key.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File install-windows.ps1 -Token "your-api-token"
#>
param(
  [string]$Token = "",
  [string]$BridgeUrl = "http://127.0.0.1:17777",
  [string]$PythonPath = "python"
)
$ErrorActionPreference = "Stop"

$hostName = "com.fastmanager.bridge"
$chromeExtId = "pepkijaknnhboebbcehcmkjenjpdnnja"
$firefoxExtId = "fastmanager-bridge@fastmanager.desktop"
$src = Split-Path -Parent $MyInvocation.MyCommand.Path
$installDir = Join-Path $env:LOCALAPPDATA "FastManager\native-host"
New-Item -ItemType Directory -Force -Path $installDir | Out-Null

# 1. Copy the Python host and write config.json
Copy-Item (Join-Path $src "fastmanager_nm.py") (Join-Path $installDir "fastmanager_nm.py") -Force
$configPath = Join-Path $installDir "config.json"
if ($Token -ne "") {
  @{ url = $BridgeUrl; token = $Token } | ConvertTo-Json | Set-Content -Path $configPath -Encoding UTF8
} elseif (-not (Test-Path $configPath)) {
  @{ url = $BridgeUrl; token = "" } | ConvertTo-Json | Set-Content -Path $configPath -Encoding UTF8
  Write-Host "config.json created - paste your FastManager API token into $configPath" -ForegroundColor Yellow
}

# 2. Launcher (native messaging manifests only accept an executable path)
$runtime = Join-Path $installDir ("python-runtime-" + [guid]::NewGuid().ToString("N").Substring(0, 8) + ".exe")
$launcher = Join-Path $installDir "$hostName.cmd"
$pythonResolved = (Get-Command $PythonPath -ErrorAction Stop).Source
Copy-Item $pythonResolved $runtime -Force
$pythonw = Join-Path (Split-Path $pythonResolved) "pythonw.exe"
if (Test-Path $pythonw) {
  Copy-Item $pythonw (Join-Path $installDir "pythonw-runtime.exe") -Force
}
Set-Content -Path $launcher -Encoding ASCII -Value "@echo off`r`n`"$runtime`" `"$installDir\fastmanager_nm.py`" %*"

# 3. Chromium host manifest
$chromeManifest = Join-Path $installDir "$hostName.chrome.json"
$chromeJson = @{
  name = $hostName
  description = "FastManager native messaging bridge"
  path = $launcher
  type = "stdio"
  allowed_origins = @("chrome-extension://$chromeExtId/")
} | ConvertTo-Json -Depth 4
Set-Content -Path $chromeManifest -Value $chromeJson -Encoding UTF8

$regRoots = @(
  "HKCU:\Software\Google\Chrome\NativeMessagingHosts\$hostName",
  "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\$hostName",
  "HKCU:\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\$hostName",
  "HKCU:\Software\Chromium\NativeMessagingHosts\$hostName"
)
foreach ($key in $regRoots) {
  New-Item -Path $key -Force | Out-Null
  Set-ItemProperty -Path $key -Name "(Default)" -Value $chromeManifest
}

# 4. Firefox host manifest
$ffDir = Join-Path $env:APPDATA "Mozilla\NativeMessagingHosts"
New-Item -ItemType Directory -Force -Path $ffDir | Out-Null
$ffManifest = Join-Path $ffDir "$hostName.json"
$ffJson = @{
  name = $hostName
  description = "FastManager native messaging bridge"
  path = $launcher
  type = "stdio"
  allowed_extensions = @($firefoxExtId)
} | ConvertTo-Json -Depth 4
Set-Content -Path $ffManifest -Value $ffJson -Encoding UTF8

Write-Host "FastManager native messaging host installed." -ForegroundColor Green
Write-Host "  Host dir : $installDir"
Write-Host "  Chrome   : $chromeManifest"
Write-Host "  Firefox  : $ffManifest"
Write-Host "  Chrome extension ID: $chromeExtId"
Write-Host "Next: load browser-extension/chrome as an unpacked extension, then set the API token in its options."
