<div align="center">

# ScrcpyStudio

**A clean, lightweight Windows control center for Android screen mirroring.**

Built with Rust + egui. Powered by the official scrcpy and Android Debug Bridge tools.

[![Windows 10](https://img.shields.io/badge/Windows-10%2022H2-0078D4?logo=windows11&logoColor=white)](#compatibility)
[![Windows 11](https://img.shields.io/badge/Windows-11-0078D4?logo=windows11&logoColor=white)](#compatibility)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-See%20upstream%20notices-lightgrey)](#third-party-components)

[**Download latest release**](https://github.com/leesya237/ScrcpyStudio/releases/latest) · [Report a problem](https://github.com/leesya237/ScrcpyStudio/issues) · [View source](https://github.com/leesya237/ScrcpyStudio)

</div>

---

## Explore

- [What it does](#what-it-does)
- [Highlights](#highlights)
- [Download and install](#download-and-install)
- [Windows compatibility](#compatibility)
- [Connect an Android device](#connect-an-android-device)
- [Build from source](#build-from-source)
- [Troubleshooting](#troubleshooting)
- [Third-party components](#third-party-components)

## What it does

ScrcpyStudio gives the official scrcpy engine a desktop GUI. It discovers Android devices, helps connect over USB or wireless ADB, and starts mirroring with your selected quality settings.

> **The mirroring engine is scrcpy.** ScrcpyStudio does not replace or reimplement scrcpy; it manages the desktop workflow around the official tools.

## Highlights

| Area | Included |
| --- | --- |
| Desktop UI | Fluent-inspired layout with dark and light themes |
| Device discovery | USB and wireless ADB device scanning |
| Wireless setup | Pairing and connecting through Android Wireless debugging |
| Mirroring | Official scrcpy process with selectable bitrate, FPS, resolution and codec |
| Session options | Stay-awake, turn-screen-off and audio forwarding controls |
| Runtime | First-run download with SHA-256 verification |
| Cleanup | ScrcpyStudio stops the scrcpy process it launched when the app exits |

## Download and install

1. Open [**Latest Releases**](https://github.com/leesya237/ScrcpyStudio/releases/latest).
2. Download **ScrcpyStudio-win-x64.zip**.
3. Extract the ZIP to a folder you can write to.
4. Run **ScrcpyStudio.exe**.

On startup, ScrcpyStudio checks the Windows `PATH` and its local runtime folder for a complete scrcpy + ADB environment (including `scrcpy-server`). If the required components are missing, the app asks whether to install them.

Choose **Install now** to download the official **scrcpy 5.1 Windows x64** package. ScrcpyStudio verifies its SHA-256 checksum before extracting the runtime to:

```text
%LOCALAPPDATA%\ScrcpyStudio\runtime
```

The package includes both scrcpy and ADB, so a separate system-wide installation is not required. An internet connection is needed only when installing or refreshing the runtime.

## Compatibility

**Supported target: 64-bit Windows 10, version 22H2, and Windows 11.**

- The app is built for the `x86_64-pc-windows-msvc` target.
- Windows 10 versions earlier than 22H2 are not part of the supported baseline.
- Windows on ARM is not currently a native target; this package is x64.
- Actual mirroring also depends on a working USB or network connection, Android debugging authorization, and device/Android compatibility with upstream scrcpy.
- GitHub Actions verifies Windows compilation on its Windows runner images. This is a build check, not a claim that every PC, driver, GPU, or Android device has been physically tested.

## Connect an Android device

### USB

1. Enable **Developer options** and **USB debugging** on the Android device.
2. Connect the device to the PC with a data-capable USB cable.
3. Accept the Android debugging authorization prompt.
4. Open the **Devices** page and refresh the device list.

### Wireless debugging

1. Connect the phone and PC to a network that allows them to communicate.
2. Enable **Wireless debugging** in Android Developer options.
3. Use Android's **Pair device with pairing code** screen.
4. Enter the pairing address and code in ScrcpyStudio.
5. Connect using the separate connection address shown by Android, then start mirroring.

Menu labels can differ between Android manufacturers and versions.

## Build from source

### Requirements

- Windows 10 22H2 or Windows 11 x64
- Stable Rust toolchain
- Visual Studio Build Tools with the MSVC C++ build tools and Windows SDK

### Build

```powershell
rustup target add x86_64-pc-windows-msvc
cargo build --release --manifest-path rust/Cargo.toml --target x86_64-pc-windows-msvc
```

The executable is generated at:

```text
rust\target\x86_64-pc-windows-msvc\release\scrcpy-studio.exe
```

## Troubleshooting

<details>
<summary><strong>The app cannot download the scrcpy runtime</strong></summary>

Check that the PC can access GitHub Releases and that security software or a managed network is not blocking the download. The app verifies the archive checksum before extracting it.
</details>

<details>
<summary><strong>No Android device appears</strong></summary>

For USB, check the cable, USB debugging setting, device authorization prompt and Windows USB/ADB driver. For wireless, check that Wireless debugging is enabled and that both devices can communicate over the network.
</details>

<details>
<summary><strong>The device is listed as unauthorized or offline</strong></summary>

Unlock the phone and accept its debugging authorization prompt. If needed, reconnect the device and refresh the list.
</details>

<details>
<summary><strong>Mirroring does not start</strong></summary>

Confirm that the device is online and authorized. Check the app status and make sure the official scrcpy runtime completed setup. Some device features depend on Android version and manufacturer implementation.
</details>

## Third-party components

ScrcpyStudio uses third-party software maintained by their respective projects:

- [scrcpy](https://github.com/Genymobile/scrcpy) — Android screen mirroring
- [Android Debug Bridge (ADB)](https://developer.android.com/tools/adb) — Android device communication

Please review upstream licenses and notices before redistributing third-party components. ScrcpyStudio's runtime is downloaded from the official scrcpy release source and is not bundled into the GUI ZIP.

---

<div align="center">

Made for a simpler Android mirroring workflow on Windows.

[Back to top](#scrcpystudio)

</div>
