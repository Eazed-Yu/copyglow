# Run on a clean Windows x64 CI worker with an interactive desktop.
$ErrorActionPreference = 'Stop'
$setup = (Resolve-Path "artifacts/$env:BASE-setup.exe").Path
$dir = Join-Path $env:RUNNER_TEMP 'CopyGlow upgrade test'
$app = Join-Path $dir 'CopyGlow.exe'

function Invoke-Setup {
    $process = Start-Process $setup -ArgumentList "/S /D=$dir" -PassThru -Wait
    if ($process.ExitCode -ne 0 -or !(Test-Path $app)) { throw 'Installation failed' }
}

function Start-CopyGlow {
    $process = Start-Process $app -ArgumentList '--background' -PassThru
    if (!$process.WaitForInputIdle(15000)) { throw 'CopyGlow did not become idle' }
    return $process
}

Invoke-Setup
$old = Start-CopyGlow
Invoke-Setup
if (!$old.WaitForExit(5000)) { throw 'Upgrade left the installed application running' }
$current = Start-CopyGlow
$uninstall = Start-Process "$dir\Uninstall.exe" -ArgumentList "/S _?=$dir" -Wait -PassThru
if ($uninstall.ExitCode -ne 0 -or !$current.WaitForExit(5000) -or (Test-Path $app)) {
    throw 'Uninstall failed with CopyGlow running'
}
