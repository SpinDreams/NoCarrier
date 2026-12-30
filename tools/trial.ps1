# Tries the window in a Chrome with no screen, against the real core (core/examples/trial.rs), with made-up packets.
#
#   .\tools\trial.ps1 -Out FOLDER                      every script in tests\window, each with its picture
#   .\tools\trial.ps1 -Out FOLDER -Only reading,ansi   some of them
#   .\tools\trial.ps1 -Out FOLDER -From FOLDER -Port N  scripts kept somewhere else; another port, to run beside another trial
#
# A script's first line may say its window: // 1400x900, and one after it which packets it opens: // packets: A.QWK B.QWK. What it says with said() is printed; it ends with done().
param([Parameter(Mandatory)][string]$Out, [string[]]$Only, [string]$From, [int]$Port = 18100)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\nocarrier-build" }
$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path

cargo build -q --manifest-path "$root\Cargo.toml" --example trial
if ($LASTEXITCODE) { exit 1 }
python "$root\tools\demo-packets.py" "$Out\packets" | Out-Null

$steps = Get-Content "$root\tests\window\steps.js" -Raw -Encoding utf8
if (-not $From) { $From = "$root\tests\window" }
$scripts = Get-ChildItem "$From\*.js" -Exclude steps.js | Where-Object { -not $Only -or $Only -contains $_.BaseName }
$browsers = @()
$runs = foreach ($script in $scripts) {
    while (@($browsers | Where-Object { -not $_.HasExited }).Count -ge 5) { Start-Sleep -Milliseconds 100 }
    $Port++
    $name = $script.BaseName
    $text = Get-Content $script.FullName -Raw -Encoding utf8
    $size = if ($text -match '^// (\d+)x(\d+)') { "$($Matches[1]),$($Matches[2])" } else { '1400,900' }
    $dir = "$Out\work\$name"
    New-Item -ItemType Directory -Force "$dir\saved" | Out-Null
    [IO.File]::WriteAllText("$dir\script.js", $steps + "`n" + $text)
    if (Test-Path "$Out\$name.png") { Remove-Item "$Out\$name.png" }               # one from an earlier trial would look like this one's
    $names = if ($text -match '(?m)^// packets: (.+?)\r?$') { $Matches[1] -split ' ' } else { 'OLDMILL.QWK', 'HARBOUR.QWK', 'OLDMILL.QW1', 'SPITE.QWK' }
    $packets = $names | ForEach-Object { '--open'; "`"$Out\packets\$_`"" }
    $server = Start-Process "$env:CARGO_TARGET_DIR\debug\examples\trial.exe" -PassThru -WindowStyle Hidden -RedirectStandardOutput "$dir\said.txt" -RedirectStandardError "$dir\wrong.txt" `
        -ArgumentList (@($Port, "`"$dir\saved`"") + $packets + @('--script', "`"$dir\script.js`""))
    $browser = Start-Process $chrome -PassThru -WindowStyle Hidden -ArgumentList '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', "--user-data-dir=`"$dir\chrome`"", "--window-size=$size",
        '--virtual-time-budget=9000', "--screenshot=`"$Out\$name.png`"", "http://127.0.0.1:$Port/"
    $browsers += $browser
    [pscustomobject]@{ Name = $name; Dir = $dir; Server = $server; Browser = $browser }
}
$failed = 0
function Stop-Run($process) { try { $process.Kill() } catch { if (-not $process.HasExited) { throw } }; $process.WaitForExit() }        # it may end by itself just then
$left = [Diagnostics.Stopwatch]::StartNew()
foreach ($run in $runs) {
    if (-not $run.Browser.WaitForExit([Math]::Max(1, 25000 - $left.ElapsedMilliseconds))) { Stop-Run $run.Browser }
    Stop-Run $run.Server
    $said = @(Get-Content "$($run.Dir)\said.txt" -Encoding utf8) + @(Get-Content "$($run.Dir)\wrong.txt" -Encoding utf8 | Where-Object { $_ })
    $good = $said -contains 'done' -and -not ($said -match '^(WRONG|thread )')
    if (-not $good) { $failed++ }
    "$(if ($good) { 'ok   ' } else { 'WRONG' }) $($run.Name)"
    $said | Where-Object { $_ -ne 'done' } | ForEach-Object { "        $_" }
    if (-not $said -and -not (Test-Path "$Out\$($run.Name).png")) { '        Chrome hung and never ran it: run this one again' }
}
Remove-Item "$Out\work\*\chrome" -Recurse -Force -ErrorAction SilentlyContinue
exit $failed
