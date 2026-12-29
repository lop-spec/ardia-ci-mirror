param(
  [string]$Base = "",
  [string]$Candidate = "",
  [Parameter(Mandatory = $true)][string[]]$Case,
  [string]$Out = "",
  [int]$Repeat = 1,
  [int]$Pairs = 0,
  [int]$Frames = 0,
  [double]$Hours = 0,
  [string]$Adapter = "",
  [string[]]$Modes = @(),
  [string]$FixtureRoot = ""
)

$ErrorActionPreference = "Stop"
$utf8 = New-Object System.Text.UTF8Encoding $false
$scriptDir = $PSScriptRoot
$Case = @($Case | ForEach-Object { $_ -split ',' } | Where-Object { $_.Trim().Length -gt 0 })
$Modes = @($Modes | ForEach-Object { $_ -split ',' } | Where-Object { $_.Length -gt 0 })
if ($Case.Count -eq 0) { throw "fork-check: -Case needs at least one case name" }

function Fail([string]$message) {
  throw "fork-check: $message"
}

$nativeLoaded = $false
try {
  Add-Type -Namespace ForkSession -Name Native -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern uint WTSGetActiveConsoleSessionId();
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
[DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT rect);
[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT point);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
'@
  $nativeLoaded = $true
} catch {
  if ($env:FORK_NATIVE_DLL -and (Test-Path -LiteralPath $env:FORK_NATIVE_DLL -PathType Leaf)) {
    [void][System.Reflection.Assembly]::LoadFrom($env:FORK_NATIVE_DLL)
    $nativeLoaded = $null -ne [ForkSession.Native]
  }
  if (-not $nativeLoaded) { Fail "could not load the native helpers ($($_.Exception.Message))" }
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

function Write-JsonFile([string]$path, $value) {
  $dir = Split-Path -Parent $path
  if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
  [System.IO.File]::WriteAllText($path, ($value | ConvertTo-Json -Depth 10) + "`n", $utf8)
}

function Add-Sample([string]$caseDir, $sample) {
  $line = ($sample | ConvertTo-Json -Depth 8 -Compress) + "`n"
  [System.IO.File]::AppendAllText((Join-Path $caseDir "samples.jsonl"), $line, $utf8)
}

function New-CaseDir([string]$outRoot, [string]$name) {
  $dir = Join-Path $outRoot $name
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  $samples = Join-Path $dir "samples.jsonl"
  if (-not (Test-Path -LiteralPath $samples)) { [System.IO.File]::WriteAllText($samples, "", $utf8) }
  return $dir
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

function Get-AppHashes([string]$app) {
  if (-not $app) { return $null }
  if (-not (Test-Path -LiteralPath $app -PathType Container)) { Fail "-App '$app' is not a folder" }
  $root = (Resolve-Path -LiteralPath $app).Path
  $hashes = [ordered]@{ root = $root }
  foreach ($name in @("Ardia.exe", "ArdiaApp.dll", "chrome.dll")) {
    $path = Join-Path $root $name
    if (Test-Path -LiteralPath $path -PathType Leaf) {
      $hashes[$name] = Get-CachedFileHash $path
    } else {
      $hashes[$name] = $null
    }
  }
  return $hashes
}

function Write-CaseVerdict([string]$caseDir, [string]$name, [string]$status, [string]$reason, $checks) {
  $verdict = [ordered]@{
    case = $name
    status = $status
    reason = $reason
    checks = @($checks)
    finishedAt = (Get-Date).ToUniversalTime().ToString("o")
  }
  Write-JsonFile (Join-Path $caseDir "verdict.json") $verdict
  return $verdict
}

function Stop-ProcessTree([int]$rootPid) {
  $taskkill = Join-Path $env:SystemRoot "System32\taskkill.exe"
  $previous = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  & $taskkill /PID $rootPid /T /F *> $null
  $ErrorActionPreference = $previous
}

function Start-ForkApp([string]$app, [string]$dataDir, [string]$caseDir, [string]$label) {
  $startScript = Join-Path $scriptDir "start-fork.ps1"
  $recordPath = Join-Path $caseDir ("start-" + $label + ".json")
  try {
    $output = & $startScript -App $app -DataDir $dataDir -WaitReady -TimeoutSeconds 90 -Out $recordPath 2>&1
  } catch {
    throw "start-fork failed for $label`: $($_.Exception.Message)"
  }
  return (Get-Content -LiteralPath $recordPath -Raw | ConvertFrom-Json)
}

function Get-ProcessTree([int]$rootPid) {
  $all = @(Get-CimInstance Win32_Process -ErrorAction Stop)
  $tree = New-Object System.Collections.Generic.List[int]
  $queue = New-Object System.Collections.Generic.Queue[int]
  $queue.Enqueue($rootPid)
  while ($queue.Count -gt 0) {
    $current = $queue.Dequeue()
    if ($tree -contains $current) { continue }
    $tree.Add($current)
    foreach ($proc in $all | Where-Object { [int]$_.ParentProcessId -eq $current }) {
      $queue.Enqueue([int]$proc.ProcessId)
    }
  }
  return $tree
}

function Measure-ProcessTree([int]$rootPid) {
  $pids = Get-ProcessTree $rootPid
  $sample = [ordered]@{
    pids = @($pids)
    processes = $pids.Count
    threads = 0
    handles = 0
    privateBytes = 0.0
    workingSetBytes = 0.0
  }
  foreach ($id in $pids) {
    $live = Get-Process -Id $id -ErrorAction SilentlyContinue
    if (-not $live) { continue }
    $sample.threads += $live.Threads.Count
    $sample.handles += $live.HandleCount
    $sample.privateBytes += [double]$live.PrivateMemorySize64
    $sample.workingSetBytes += [double]$live.WorkingSet64
  }
  return $sample
}

function Get-UiaCaptions([IntPtr]$hwnd) {
  Add-Type -AssemblyName UIAutomationClient
  Add-Type -AssemblyName UIAutomationTypes
  $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
  $buttons = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)))
  $aliases = @{
    "Menu" = @("Menu", ("$([char]0x83DC)$([char]0x5355)"))
    "Minimize" = @("Minimize", ("$([char]0x6700)$([char]0x5C0F)$([char]0x5316)"))
    "Maximize" = @("Maximize", ("$([char]0x6700)$([char]0x5927)$([char]0x5316)"))
    "Restore Down" = @("Restore Down", ("$([char]0x8FD8)$([char]0x539F)"))
    "Close" = @("Close", ("$([char]0x5173)$([char]0x95ED)"))
  }
  $found = [ordered]@{}
  foreach ($button in $buttons) {
    $name = $button.Current.Name
    $canonical = $null
    foreach ($key in $aliases.Keys) {
      if ($aliases[$key] -contains $name) { $canonical = $key; break }
    }
    if ($canonical -and -not $found.Contains($canonical)) {
      $rect = $button.Current.BoundingRectangle
      if (-not $rect.IsEmpty) {
        $found[$canonical] = @{
          left = [math]::Round($rect.Left, 2)
          top = [math]::Round($rect.Top, 2)
          right = [math]::Round($rect.Right, 2)
          bottom = [math]::Round($rect.Bottom, 2)
          width = [math]::Round($rect.Width, 2)
          height = [math]::Round($rect.Height, 2)
        }
      }
    }
  }
  return $found
}

