param(
    [string]$Destination = (Join-Path $PSScriptRoot 'tools')
)
$ErrorActionPreference = 'Stop'
$version = '5.1'
$url = "https://github.com/Genymobile/scrcpy/releases/download/v$version/scrcpy-win64-v$version.zip"
$expectedSha256 = 'c605b06a5875f54dcceecc499dcee0eca0e3102ecfacf738660c12dbcbdc78d4'
$temp = Join-Path $env:TEMP "scrcpy-win64-v$version.zip"
$extract = Join-Path $env:TEMP "scrcpy-win64-v$version-extract"

Write-Host "Downloading official scrcpy $version for Windows x64..."
Invoke-WebRequest -Uri $url -OutFile $temp
$actualSha256 = (Get-FileHash -Path $temp -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actualSha256 -ne $expectedSha256) {
    throw "SHA-256 verification failed. Expected $expectedSha256 but got $actualSha256. Nothing was installed."
}

if (Test-Path $extract) { Remove-Item $extract -Recurse -Force }
New-Item -ItemType Directory -Path $extract -Force | Out-Null
Expand-Archive -Path $temp -DestinationPath $extract -Force
$adb = Get-ChildItem -Path $extract -Filter 'adb.exe' -Recurse | Select-Object -First 1
if (-not $adb) { throw 'The verified archive did not contain adb.exe.' }
$sourceDir = $adb.Directory.FullName

foreach ($name in @('adb.exe', 'scrcpy.exe', 'scrcpy-server')) {
    if (-not (Test-Path (Join-Path $sourceDir $name))) {
        throw "Expected file missing from official release: $name"
    }
}

New-Item -ItemType Directory -Path $Destination -Force | Out-Null
Get-ChildItem -Path $sourceDir -File | Copy-Item -Destination $Destination -Force
Write-Host "Tools installed in: $Destination"
Get-ChildItem $Destination -File | ForEach-Object { Write-Host "  $($_.Name)" }
