# Builds larp-settings.addon64, the ReShade add-on, with the newest Visual Studio (or its Build Tools) found.
param([string]$Out = "$PSScriptRoot\build")
$ErrorActionPreference = 'Stop'
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'No Visual C++ tools found.' }
New-Item -ItemType Directory -Force $Out | Out-Null
$cl = "cl /nologo /std:c++17 /O2 /MT /W4 /WX /wd4100 /EHsc /utf-8 /LD /DUNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /I`"$PSScriptRoot\include`" `"$PSScriptRoot\src\main.cpp`" /Fo`"$Out\\`" /Fe`"$Out\larp-settings.addon64`" /link /NOIMPLIB /NOEXP"
cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul && $cl"
if ($LASTEXITCODE) { throw "cl failed: $LASTEXITCODE" }
Get-Item "$Out\larp-settings.addon64"