function Get-ClientMetrics([IntPtr]$hwnd) {
  $window = New-Object ForkSession.Native+RECT
  $client = New-Object ForkSession.Native+RECT
  $origin = New-Object ForkSession.Native+POINT
  [ForkSession.Native]::GetWindowRect($hwnd, [ref]$window) | Out-Null
  [ForkSession.Native]::GetClientRect($hwnd, [ref]$client) | Out-Null
  [ForkSession.Native]::ClientToScreen($hwnd, [ref]$origin) | Out-Null
  return [ordered]@{
    window = @{ left = $window.Left; top = $window.Top; right = $window.Right; bottom = $window.Bottom }
    client = @{ left = $origin.X; top = $origin.Y; width = $client.Right - $client.Left; height = $client.Bottom - $client.Top; right = $origin.X + ($client.Right - $client.Left) }
  }
}

function Wait-MainWindow([int]$procId, [int]$timeoutSeconds) {
  $deadline = (Get-Date).AddSeconds($timeoutSeconds)
  while ((Get-Date) -lt $deadline) {
    $proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
    if (-not $proc) { return [IntPtr]::Zero }
    if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { return $proc.MainWindowHandle }
    Start-Sleep -Milliseconds 250
  }
  return [IntPtr]::Zero
}

function Run-CaptionsArm([string]$app, [string]$arm, [string]$caseDir, [int]$runs, $facts) {
  $appHashes = Get-AppHashes $app
  $allOk = $true
  for ($run = 1; $run -le $runs; $run++) {
    $dataDir = Join-Path $caseDir ("data-" + $arm + "-" + $run)
    if (Test-Path -LiteralPath $dataDir) { Remove-Item -LiteralPath $dataDir -Recurse -Force }
    $record = $null
    $hwnd = [IntPtr]::Zero
    $errorText = $null
    try {
      $record = Start-ForkApp $app $dataDir $caseDir ($arm + "-" + $run)
      $hwnd = Wait-MainWindow ([int]$record.pid) 60
      if ($hwnd -eq [IntPtr]::Zero) { throw "no main window appeared for $arm run $run" }
      Start-Sleep -Milliseconds 1500
      $metrics = Get-ClientMetrics $hwnd
      $captions = Get-UiaCaptions $hwnd
      $scale = 1.0
      $names = @("Minimize", "Maximize", "Restore Down", "Close")
      $ordered = @()
      foreach ($name in $names) { if ($captions.Contains($name)) { $ordered += [pscustomobject]@{ name = $name; rect = $captions[$name] } } }
      $min = $captions["Minimize"]
      $max = if ($captions.Contains("Maximize")) { $captions["Maximize"] } else { $captions["Restore Down"] }
      $close = $captions["Close"]
      $menu = $captions["Menu"]
      $checks = @()
      if ($min -and $max -and $close) {
        $checks += [ordered]@{ name = "order_min_max_close"; ok = ($min.left -lt $max.left -and $max.left -lt $close.left); detail = "$($min.left) < $($max.left) < $($close.left)?" }
        $closeRightExpect = $metrics.client.right - (9.0 * $scale) - (8.0 * $scale)
        $delta = [math]::Abs($close.right - $closeRightExpect)
        $checks += [ordered]@{ name = "close_right_edge_within_1px"; ok = ($delta -le 1.0); detail = "close.right=$($close.right) expected=$closeRightExpect delta=$delta" }
      } else {
        $checks += [ordered]@{ name = "captions_present"; ok = $false; detail = "Minimize/Maximize/Close not all found in UIA" }
      }
      if ($menu) {
        $checks += [ordered]@{ name = "menu_on_left"; ok = ($menu.left -lt (($metrics.client.left + $metrics.client.right) / 2.0)); detail = "menu.left=$($menu.left) client=$($metrics.client.left)..$($metrics.client.right)" }
      } else {
        $checks += [ordered]@{ name = "menu_present"; ok = $false; detail = "Menu button not found in UIA" }
      }
      $pass = @($checks | Where-Object { -not $_.ok }).Count -eq 0
      if (-not $pass) { $allOk = $false }
      Add-Sample $caseDir ([ordered]@{
        case = "captions"; metric = "run"; unit = "bool"; better = "higher"; pair = $run; arm = $arm; value = [int]$pass
        checks = $checks; captions = $captions; client = $metrics.client; window = $metrics.window; app = $appHashes; pid = $record.pid; session = $facts.session
      })
    } catch {
      $errorText = "$($_.Exception.Message)"
      $allOk = $false
      Add-Sample $caseDir ([ordered]@{ case = "captions"; metric = "run"; unit = "error"; better = "higher"; pair = $run; arm = $arm; value = 0; error = $errorText })
    } finally {
      if ($record) { Stop-ProcessTree ([int]$record.pid) }
      Start-Sleep -Milliseconds 400
      if (Test-Path -LiteralPath $dataDir) { Remove-Item -LiteralPath $dataDir -Recurse -Force -ErrorAction SilentlyContinue }
    }
  }
  return $allOk
}

