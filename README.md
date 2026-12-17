# ScrcpyStudio

A lightweight Windows desktop GUI for the official [scrcpy](https://github.com/Genymobile/scrcpy) engine. ScrcpyStudio focuses on the interface; scrcpy and ADB handle Android connectivity, screen mirroring, audio, and device operations.

## Features

- Fluent-inspired Windows desktop interface with dark and light themes
- USB and wireless ADB device discovery
- Launch and stop official scrcpy mirroring sessions
- Mirroring controls for bitrate, FPS, resolution, codec, screen-off, stay-awake, and audio
- Hidden background process launch; no command prompt window
- Stops its active scrcpy session when the application closes

## Requirements

- Windows 10/11, 64-bit
- .NET 8 Desktop Runtime (x64)
- Android USB debugging or Wireless debugging enabled on the device

The release ZIP includes ScrcpyStudio and the verified official scrcpy Windows runtime (including ADB and scrcpy). The app is framework-dependent to keep its own footprint small; it does not bundle the .NET runtime.

## Build locally

1. Install the .NET 8 SDK.
2. Run PowerShell from the repository folder:
   ```powershell
   .\setup_tools.ps1
   dotnet publish .\ScrcpyStudio.csproj -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -o .\publish
   Copy-Item .\tools\* .\publish\ -Force
   ```
3. Run `publish\ScrcpyStudio.exe`.

Keep the official scrcpy runtime files beside `ScrcpyStudio.exe`, including `adb.exe`, `scrcpy.exe`, `scrcpy-server`, and the supporting DLLs.

## Automated Windows build

Pushes to `main` that change the C# app, project, runtime setup, or workflow trigger a Windows x64 build and GitHub Release. The workflow packages the app with the verified official scrcpy runtime.

The workflow keeps the newest **three** GitHub Releases and removes older releases and their version tags. Old Actions artifacts are also cleaned to avoid unnecessary storage use.

## Device setup

- **USB:** Enable Developer options and USB debugging, connect the phone, and accept its debugging authorization prompt.
- **Wireless:** Enable Wireless debugging. Pair the device using Android's pairing flow if needed, then connect using the IP address and port shown by Android.

## Third-party component

Scrcpy and Android Debug Bridge (ADB) are distributed by their respective upstream projects. Review the [scrcpy license](https://github.com/Genymobile/scrcpy/blob/master/LICENSE) and upstream notices before redistributing builds.

## Testing with Sandboxie Plus

1. Extract the Windows x64 release ZIP.
2. In Sandboxie Plus, choose **Run > Run Program**, select `ScrcpyStudio.exe`, and launch it in a test sandbox.
3. Confirm the app opens and the Devices page responds.
4. Connect a test Android device only if the sandbox permits the required USB or network access.
5. Close ScrcpyStudio and confirm its scrcpy window/process ends.

Sandboxie may restrict network access, file writes, USB access, or child processes. Review only the specific sandbox permissions needed for testing; do not disable Sandboxie protections globally. Wireless ADB may also be restricted by the sandbox's network policy.
