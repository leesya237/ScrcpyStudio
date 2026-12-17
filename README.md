# ScrcpyStudio

A lightweight **native C++ Windows desktop interface** for the official [scrcpy](https://github.com/Genymobile/scrcpy) engine. ScrcpyStudio manages the desktop experience; scrcpy and ADB handle Android connectivity and mirroring.

## Features
- Native Windows x64 executable built with MSVC (no .NET, Java, Python, or Rust runtime)
- Fluent-inspired desktop layout with dark and light appearance
- USB and wireless ADB discovery, including mDNS-discovered endpoints
- Launch and stop official scrcpy mirroring sessions
- Bitrate, FPS, resolution, codec, screen-off, stay-awake, and audio controls
- Hidden ADB process launch and scrcpy cleanup when the GUI closes
- Release ZIP includes the app and verified official scrcpy runtime

## Requirements
- Windows 10/11, 64-bit
- Android USB debugging or Wireless debugging enabled

No language runtime or framework installation is required. Keep adb.exe, scrcpy.exe, scrcpy-server, and supporting runtime DLLs beside ScrcpyStudio.exe.

## Build locally
1. Install Visual Studio 2022 Build Tools with **Desktop development with C++**.
2. Open an x64 Native Tools Command Prompt in the repository folder.
3. Run:
   ```powershell
   .\setup_tools.ps1
   mkdir build
   cl /nologo /std:c++17 /EHsc /O2 /DUNICODE /D_UNICODE /DWIN32_LEAN_AND_MEAN /Fe:build\ScrcpyStudio.exe main.cpp /link /SUBSYSTEM:WINDOWS user32.lib gdi32.lib comctl32.lib uxtheme.lib
   Copy-Item .\tools\* .\build\ -Force
   ```
4. Run build\ScrcpyStudio.exe.

## Automated Windows build
Pushes to main that change the native C++ source, runtime setup, workflow, or README trigger an MSVC x64 build and GitHub Release. The workflow retains the newest **three** releases, removes older tags, and cleans Actions artifacts.

## Device setup
- **USB:** Enable Developer options and USB debugging, connect the phone, and accept its authorization prompt.
- **Wireless:** Enable Wireless debugging and pair through Android's pairing flow. mDNS-discovered connect endpoints are handled automatically.

## Third-party component
Scrcpy and ADB are distributed by their upstream projects. Review the [scrcpy license](https://github.com/Genymobile/scrcpy/blob/master/LICENSE) and upstream notices before redistribution.

## Sandboxie Plus testing
Extract the release ZIP and launch ScrcpyStudio.exe in a test sandbox. Verify the UI and device discovery. USB/network access and child processes may be restricted by the sandbox; adjust only specific permissions needed for testing.
