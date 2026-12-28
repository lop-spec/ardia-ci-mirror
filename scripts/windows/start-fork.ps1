param(
  [Parameter(Mandatory = $true)][string]$App,
  [Parameter(Mandatory = $true)][string]$DataDir,
  [switch]$WaitReady,
  [int]$TimeoutSeconds = 120,
  [string]$Out = "",
  [string]$ApprovedHashes = "",
  [string]$ExtraArgs = ""
)

$ErrorActionPreference = "Stop"
$repository = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)

function Fail([string]$message) {
  throw "start-fork: $message"
}

$nativeLoaded = $false
try {
  Add-Type -Namespace ForkSession -Name Native -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId();
'@
  $nativeLoaded = $true
} catch {
  if ($env:FORK_NATIVE_DLL -and (Test-Path -LiteralPath $env:FORK_NATIVE_DLL -PathType Leaf)) {
    [void][System.Reflection.Assembly]::LoadFrom($env:FORK_NATIVE_DLL)
    $nativeLoaded = $null -ne [ForkSession.Native]
  }
  if (-not $nativeLoaded) { Fail "could not load the session helpers ($($_.Exception.Message))" }
}

function Test-AnodeSeat([int]$session) {
  try {
    $text = $null
    if ($env:FORK_ANODE_STATUS_FILE -and (Test-Path -LiteralPath $env:FORK_ANODE_STATUS_FILE -PathType Leaf)) {
      $text = [System.IO.File]::ReadAllText($env:FORK_ANODE_STATUS_FILE)
    }
    if (-not $text) {
      $anode = Join-Path $env:LOCALAPPDATA "Programs\Anode\anode.exe"
      if (Test-Path -LiteralPath $anode -PathType Leaf) {
        $raw = & $anode status --json 2>$null
        if ($LASTEXITCODE -eq 0 -and $raw) { $text = ($raw -join "`n") }
      }
    }
    if (-not $text) { return $false }
    $state = $text | ConvertFrom-Json
    return ($state.state -eq "ready" -and $state.viewerVisible -eq $false -and $state.viewOnly -eq $true -and
      $null -ne $state.seat -and [int]$state.seat.session -eq $session -and
      $null -ne $state.pointerGuard -and $state.pointerGuard.installed -eq $true)
  } catch {
    return $false
  }
}

function Get-SessionFacts {
  $mine = [System.Diagnostics.Process]::GetCurrentProcess().SessionId
  $console = [int][ForkSession.Native]::WTSGetActiveConsoleSessionId()
  $explorers = @(Get-Process -Name explorer -ErrorAction SilentlyContinue | ForEach-Object { $_.SessionId })
  $isolated = ($mine -ne $console) -and ($explorers -notcontains $mine)
  $isolatedBy = if ($isolated) { "session" } else { $null }
  if (-not $isolated -and $mine -ne $console -and (Test-AnodeSeat $mine)) {
    $isolated = $true
    $isolatedBy = "anode-seat"
  }
  [ordered]@{
    session = $mine
    consoleSession = $console
    explorerSessions = $explorers
    isolated = $isolated
    isolatedBy = $isolatedBy
  }
}