$outRoot = if ($Out) { [System.IO.Path]::GetFullPath($Out) } else { Join-Path (Get-Location).Path ("fork-check-" + (Get-Date).ToString("yyyyMMdd-HHmmss")) }
New-Item -ItemType Directory -Path $outRoot -Force | Out-Null

$facts = Get-SessionFacts
$baseHashes = Get-AppHashes $Base
$candidateHashes = Get-AppHashes $Candidate
$manifest = [ordered]@{
  tool = "fork-check"
  startedAt = (Get-Date).ToUniversalTime().ToString("o")
  cases = @($Case)
  base = $Base
  candidate = $Candidate
  hashes = [ordered]@{ base = $baseHashes; candidate = $candidateHashes }
  session = $facts
  node = (& node --version)
  powershell = $PSVersionTable.PSVersion.ToString()
  repeat = $Repeat
  pairs = $Pairs
  frames = $Frames
  hours = $Hours
  adapter = $Adapter
  modes = @($Modes)
  fixtureRoot = $FixtureRoot
}
Write-JsonFile (Join-Path $outRoot "manifest.json") $manifest

$blockedReasons = @{
  popup = "needs the real identity extension profile and native-pixel capture on hardware GPU inside an isolated desktop; the M3 harness is not part of this pass"
  automation = "needs a paired Pi background worker task plus the debugger extension inside an isolated profile; worker credentials are never copied into test data"
  gpu = "needs probe-instrumented GPU/WARP builds with frame capture; probe builds are not produced in this pass"
  "first-frame" = "needs probe-instrumented A1/B builds counting observer entries; probe builds are not produced in this pass"
  ipc = "case handler not implemented in this pass; the ipc_pipe/program_control/control_protocol cargo gate covers it"
  trim = "case handler not implemented in this pass; per-R cargo gates and parity-check cover it"
  upgrade = "case handler not implemented in this pass"
  rollback = "case handler not implemented in this pass"
  offline = "case handler not implemented in this pass"
  "little-ardia" = "case handler not implemented in this pass"
  peek = "case handler not implemented in this pass"
  launch = "screen-present timing needs a real display link probe; not measured in this pass"
  switch = "screen-present timing needs a real display link probe; not measured in this pass"
  newtab = "screen-present timing needs a real display link probe; not measured in this pass"
  frames = "frame-drop accounting needs a real display link probe; not measured in this pass"
  idle = "wakeup accounting needs Windows event tracing; not measured in this pass"
}

