param([ValidateSet('x64', 'arm64')][string]$Arch = 'x64')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$version = (Get-Content -Raw "$root\VERSION").Trim()
$target = if ($Arch -eq 'arm64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
$base = "CopyGlow-$version-windows-$Arch"
$out = "$root\artifacts"
$stage = "$PSScriptRoot\target\$target\stage"
$tools = [Environment]::GetFolderPath('ProgramFilesX86')
$nsis = "$tools\NSIS\makensis.exe"
$wix = "$tools\WiX Toolset v3.14\bin"
if (!(Test-Path $nsis) -or !(Test-Path "$wix\candle.exe")) { throw 'Install NSIS 3 and WiX 3.14 first.' }

function Invoke-BuildTool($tool, [string[]]$arguments) {
    & $tool @arguments
    if ($LASTEXITCODE -ne 0) { throw "$tool failed with $LASTEXITCODE" }
}

Push-Location $PSScriptRoot
try {
    Invoke-BuildTool cargo @('build','--release','--locked','--target',$target,'--target-dir','target')
    New-Item -Type Directory -Force "$stage\data", $out | Out-Null
    Copy-Item "target\$target\release\copyglow.exe" "$stage\CopyGlow.exe" -Force
    Copy-Item "$root\LICENSE" "$stage\LICENSE" -Force
    Copy-Item "$PSScriptRoot\CPUI-NOTICE.txt" "$stage\CPUI-NOTICE.txt" -Force
    $exe = [IO.File]::ReadAllBytes("$stage\CopyGlow.exe")
    $pe = [BitConverter]::ToInt32($exe, 60)
    $machine = [BitConverter]::ToUInt16($exe, $pe + 4)
    $expected = if ($Arch -eq 'arm64') { 0xaa64 } else { 0x8664 }
    if ($machine -ne $expected) { throw "Incorrect executable architecture for $Arch" }

    Invoke-BuildTool $nsis @('/V2',"/DVERSION=$version","/DARCH=$Arch","/DSOURCE=$stage","/DOUTPUT=$out\$base-setup.exe",'installer.nsi')
    Invoke-BuildTool "$wix\candle.exe" @('-nologo','-arch',$Arch,"-dVersion=$version","-dSource=$stage",'-out',"$stage\app.wixobj",'installer.wxs')
    Invoke-BuildTool "$wix\light.exe" @('-nologo','-out',"$stage\app.msi","$stage\app.wixobj")
    Copy-Item "$stage\app.msi" "$out\$base.msi" -Force
    'Keep this directory next to CopyGlow.exe for portable preferences.' | Set-Content "$stage\data\portable.txt"
    Compress-Archive -LiteralPath "$stage\CopyGlow.exe","$stage\LICENSE","$stage\CPUI-NOTICE.txt","$stage\data" -DestinationPath "$out\$base-portable.zip" -Force
    Get-ChildItem "$out\$base*" | Select-Object Name,Length
} finally {
    Pop-Location
}
