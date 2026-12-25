$ErrorActionPreference = "Stop"
$utf8 = New-Object System.Text.UTF8Encoding $false
function Pass([string]$name) { Write-Output ("case " + $name + ": PASS") }
$repository = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$root = Join-Path $env:TEMP ("ardia-automation-policy-test-" + [guid]::NewGuid().ToString("N"))
$ext = Join-Path $root "ext"
$vendor = Join-Path $root "vendor"
$backup = Join-Path $root "backup"
try {
  New-Item -ItemType Directory -Path $ext, $vendor -Force | Out-Null
  $original = "export const cfg = { extensionId: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa' }`n"
  [System.IO.File]::WriteAllText((Join-Path $ext "pi-background-config.mjs"), $original)
  [System.IO.File]::WriteAllText((Join-Path $vendor "pi-background-config.mjs"), $original)
  & (Join-Path $PSScriptRoot "automation-policy-install.ps1") -BackupDir $backup -PiExtensionDir $ext -PiVendorDir $vendor -DryRun | Out-Null
  $id = (Get-Content -Raw (Join-Path $repository "docs\automation-extension\id.txt")).Trim()
  $text = [System.IO.File]::ReadAllText((Join-Path $ext "pi-background-config.mjs"))
  if ($text -ne $original) { throw "dry run modified the extension config" }
  $manifest = Get-Content -Raw (Join-Path $backup "restore-manifest.json") | ConvertFrom-Json
  if (-not $manifest.dryRun -or -not $manifest.completed -or @($manifest.piBackups).Count -ne 2) { throw "manifest mismatch" }
  $refused = $false
  try {
    & (Join-Path $PSScriptRoot "automation-policy-install.ps1") -BackupDir $backup -PiExtensionDir $ext -PiVendorDir $vendor -DryRun 2>$null | Out-Null
  } catch {
    $refused = $true
  }
  if (-not $refused) { throw "reuse was not refused" }
  & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup -DryRun | Out-Null
  foreach ($file in @((Join-Path $ext "pi-background-config.mjs"), (Join-Path $vendor "pi-background-config.mjs"))) {
    $restored = [System.IO.File]::ReadAllText($file)
    if ($restored -notmatch "extensionId: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'") { throw "config was not restored: $file" }
  }
  $missing = $false
  try {
    & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir (Join-Path $root "nope") -DryRun 2>$null | Out-Null
  } catch {
    $missing = $true
  }
  if (-not $missing) { throw "missing manifest was not refused" }
  Pass "dry-run-manifest-and-restore"

  $policyTestRoot = "HKCU:\Software\ArdiaForkPolicyTest-" + [guid]::NewGuid().ToString("N")
  $policyTestSettings = Join-Path $policyTestRoot "ExtensionSettings"
  $backup2 = Join-Path $root "backup-roundtrip"
  $pairing = Join-Path $root "pi-background-pairing.json"
  try {
    New-Item -Path $policyTestSettings -Force | Out-Null
    $originalValue = '{"installation_mode":"blocked"}'
    Set-ItemProperty -Path $policyTestSettings -Name $id -Value $originalValue -Type String
    Set-ItemProperty -Path $policyTestSettings -Name "other" -Value "keep" -Type String
    [System.IO.File]::WriteAllText($pairing, '{"token":"synthetic-test-pairing"}' + "`n")
    $originalPairing = [System.IO.File]::ReadAllText($pairing)
    & (Join-Path $PSScriptRoot "automation-policy-install.ps1") -BackupDir $backup2 -PiExtensionDir $ext -PiVendorDir $vendor -PiPairingFile @($pairing) -PolicyRoot $policyTestRoot | Out-Null
    $manifest2 = Get-Content -Raw (Join-Path $backup2 "restore-manifest.json") | ConvertFrom-Json
    if ([string]$manifest2.previousValue -ne $originalValue) { throw "previous policy value was not captured" }
    if (@($manifest2.pairingBackups).Count -ne 1) { throw "pairing backup was not recorded" }
    $installed = (Get-ItemProperty -LiteralPath $policyTestSettings -Name $id).$id
    if ($installed -notmatch "normal_installed") { throw "policy value was not installed" }
    if ([System.IO.File]::ReadAllText($ext + "\pi-background-config.mjs") -notmatch $id) { throw "extension config was not rewritten in roundtrip" }
    [System.IO.File]::WriteAllText($pairing, '{"token":"tampered"}')
    $manifest2.completed = $false
    [System.IO.File]::WriteAllText((Join-Path $backup2 "restore-manifest.json"), ($manifest2 | ConvertTo-Json -Depth 8), $utf8)
    & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup2 -PolicyRoot $policyTestRoot | Out-Null
    $restoredValue = (Get-ItemProperty -LiteralPath $policyTestSettings -Name $id).$id
    if ([string]$restoredValue -ne $originalValue) { throw "previous policy value was not restored: $restoredValue" }
    if ((Get-ItemProperty -LiteralPath $policyTestSettings -Name "other")."other" -ne "keep") { throw "unrelated policy value changed" }
    if ([System.IO.File]::ReadAllText($pairing) -ne $originalPairing) { throw "pairing file was not restored" }
    if ([System.IO.File]::ReadAllText($ext + "\pi-background-config.mjs") -notmatch "extensionId: 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'") { throw "extension config was not restored after roundtrip" }
  } finally {
    if (Test-Path -LiteralPath $policyTestRoot) { Remove-Item -LiteralPath $policyTestRoot -Recurse -Force -ErrorAction SilentlyContinue }
  }

  $root2 = "HKCU:\Software\ArdiaForkPolicyTest-" + [guid]::NewGuid().ToString("N")
  $root3 = "HKCU:\Software\ArdiaForkPolicyTest-" + [guid]::NewGuid().ToString("N")
  $root4 = "HKCU:\Software\ArdiaForkPolicyTest-" + [guid]::NewGuid().ToString("N")
  try {
    New-Item -Path $root2 -Force | Out-Null
    $backup3 = Join-Path $root "backup-parent-only"
    & (Join-Path $PSScriptRoot "automation-policy-install.ps1") -BackupDir $backup3 -PolicyRoot $root2 | Out-Null
    if (-not (Test-Path -LiteralPath (Join-Path $root2 "ExtensionSettings"))) { throw "install did not create ExtensionSettings under existing parent" }
    & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup3 -PolicyRoot $root2 | Out-Null
    if (-not (Test-Path -LiteralPath $root2)) { throw "uninstall removed a parent policy key that existed before" }
    if (Test-Path -LiteralPath (Join-Path $root2 "ExtensionSettings")) { throw "uninstall left a logically created ExtensionSettings subkey" }

    $mismatch = $false
    try { & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup2 -PolicyRoot "HKCU:\Software\ArdiaForkPolicyOther" 2>$null | Out-Null } catch { $mismatch = $true }
    if (-not $mismatch) { throw "uninstall accepted a mismatched policy root" }
    $modeMismatch = $false
    try { & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup2 -PolicyRoot $policyTestRoot -DryRun 2>$null | Out-Null } catch { $modeMismatch = $true }
    if (-not $modeMismatch) { throw "uninstall accepted a dry-run/real mode mismatch" }

    New-Item -Path (Join-Path $root3 "ExtensionSettings") -Force | Out-Null
    Set-ItemProperty -Path (Join-Path $root3 "ExtensionSettings") -Name $id -Value $originalValue -Type String
    Set-ItemProperty -Path (Join-Path $root3 "ExtensionSettings") -Name "other" -Value "keep" -Type String
    [System.IO.File]::WriteAllText((Join-Path $ext "pi-background-config.mjs"), $original)
    [System.IO.File]::WriteAllText((Join-Path $vendor "pi-background-config.mjs"), $original)
    $pairingDry = Join-Path $root "pairing-dry.json"
    [System.IO.File]::WriteAllText($pairingDry, "dry-pairing`n")
    $backupDry = Join-Path $root "backup-dry-check"
    & (Join-Path $PSScriptRoot "automation-policy-install.ps1") -BackupDir $backupDry -PiExtensionDir $ext -PiVendorDir $vendor -PiPairingFile @($pairingDry) -PolicyRoot $root3 -DryRun | Out-Null
    if ((Get-ItemProperty -LiteralPath (Join-Path $root3 "ExtensionSettings") -Name $id).$id -ne $originalValue) { throw "dry run changed the registry" }
    if ((Get-ItemProperty -LiteralPath (Join-Path $root3 "ExtensionSettings") -Name "other")."other" -ne "keep") { throw "dry run changed an unrelated policy value" }
    if ([System.IO.File]::ReadAllText((Join-Path $ext "pi-background-config.mjs")) -ne $original) { throw "dry run changed the first Pi config" }
    if ([System.IO.File]::ReadAllText((Join-Path $vendor "pi-background-config.mjs")) -ne $original) { throw "dry run changed the second Pi config" }
    if ([System.IO.File]::ReadAllText($pairingDry) -ne "dry-pairing`n") { throw "dry run changed the pairing file" }
    Pass "dry-run-leaves-files-and-registry-unchanged"

    New-Item -Path (Join-Path $root4 "ExtensionSettings") -Force | Out-Null
    $backup4 = Join-Path $root "backup-corrupt"
    & (Join-Path $PSScriptRoot "automation-policy-install.ps1") -BackupDir $backup4 -PiExtensionDir $ext -PiVendorDir $vendor -PolicyRoot $root4 | Out-Null
    $m4 = Get-Content -Raw (Join-Path $backup4 "restore-manifest.json") | ConvertFrom-Json
    $piBackup = @($m4.piBackups)[0].backup
    [System.IO.File]::WriteAllText($piBackup, "corrupted")
    $corrupt = $false
    try { & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup4 -PolicyRoot $root4 2>$null | Out-Null } catch { $corrupt = $true }
    if (-not $corrupt) { throw "uninstall accepted a corrupted config backup" }
    Remove-Item -LiteralPath $piBackup -Force
    $missingBackup = $false
    try { & (Join-Path $PSScriptRoot "automation-policy-uninstall.ps1") -BackupDir $backup4 -PolicyRoot $root4 2>$null | Out-Null } catch { $missingBackup = $true }
    if (-not $missingBackup) { throw "uninstall accepted a missing config backup" }
  } finally {
    foreach ($r in @($root2, $root3, $root4)) { if (Test-Path -LiteralPath $r) { Remove-Item -LiteralPath $r -Recurse -Force -ErrorAction SilentlyContinue } }
  }
  Pass "parent-key-cleanup-root-mode-mismatch-and-backup-failures"

  Write-Output "automation-policy test: PASS"
} finally {
  if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
}
