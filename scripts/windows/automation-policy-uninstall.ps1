param(
  [Parameter(Mandatory = $true)][string]$BackupDir,
  [string]$PolicyRoot = "HKCU:\Software\Policies\Helium",
  [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$utf8 = New-Object System.Text.UTF8Encoding $false
$backup = [System.IO.Path]::GetFullPath($BackupDir)
$manifestPath = Join-Path $backup "restore-manifest.json"
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) { throw "automation-policy-uninstall: '$manifestPath' is missing" }
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$id = [string]$manifest.extensionId
if ($id -notmatch '^[a-p]{32}$') { throw "automation-policy-uninstall: restore manifest has no extension id" }

$policyRoot = $PolicyRoot
$settingsKey = Join-Path $policyRoot "ExtensionSettings"
if ([string]$manifest.policyRoot -ne $policyRoot) { throw "automation-policy-uninstall: restore manifest policy root '$($manifest.policyRoot)' does not match '$policyRoot'" }
if ([bool]$manifest.dryRun -ne [bool]$DryRun) { throw "automation-policy-uninstall: restore manifest dryRun=$($manifest.dryRun) does not match -DryRun=$([bool]$DryRun)" }

foreach ($entry in @($manifest.piBackups)) {
  if (-not $entry) { continue }
  if (-not (Test-Path -LiteralPath $entry.backup -PathType Leaf)) { throw "automation-policy-uninstall: backup '$($entry.backup)' is missing" }
  if ([string]::IsNullOrEmpty([string]$entry.sha256)) { throw "automation-policy-uninstall: backup '$($entry.backup)' has no recorded hash" }
  $backupHash = (Get-FileHash -LiteralPath $entry.backup -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($backupHash -ne [string]$entry.sha256) { throw "automation-policy-uninstall: backup '$($entry.backup)' is corrupted" }
}
foreach ($entry in @($manifest.pairingBackups)) {
  if (-not $entry) { continue }
  if (-not (Test-Path -LiteralPath $entry.backup -PathType Leaf)) { throw "automation-policy-uninstall: pairing backup '$($entry.backup)' is missing" }
  if ([string]::IsNullOrEmpty([string]$entry.sha256)) { throw "automation-policy-uninstall: pairing backup '$($entry.backup)' has no recorded hash" }
  $backupHash = (Get-FileHash -LiteralPath $entry.backup -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($backupHash -ne [string]$entry.sha256) { throw "automation-policy-uninstall: pairing backup '$($entry.backup)' is corrupted" }
}

if (-not $DryRun) {
  if ($null -ne $manifest.previousValue) {
    if (-not (Test-Path -LiteralPath $policyRoot)) { New-Item -Path $policyRoot -Force | Out-Null }
    if (-not (Test-Path -LiteralPath $settingsKey)) { New-Item -Path $settingsKey -Force | Out-Null }
    Set-ItemProperty -Path $settingsKey -Name $id -Value ([string]$manifest.previousValue) -Type String
  } else {
    if (Test-Path -LiteralPath $settingsKey) {
      Remove-ItemProperty -LiteralPath $settingsKey -Name $id -ErrorAction SilentlyContinue
    }
    if (-not $manifest.settingsKeyExisted -and (Test-Path -LiteralPath $settingsKey)) {
      $remaining = @(Get-Item -LiteralPath $settingsKey | Select-Object -ExpandProperty Property)
      $children = @(Get-ChildItem -LiteralPath $settingsKey)
      if ($remaining.Count -eq 0 -and $children.Count -eq 0) { Remove-Item -LiteralPath $settingsKey -Force }
    }
    if (-not $manifest.policyKeyExisted -and (Test-Path -LiteralPath $policyRoot)) {
      $values = @(Get-Item -LiteralPath $policyRoot | Select-Object -ExpandProperty Property)
      $children = @(Get-ChildItem -LiteralPath $policyRoot)
      if ($values.Count -eq 0 -and $children.Count -eq 0) { Remove-Item -LiteralPath $policyRoot -Force }
    }
  }
}

foreach ($entry in @($manifest.piBackups)) {
  if (-not $entry) { continue }
  if (-not (Test-Path -LiteralPath $entry.backup -PathType Leaf)) { throw "automation-policy-uninstall: backup '$($entry.backup)' is missing" }
  if (-not $DryRun) {
    Copy-Item -LiteralPath $entry.backup -Destination $entry.file -Force
    $hash = (Get-FileHash -LiteralPath $entry.file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($hash -ne [string]$entry.sha256) { throw "automation-policy-uninstall: '$($entry.file)' differs from its backup after restore" }
    $text = [System.IO.File]::ReadAllText($entry.file)
    if ($text -notmatch ("extensionId:\s*'" + [regex]::Escape([string]$entry.previousId) + "'")) {
      throw "automation-policy-uninstall: '$($entry.file)' was not restored to its previous extension id"
    }
  }
}

foreach ($entry in @($manifest.pairingBackups)) {
  if (-not $entry) { continue }
  if (-not (Test-Path -LiteralPath $entry.backup -PathType Leaf)) { throw "automation-policy-uninstall: pairing backup '$($entry.backup)' is missing" }
  if (-not $DryRun) {
    Copy-Item -LiteralPath $entry.backup -Destination $entry.file -Force
    $hash = (Get-FileHash -LiteralPath $entry.file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($hash -ne [string]$entry.sha256) { throw "automation-policy-uninstall: pairing file '$($entry.file)' hash differs after restore" }
  }
}

if (-not $DryRun) {
  if ($null -ne $manifest.previousValue) {
    $value = Get-ItemProperty -LiteralPath $settingsKey -Name $id -ErrorAction SilentlyContinue
    if ($null -eq $value -or [string]$value.$id -ne [string]$manifest.previousValue) {
      throw "automation-policy-uninstall: the previous policy value was not restored"
    }
  } else {
    $stillThere = $false
    if (Test-Path -LiteralPath $settingsKey) {
      $value = Get-ItemProperty -LiteralPath $settingsKey -Name $id -ErrorAction SilentlyContinue
      $stillThere = $null -ne $value
    }
    if ($stillThere) { throw "automation-policy-uninstall: the policy value is still present" }
  }
}
Write-Output ("automation-policy-uninstall: restored {0} policy value and {1} Pi config file(s), {2} pairing file(s){3}" -f $(if ($null -ne $manifest.previousValue) { "previous" } else { "no" }), @($manifest.piBackups).Count, @($manifest.pairingBackups).Count, $(if ($DryRun) { " (dry run)" } else { "" }))
