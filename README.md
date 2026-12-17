# ScrcpyStudio

A Windows desktop interface for discovering Android devices and mirroring them with [scrcpy](https://github.com/Genymobile/scrcpy).

## Requirements

- Windows 10/11, 64-bit
- .NET 8 SDK to build locally (the published app is self-contained)
- Android USB debugging or Wireless debugging enabled on the device

## Build locally

1. Run PowerShell from the repository folder:
   ```powershell
   .\setup_tools.ps1
   ```
   This downloads the official scrcpy 5.1 Windows x64 archive, verifies its SHA-256, and installs its files into `tools\`.
2. Build and publish:
   ```powershell
   dotnet publish .\ScrcpyStudio.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -o .\publish
   Copy-Item .\tools\* .\publish\ -Force
   ```
3. Run `publish\ScrcpyStudio.exe`.

Keep the scrcpy runtime files (including `adb.exe`, `scrcpy.exe`, `scrcpy-server`, and accompanying DLLs) beside `ScrcpyStudio.exe`.

## Automated Windows build

Every push to `main` and every manual workflow dispatch runs the Windows build. The workflow downloads and verifies scrcpy, publishes the self-contained app, and uploads a `ScrcpyStudio-win-x64` artifact.

To attach the ZIP to a GitHub Release, create and push a version tag such as `v1.0.0`.

## Device setup

- USB: enable Developer options and USB debugging, connect the phone, and accept its debugging authorization prompt.
- Wireless: enable Wireless debugging and pair/connect using Android's supported pairing flow. The app lists discoverable ADB services.

## Third-party component

Scrcpy and Android Debug Bridge (ADB) are distributed by their respective upstream projects. Review the [scrcpy license](https://github.com/Genymobile/scrcpy/blob/master/LICENSE) and upstream notices before redistributing builds.

<!-- Release workflow: pushes to main build and publish v1.0.0 -->
