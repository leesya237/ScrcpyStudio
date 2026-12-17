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

## Testing with Sandboxie Plus

ScrcpyStudio is a normal, unelevated Windows desktop application and can be launched inside a Sandboxie Plus sandbox.

1. Build or download the Windows x64 release ZIP and extract it.
2. In Sandboxie Plus, choose **Run > Run Program**, select `ScrcpyStudio.exe`, and launch it in a disposable test sandbox.
3. On first launch, the app downloads the official scrcpy runtime into the sandboxed user's `%LOCALAPPDATA%\\ScrcpyStudio\\runtime` folder and verifies its SHA-256 before extracting it.
4. Check that the window opens, runtime setup completes, and the Devices page responds. Connect a test Android device only if USB or ADB access is enabled for that sandbox.
5. Close ScrcpyStudio, then close or delete the sandbox to discard its downloaded runtime and test data.

**Sandbox limitations:** Sandboxie may block network access, file writes, USB access, or child processes according to the sandbox's own rules. If runtime setup cannot download or extract files, review the sandbox's access restrictions and allow only the specific access needed for this test. Do not disable Sandboxie protections globally. Wireless ADB can also be blocked by the sandbox's network policy. The app does not require administrator rights for normal operation.