if (-not [System.IO.Path]::IsPathRooted($App)) { Fail "-App must be an absolute path" }
if (-not (Test-Path -LiteralPath $App -PathType Container)) { Fail "-App '$App' is not a folder" }
$appRoot = (Resolve-Path -LiteralPath $App).Path.TrimEnd('\')
foreach ($name in @("Ardia.exe", "ArdiaApp.dll", "chrome.dll")) {
  if (-not (Test-Path -LiteralPath (Join-Path $appRoot $name) -PathType Leaf)) {
    Fail "'$appRoot' has no $name"
  }
}

function Get-CachedFileHash([string]$path) {
  $full = [System.IO.Path]::GetFullPath($path)
  if ($env:FORK_HASH_CACHE -and (Test-Path -LiteralPath $env:FORK_HASH_CACHE -PathType Leaf)) {
    try {
      $cache = Get-Content -LiteralPath $env:FORK_HASH_CACHE -Raw | ConvertFrom-Json
      $known = $cache.PSObject.Properties[$full]
      if ($known -and $known.Value) { return ([string]$known.Value).ToLowerInvariant() }
    } catch { }
  }
  return (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
}
$hashes = [ordered]@{}
foreach ($name in @("Ardia.exe", "ArdiaApp.dll", "chrome.dll")) {
  $hashes[$name] = Get-CachedFileHash (Join-Path $appRoot $name)
}
if ($ApprovedHashes) {
  if (-not (Test-Path -LiteralPath $ApprovedHashes -PathType Leaf)) { Fail "approved hashes file '$ApprovedHashes' does not exist" }
  try {
    $approved = Get-Content -LiteralPath $ApprovedHashes -Raw | ConvertFrom-Json
  } catch {
    Fail "approved hashes file '$ApprovedHashes' is not valid JSON"
  }
  $expected = $approved.hashes
  if (-not $expected -and $approved.candidate -and $approved.candidate.hashes) { $expected = $approved.candidate.hashes }
  if (-not $expected) { $expected = $approved }
  foreach ($name in @("Ardia.exe", "ArdiaApp.dll", "chrome.dll")) {
    $want = $null
    if ($expected -is [System.Management.Automation.PSCustomObject]) {
      $entry = $expected.PSObject.Properties[$name]
      if ($entry) { $want = $entry.Value }
    } else {
      $want = $expected[$name]
    }
    if (-not $want) { Fail "approved hashes file has no entry for $name" }
    $want = ([string]$want).Trim().ToLowerInvariant() -replace "^sha256:", ""
    if ($hashes[$name] -ne $want) { Fail ("hash mismatch for {0}: {1} is not the approved {2}" -f $name, $hashes[$name], $want) }
  }
}

if (-not [System.IO.Path]::IsPathRooted($DataDir)) { Fail "-DataDir must be an absolute path" }
$dataRoot = [System.IO.Path]::GetFullPath($DataDir).TrimEnd('\')
if ($dataRoot.Length -lt 4) { Fail "-DataDir '$DataDir' is too short" }
$repoPrefix = [System.IO.Path]::GetFullPath($repository).TrimEnd('\') + '\'
if ($dataRoot.StartsWith($repoPrefix, [StringComparison]::OrdinalIgnoreCase)) {
  Fail "-DataDir must stay outside the repository"
}
$realData = [System.IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA "Ardia")).TrimEnd('\')
if ($dataRoot.Equals($realData, [StringComparison]::OrdinalIgnoreCase) -or $dataRoot.StartsWith($realData + '\', [StringComparison]::OrdinalIgnoreCase)) {
  Fail "-DataDir must not be the user's Ardia data folder"
}
$programs = [System.IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA "Programs\Ardia")).TrimEnd('\')
if ($dataRoot.StartsWith($programs + '\', [StringComparison]::OrdinalIgnoreCase) -or $dataRoot.Equals($programs, [StringComparison]::OrdinalIgnoreCase)) {
  Fail "-DataDir must not live inside the installed program folder"
}

$facts = Get-SessionFacts
if (-not $facts.isolated) {
  Fail ("refusing to launch in session {0}: it is the interactive desktop (console {1}, explorer in {2}); use an isolated hidden session" -f $facts.session, $facts.consoleSession, ($facts.explorerSessions -join ','))
}

if (Test-Path -LiteralPath $dataRoot) {
  $existing = @(Get-ChildItem -LiteralPath $dataRoot -Force)
  if ($existing.Count -gt 0) { Fail "-DataDir '$dataRoot' is not a fresh empty folder" }
} else {
  New-Item -ItemType Directory -Path $dataRoot -Force | Out-Null
}

$exe = Join-Path $appRoot "Ardia.exe"

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = $exe
$launchArgs = "--no-onboarding"
if ($ExtraArgs) { $launchArgs += " " + $ExtraArgs }
$psi.Arguments = $launchArgs
$psi.WorkingDirectory = $appRoot
$psi.UseShellExecute = $false
$psi.EnvironmentVariables["ARDIA_DATA_DIR"] = $dataRoot
$psi.EnvironmentVariables["ARDIA_BACKGROUND"] = "1"
$psi.EnvironmentVariables.Remove("ARDIA_REMOTE_DEBUGGING_PORT")

$proc = [System.Diagnostics.Process]::Start($psi)
if (-not $proc) { Fail "could not start $exe" }

$record = [ordered]@{
  app = $appRoot
  exe = $exe
  dataDir = $dataRoot
  pid = $proc.Id
  session = $facts.session
  consoleSession = $facts.consoleSession
  explorerSessions = $facts.explorerSessions
  isolatedBy = $facts.isolatedBy
  args = @($launchArgs)
  background = $true
  debugPort = $null
  startedAt = (Get-Date).ToUniversalTime().ToString("o")
  hashes = $hashes
  hashPinned = [bool]$ApprovedHashes
  approvedHashes = $(if ($ApprovedHashes) { [System.IO.Path]::GetFullPath($ApprovedHashes) } else { $null })
}

if ($WaitReady) {
  $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
  $pipes = Join-Path $dataRoot "ardia.pipes"
  while ((Get-Date) -lt $deadline) {
    if ($proc.HasExited) { Fail "Ardia.exe exited early with code $($proc.ExitCode)" }
    if (Test-Path -LiteralPath $pipes -PathType Leaf) { break }
    Start-Sleep -Milliseconds 200
  }
  if (-not (Test-Path -LiteralPath $pipes -PathType Leaf)) {
    Fail "Ardia.exe did not expose its control files within $TimeoutSeconds s"
  }
  $record["readyAt"] = (Get-Date).ToUniversalTime().ToString("o")
}

$json = $record | ConvertTo-Json -Depth 6
$utf8 = New-Object System.Text.UTF8Encoding $false
[System.IO.File]::WriteAllText((Join-Path $dataRoot "fork-start.json"), $json, $utf8)
if ($Out) {
  $outDir = Split-Path -Parent ([System.IO.Path]::GetFullPath($Out))
  if ($outDir -and -not (Test-Path -LiteralPath $outDir)) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }
  [System.IO.File]::WriteAllText($Out, $json, $utf8)
}
Write-Output $json
