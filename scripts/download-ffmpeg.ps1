$ErrorActionPreference = 'Stop'
$version = '8.0.1'
$archive = Join-Path $env:TEMP 'easyft-ffmpeg.zip'
$extract = Join-Path $env:TEMP 'easyft-ffmpeg'
$destination = Join-Path $PSScriptRoot '..\src-tauri\resources\ffmpeg'
$url = "https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-$version-essentials_build.zip"
Invoke-WebRequest -Uri $url -OutFile $archive
if (Test-Path $extract) { Remove-Item $extract -Recurse -Force }
Expand-Archive -Path $archive -DestinationPath $extract -Force
$bin = Get-ChildItem -Path $extract -Directory | Select-Object -First 1
New-Item -ItemType Directory -Path $destination -Force | Out-Null
Copy-Item (Join-Path $bin.FullName 'bin\ffmpeg.exe') $destination -Force
Copy-Item (Join-Path $bin.FullName 'bin\ffprobe.exe') $destination -Force
Remove-Item $archive -Force
Remove-Item $extract -Recurse -Force
