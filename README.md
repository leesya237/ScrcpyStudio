# ScrcpyStudio

A lightweight Windows desktop control center for Android screen mirroring. The interface is written in Rust with egui; device discovery, Android connectivity, video, and audio are handled by the official [scrcpy](https://github.com/Genymobile/scrcpy) and ADB tools.

## Features

- Fluent-inspired dark/light desktop interface
- USB device discovery and ADB wireless device discovery
- Wireless ADB connect and Android wireless pairing
- Configurable bitrate, frame rate, maximum resolution, and video codec
- Stay-awake, turn-screen-off, and audio forwarding options
- Automatic device refresh and live session status
- Stops the scrcpy process owned by the app when the session is stopped or the GUI exits

The scrcpy mirroring window remains a separate official scrcpy window. ScrcpyStudio does not reimplement the mirroring engine or terminate the shared ADB server on exit.

## Download

Download the latest **ScrcpyStudio-win-x64.zip** from the [GitHub Releases](https://github.com/leesya237/ScrcpyStudio/releases) page, extract it, and run `ScrcpyStudio.exe`.

On first launch, the app downloads the official scrcpy 5.1 Windows x64 archive, verifies its SHA-256, and extracts the runtime to:

`%LOCALAPPDATA%\ScrcpyStudio\runtime`

The release ZIP contains the GUI executable only; the official scrcpy runtime is downloaded separately. Internet access is required for first-run setup.

## Build locally

Requirements: Windows 10/11 x64 and the stable Rust toolchain with the MSVC target.

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --release --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc
```

The executable is created at:

`rust\target\x86_64-pc-windows-msvc\release\scrcpy-studio.exe`

## Device setup

- **USB:** Enable Developer options and USB debugging, connect the phone, and accept its debugging authorization prompt.
- **Wireless:** Enable Wireless debugging. Use the app's pairing section with Android's pairing address and pairing code, then connect using the separate connect address shown by Android.

## Sandboxie Plus testing

1. Extract the release ZIP.
2. Launch `ScrcpyStudio.exe` inside a test sandbox.
3. Allow the sandboxed app to access the network and write to its sandboxed LocalAppData location for first-run runtime setup.
4. USB debugging, wireless ADB, mDNS discovery, and child-process creation may be restricted by sandbox policy. If a test fails, review the specific Sandboxie access rule rather than disabling protections globally.
5. Close ScrcpyStudio to end its owned scrcpy process, then discard the sandbox when finished.

Sandboxie compatibility depends on the sandbox's configured network, file, USB, and child-process permissions. It is not claimed to work under every restrictive sandbox profile.

## Third-party components

Scrcpy and Android Debug Bridge (ADB) are third-party components distributed by their respective upstream projects. Review the [scrcpy license](https://github.com/Genymobile/scrcpy/blob/master/LICENSE) and upstream notices before redistribution.