$overall = [ordered]@{ tool = "fork-check"; base = $Base; candidate = $Candidate; results = @(); ok = $true; blocked = @() }

foreach ($name in $Case) {
  $caseDir = New-CaseDir $outRoot $name
  $checks = @()
  Write-JsonFile (Join-Path $caseDir "manifest.json") ([ordered]@{
    case = $name
    startedAt = (Get-Date).ToUniversalTime().ToString("o")
    base = $Base
    candidate = $Candidate
    hashes = [ordered]@{ base = $baseHashes; candidate = $candidateHashes }
    session = $facts
    repeat = $Repeat
    pairs = $Pairs
    frames = $Frames
    hours = $Hours
    adapter = $Adapter
    modes = @($Modes)
  })
  if ($name -eq "captions") {
    if (-not $Candidate) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" "captions needs -Candidate (and optionally -Base)" $checks
    } elseif (-not $facts.isolated) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" ("captions needs an isolated hidden desktop; current session {0} is the interactive desktop (console {1})" -f $facts.session, $facts.consoleSession) $checks
    } else {
      $candidateOk = Run-CaptionsArm $Candidate "candidate" $caseDir $Repeat $facts
      $baseOk = $null
      if ($Base) { $baseOk = Run-CaptionsArm $Base "control" $caseDir $Repeat $facts }
      $status = if ($candidateOk) { "PASS" } else { "FAIL" }
      $checks += [ordered]@{ name = "candidate_captions_right"; ok = $candidateOk; detail = "candidate $Candidate" }
      if ($Base) { $checks += [ordered]@{ name = "base_reproduces_left"; ok = (-not $baseOk); detail = "base $Base" } }
      $verdict = Write-CaseVerdict $caseDir $name $status "" $checks
    }
  } elseif ($name -eq "smoke") {
    if (-not $Candidate) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" "smoke needs -Candidate" $checks
    } elseif (-not (Test-Path -LiteralPath (Join-Path $Candidate "Ardia.exe") -PathType Leaf)) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" "smoke needs -Candidate with Ardia.exe, ArdiaApp.dll and chrome.dll" $checks
    } elseif (-not $facts.isolated) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" ("smoke launches a window; current session {0} is not isolated" -f $facts.session) $checks
    } else {
      $dataDir = Join-Path $caseDir "data"
      if (Test-Path -LiteralPath $dataDir) { Remove-Item -LiteralPath $dataDir -Recurse -Force }
      $ok = $false
      $detail = ""
      try {
        $record = Start-ForkApp $Candidate $dataDir $caseDir "smoke"
        $hwnd = Wait-MainWindow ([int]$record.pid) 60
        $alive = $null -ne (Get-Process -Id ([int]$record.pid) -ErrorAction SilentlyContinue)
        $ok = ($hwnd -ne [IntPtr]::Zero) -and $alive
        $detail = "pid=$($record.pid) window=$($hwnd -ne [IntPtr]::Zero) alive=$alive"
        Add-Sample $caseDir ([ordered]@{ case = "smoke"; metric = "window"; unit = "bool"; better = "higher"; pair = 1; arm = "candidate"; value = [int]$ok; detail = $detail })
      } catch {
        $detail = "$($_.Exception.Message)"
        Add-Sample $caseDir ([ordered]@{ case = "smoke"; metric = "window"; unit = "error"; better = "higher"; pair = 1; arm = "candidate"; value = 0; error = $detail })
      } finally {
        if ($record) { Stop-ProcessTree ([int]$record.pid) }
        if (Test-Path -LiteralPath $dataDir) { Remove-Item -LiteralPath $dataDir -Recurse -Force -ErrorAction SilentlyContinue }
      }
      $checks += [ordered]@{ name = "window_opens_and_process_lives"; ok = $ok; detail = $detail }
      $verdict = Write-CaseVerdict $caseDir $name $(if ($ok) { "PASS" } else { "FAIL" }) "" $checks
    }
  } elseif ($name -eq "soak") {
    if (-not $Candidate -and -not $Base) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" "soak needs -Candidate (and optionally -Base for the baseline arm)" $checks
    } elseif (-not $facts.isolated) {
      $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" ("soak runs a GUI app; current session {0} is not isolated" -f $facts.session) $checks
    } else {
      $totalHours = if ($Hours -gt 0) { $Hours } else { 2.0 }
      $intervalSeconds = if ($totalHours -le 0.02) { 5 } else { 60 }
      $samplesTarget = if ($totalHours -le 0.02) { 6 } else { [int][math]::Max(2, [math]::Floor($totalHours * 3600 / $intervalSeconds)) }
      $apps = @()
      if ($Base) { $apps += @{ arm = "control"; app = $Base } }
      if ($Candidate) { $apps += @{ arm = "candidate"; app = $Candidate } }
      $launched = @()
      try {
        foreach ($entry in $apps) {
          $dataDir = Join-Path $caseDir ("data-" + $entry.arm)
          if (Test-Path -LiteralPath $dataDir) { Remove-Item -LiteralPath $dataDir -Recurse -Force }
          $record = Start-ForkApp $entry.app $dataDir $caseDir ("soak-" + $entry.arm)
          $launched += @{ arm = $entry.arm; record = $record; dataDir = $dataDir }
        }
        Start-Sleep -Seconds 2
        for ($sample = 1; $sample -le $samplesTarget; $sample++) {
          foreach ($running in $launched) {
            $alive = $null -ne (Get-Process -Id ([int]$running.record.pid) -ErrorAction SilentlyContinue)
            $measured = if ($alive) { Measure-ProcessTree ([int]$running.record.pid) } else { $null }
            $row = [ordered]@{
              case = "soak"; pair = $sample; arm = $running.arm; elapsedSeconds = $sample * $intervalSeconds
              alive = $alive; processes = if ($measured) { $measured.processes } else { 0 }
            }
            if ($measured) {
              $row.threads = $measured.threads
              $row.handles = $measured.handles
              $row.privateBytes = $measured.privateBytes
              $row.workingSetBytes = $measured.workingSetBytes
            }
            Add-Sample $caseDir $row
          }
          if ($sample -lt $samplesTarget) { Start-Sleep -Seconds $intervalSeconds }
        }
        $ok = $true
        foreach ($running in $launched) {
          $alive = $null -ne (Get-Process -Id ([int]$running.record.pid) -ErrorAction SilentlyContinue)
          if (-not $alive) { $ok = $false }
          $checks += [ordered]@{ name = ("alive_" + $running.arm); ok = $alive; detail = "pid=$($running.record.pid)" }
        }
        $verdict = Write-CaseVerdict $caseDir $name $(if ($ok) { "PASS" } else { "FAIL" }) ("sampled " + $samplesTarget + " times at " + $intervalSeconds + "s; hours requested " + $totalHours) $checks
      } catch {
        $checks += [ordered]@{ name = "soak_run"; ok = $false; detail = "$($_.Exception.Message)" }
        $verdict = Write-CaseVerdict $caseDir $name "FAIL" "$($_.Exception.Message)" $checks
      } finally {
        foreach ($running in $launched) {
          Stop-ProcessTree ([int]$running.record.pid)
          if (Test-Path -LiteralPath $running.dataDir) { Remove-Item -LiteralPath $running.dataDir -Recurse -Force -ErrorAction SilentlyContinue }
        }
      }
    }
  } elseif ($blockedReasons.ContainsKey($name)) {
    $verdict = Write-CaseVerdict $caseDir $name "BLOCKED" $blockedReasons[$name] $checks
  } else {
    $verdict = Write-CaseVerdict $caseDir $name "FAIL" ("unknown case '" + $name + "'") $checks
  }
  $overall.results += [ordered]@{ case = $name; status = $verdict.status; reason = $verdict.reason }
  if ($verdict.status -eq "BLOCKED") { $overall.blocked += $name }
  if ($verdict.status -ne "PASS") { $overall.ok = $false }
}

$overall.finishedAt = (Get-Date).ToUniversalTime().ToString("o")
Write-JsonFile (Join-Path $outRoot "verdict.json") $overall
Write-Output ($overall | ConvertTo-Json -Depth 8)
if (-not $overall.ok) { exit 1 }
