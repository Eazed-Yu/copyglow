$ErrorActionPreference = 'Stop'
$project = Join-Path $PSScriptRoot 'CopyGlow.csproj'
$publish = Join-Path $PSScriptRoot 'bin\publish'
$artifacts = Join-Path (Split-Path $PSScriptRoot -Parent) 'artifacts'
$compiler = Get-Command ISCC.exe -ErrorAction SilentlyContinue
$iscc = if ($compiler) { $compiler.Source } else { "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path -LiteralPath $iscc)) { throw 'Inno Setup 6 (ISCC.exe) was not found.' }

if (Test-Path -LiteralPath $publish) { Remove-Item -LiteralPath $publish -Recurse -Force }
dotnet publish $project -c Release -r win-x64 --self-contained true -o $publish
if ($LASTEXITCODE -ne 0) { throw 'Publishing CopyGlow failed.' }

New-Item -ItemType Directory -Force -Path $artifacts | Out-Null
$version = ([xml](Get-Content -Raw -LiteralPath $project)).Project.PropertyGroup.Version
& $iscc "/DAppVersion=$version" "/O$artifacts" (Join-Path $PSScriptRoot 'installer.iss')
if ($LASTEXITCODE -ne 0 -or -not (Test-Path (Join-Path $artifacts 'CopyGlow-Setup.exe'))) {
  throw 'Packaging CopyGlow failed.'
}
