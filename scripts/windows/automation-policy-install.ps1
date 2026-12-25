param(
  [ValidateSet("normal_installed", "force_installed")]
  [string]$Mode = "normal_installed",
  [Parameter(Mandatory = $true)][string]$BackupDir,
  [string]$CrxDir = "",
  [string]$PiExtensionDir = "",
  [string]$PiVendorDir = "",
  [string[]]$PiPairingFile = @(),
  [string]$PolicyRoot = "HKCU:\Software\Policies\Helium",
  [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$utf8 = New-Object System.Text.UTF8Encoding $false
$repository = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $CrxDir) { $CrxDir = Join-Path $repository "docs\automation-extension" }
if (-not (Test-Path -LiteralPath $CrxDir -PathType Container)) { throw "automation-policy-install: -CrxDir '$CrxDir' is not a folder" }
$idFile = Join-Path $CrxDir "id.txt"
$id = if (Test-Path -LiteralPath $idFile) { (Get-Content -LiteralPath $idFile -Raw).Trim() } else { "" }
if ($id -notmatch '^[a-p]{32}$') { throw "automation-policy-install: '$idFile' has no extension id" }
$updateUrl = "https://raw.githubusercontent.com/lop-spec/ardia/fork/windows-stability/docs/automation-extension/update.xml"
$policyRoot = $PolicyRoot
$settingsKey = Join-Path $policyRoot "ExtensionSettings"
if ($policyRoot -like 'HKCU:\*') { $regPolicyPath = 'HKCU\' + $policyRoot.Substring(6) } else { $regPolicyPath = $policyRoot }

$backup = [System.IO.Path]::GetFullPath($BackupDir)
New-Item -ItemType Directory -Path $backup -Force | Out-Null
$manifestPath = Join-Path $backup "restore-manifest.json"
if (Test-Path -LiteralPath $manifestPath -PathType Leaf) {
  throw "automation-policy-install: '$manifestPath' already exists; run automation-policy-uninstall.ps1 with this backup folder first"
}

$configs = @()
if ($PiExtensionDir) { $configs += (Join-Path $PiExtensionDir "pi-background-config.mjs") }
if ($PiVendorDir) { $configs += (Join-Path $PiVendorDir "pi-background-config.mjs") }
$piBackupDir = Join-Path $backup "pi-config-backup"
$planned = @()
foreach ($config in $configs) {
  if (-not (Test-Path -LiteralPath $config -PathType Leaf)) { throw "automation-policy-install: '$config' is missing" }
  $text = [System.IO.File]::ReadAllText($config)
  if ($text -notmatch "extensionId:\s*'([a-p]{32})'") { throw "automation-policy-install: '$config' has no extensionId literal" }
  $previousId = $Matches[1]
  if (-not (Test-Path -LiteralPath $piBackupDir)) { New-Item -ItemType Directory -Path $piBackupDir -Force | Out-Null }
  $slot = [guid]::NewGuid().ToString("N")
  $copy = Join-Path $piBackupDir ("pi-background-config-" + $slot + ".mjs")
  Copy-Item -LiteralPath $config -Destination $copy -Force
  $rewritten = [System.Text.RegularExpressions.Regex]::Replace($text, "extensionId:\s*'[a-p]{32}'", ("extensionId: '" + $id + "'"), 1)
  $planned += [ordered]@{ file = $config; backup = $copy; previousId = $previousId; sha256 = (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash.ToLowerInvariant(); rewritten = $rewritten }
}

$pairingBackups = @()
if ($PiPairingFile.Count -gt 0) {
  $pairingBackupDir = Join-Path $backup "pairing-backup"
  New-Item -ItemType Directory -Path $pairingBackupDir -Force | Out-Null
  foreach ($pairing in $PiPairingFile) {
    if (-not (Test-Path -LiteralPath $pairing -PathType Leaf)) { throw "automation-policy-install: pairing file '$pairing' is missing" }
    $full = (Resolve-Path -LiteralPath $pairing).Path
    $slot = [guid]::NewGuid().ToString("N")
    $copy = Join-Path $pairingBackupDir ("pairing-" + $slot + [System.IO.Path]::GetExtension($full))
    Copy-Item -LiteralPath $full -Destination $copy -Force
    $pairingBackups += [ordered]@{ file = $full; backup = $copy; sha256 = (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash.ToLowerInvariant() }
  }
}

$regExe = Join-Path $env:SystemRoot "System32\reg.exe"
$existedBefore = $false
if (-not $DryRun) {
  & $regExe query $regPolicyPath 2>$null | Out-Null
  if ($LASTEXITCODE -eq 0) {
    $existedBefore = $true
    & $regExe export $regPolicyPath (Join-Path $backup "helium-policies.reg") /y | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "automation-policy-install: reg export failed" }
  }
}
$settingsKeyExisted = [bool](Test-Path -LiteralPath $settingsKey)
$previousValue = $null
if (-not $DryRun -and $settingsKeyExisted) {
  $existing = Get-ItemProperty -LiteralPath $settingsKey -Name $id -ErrorAction SilentlyContinue
  if ($existing) { $previousValue = [string]$existing.$id }
}
$marker = [ordered]@{
  extensionId = $id
  mode = $Mode
  updateUrl = $updateUrl
  policyRoot = $policyRoot
  policyKeyExisted = $existedBefore
  settingsKeyExisted = $settingsKeyExisted
  previousValue = $previousValue
  piBackups = @($planned | ForEach-Object { [ordered]@{ file = $_.file; backup = $_.backup; previousId = $_.previousId; sha256 = $_.sha256 } })
  pairingBackups = @($pairingBackups)
  completed = $false
  dryRun = [bool]$DryRun
  createdAt = (Get-Date).ToUniversalTime().ToString("o")
}
[System.IO.File]::WriteAllText($manifestPath, ($marker | ConvertTo-Json -Depth 6), $utf8)

if (-not $DryRun) {
  if (-not (Test-Path -LiteralPath $policyRoot)) { New-Item -Path $policyRoot -Force | Out-Null }
  if (-not (Test-Path -LiteralPath $settingsKey)) { New-Item -Path $settingsKey -Force | Out-Null }
  $entry = [ordered]@{ installation_mode = $Mode; update_url = $updateUrl } | ConvertTo-Json -Compress
  Set-ItemProperty -Path $settingsKey -Name $id -Value $entry -Type String
}

if (-not $DryRun) {
  foreach ($item in $planned) {
    [System.IO.File]::WriteAllText($item.file, $item.rewritten, $utf8)
  }
}

$marker.completed = $true
$marker.finishedAt = (Get-Date).ToUniversalTime().ToString("o")
[System.IO.File]::WriteAllText($manifestPath, ($marker | ConvertTo-Json -Depth 6), $utf8)
Write-Output ("automation-policy-install: extension {0} installed as {1}; backup {2}{3}" -f $id, $Mode, $backup, $(if ($DryRun) { " (dry run)" } else { "" }))
