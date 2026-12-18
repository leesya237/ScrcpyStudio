<div align="center">

# ScrcpyStudio

### Android screen mirroring, made simpler on Windows.

A lightweight desktop control center for **scrcpy** and **Android Debug Bridge (ADB)** — built with Rust and egui.

[![Windows 10](https://img.shields.io/badge/Windows-10%2022H2%2B-0078D4?logo=windows11&logoColor=white)](#system-requirements)
[![Windows 11](https://img.shields.io/badge/Windows-11-0078D4?logo=windows11&logoColor=white)](#system-requirements)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-x64-6B7280)](#system-requirements)

[**Get the latest release**](https://github.com/leesya237/ScrcpyStudio/releases/latest) · [Report a bug](https://github.com/leesya237/ScrcpyStudio/issues/new) · [Source code](https://github.com/leesya237/ScrcpyStudio)

</div>

---

## Overview

ScrcpyStudio brings the everyday scrcpy workflow into a focused Windows interface. Discover Android devices, set up USB or wireless ADB connections, adjust mirroring options, and launch the official scrcpy engine from one place.

> [!IMPORTANT]
> **ScrcpyStudio is a GUI and workflow manager — scrcpy does the actual mirroring.** It does not replace, fork, or reimplement the scrcpy engine.

## Features

| | Feature | Details |
|:---:|---|---|
| ◫ | **Device management** | Scan for connected Android devices and view their connection status. |
| ⇄ | **USB & wireless ADB** | Work with USB debugging or Android Wireless debugging. |
| ◉ | **Wireless pairing** | Enter Android's pairing address and temporary pairing code, then connect using the separate connection endpoint. |
| ▣ | **Mirroring controls** | Configure available resolution, frame rate, bitrate, and codec options before launching scrcpy. |
| ⚙ | **Session options** | Access supported options such as stay-awake, screen-off, and audio forwarding. |
| ↓ | **Runtime setup** | Detect the required scrcpy/ADB runtime and offer first-run installation with checksum verification. |
| ⏻ | **Process cleanup** | Stop the scrcpy process launched by ScrcpyStudio when the application closes. |
| ◐ | **Desktop experience** | A compact, Fluent-inspired interface with light and dark appearance options. |

## Get started

### 1. Download

Go to [**GitHub Releases**](https://github.com/leesya237/ScrcpyStudio/releases/latest) and download:

`ScrcpyStudio-win-x64.zip`

### 2. Extract

Extract the ZIP archive to a folder where your Windows account has permission to run and write files.

### 3. Launch

Run `ScrcpyStudio.exe`.

On startup, ScrcpyStudio checks for the required scrcpy and ADB components in your Windows `PATH` and its application runtime directory. If a complete runtime is not found, the app offers to install it.

### 4. Install the runtime when prompted

Choose **Install now** to download the official **scrcpy 5.1 Windows x64** package. The downloaded archive is checked against its SHA-256 checksum before extraction.

The runtime is installed for your Windows user at:

```text
%LOCALAPPDATA%\ScrcpyStudio\runtime
```

The package includes ADB; a separate system-wide ADB installation is not required. Internet access is needed for the runtime download.

## Connect your Android device

### USB connection

1. On your phone, open **Settings → About phone** and enable Developer options (the exact steps vary by manufacturer).
2. In **Developer options**, enable **USB debugging**.
3. Connect your phone to the PC using a USB data cable.
4. Unlock your phone and accept the USB debugging authorization prompt.
5. Open ScrcpyStudio's **Devices** page and refresh the device list.

### Wireless debugging

Wireless debugging is available on supported Android versions (generally Android 11 and newer).

1. Connect your phone and PC to the same Wi-Fi network.
2. On your phone, open **Developer options** and enable **Wireless debugging**.
3. Tap **Pair device with pairing code**. Android displays a temporary six-digit code and a pairing address.
4. In ScrcpyStudio, enter the **pairing address** and **pairing code**.
5. After pairing, return to the main Wireless debugging screen. Use the separate **IP address and port** shown there as the connection address.
6. Refresh the device list and start mirroring when the device is connected.

> [!NOTE]
> Android uses separate endpoints for pairing and connecting. The pairing port shown in **Pair device with pairing code** is not necessarily the connection port on the main Wireless debugging screen. Use each address for its matching step. Menu names and layouts vary by phone manufacturer.

## System requirements

| Component | Supported baseline |
|---|---|
| Operating system | 64-bit Windows 10, version 22H2, or Windows 11 |
| Architecture | x64 (`x86_64-pc-windows-msvc`) |
| Android connection | USB debugging or supported Wireless debugging |
| Runtime | Official scrcpy package and ADB; setup is offered by the app if missing |

**Compatibility notes**

- Windows 10 versions earlier than 22H2 are outside the supported baseline.
- Windows on ARM is not currently a native target; this release is built for x64.
- Successful mirroring also depends on Android debugging authorization, network or USB connectivity, and compatibility with upstream scrcpy.
- GitHub Actions build checks confirm that the project compiles on the configured Windows runner images. They do **not** prove that every PC, driver, GPU, or Android device has been physically tested.

## Build from source

### Prerequisites

- Windows 10 22H2 or Windows 11 (x64)
- [Rust stable toolchain](https://www.rust-lang.org/tools/install)
- Visual Studio Build Tools with the MSVC C++ build tools and Windows SDK

### Compile

Open PowerShell in the repository root:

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
<summary><strong>Runtime installation fails</strong></summary>

- Check that your PC can access GitHub Releases.
- Check whether a firewall, proxy, or security tool is blocking the download.
- Retry the setup and allow the checksum verification to finish.
- If the problem continues, [open an issue](https://github.com/leesya237/ScrcpyStudio/issues) with the error shown by the app.

</details>

<details>
<summary><strong>No device is detected over USB</strong></summary>

- Use a USB cable that supports data, not charging only.
- Make sure USB debugging is enabled.
- Unlock the phone and accept its debugging authorization prompt.
- Check the device's USB mode and Windows ADB driver if it still does not appear.

</details>

<details>
<summary><strong>Wireless pairing or connection fails</strong></summary>

- Make sure Wireless debugging is enabled.
- Keep the phone and PC on the same network, with device-to-device communication allowed.
- Use the temporary pairing address and code only for pairing.
- After pairing, use the separate address and port from the main Wireless debugging screen to connect.
- Generate a new pairing code if the previous one expires.

</details>

<details>
<summary><strong>The device appears as unauthorized or offline</strong></summary>

Unlock the phone and check for an authorization prompt. If necessary, disconnect and reconnect the device, then refresh the device list.

</details>

<details>
<summary><strong>Mirroring does not start</strong></summary>

Confirm that the device is connected and authorized, and that runtime setup completed successfully. Some features depend on the Android version, device manufacturer, and upstream scrcpy support.

</details>

<details>
<summary><strong>The app closes but a mirroring process remains</strong></summary>

ScrcpyStudio is designed to clean up the scrcpy process it launches when the app exits. If this does not happen, please report the steps and logs so the issue can be investigated.

</details>

## Built with

- [Rust](https://www.rust-lang.org/) — application language
- [egui](https://github.com/emilk/egui) / [eframe](https://github.com/emilk/egui) — desktop user interface
- [scrcpy](https://github.com/Genymobile/scrcpy) — Android screen mirroring engine
- [Android Debug Bridge (ADB)](https://developer.android.com/tools/adb) — Android device communication

ScrcpyStudio downloads the scrcpy runtime from the official scrcpy release source when setup is required. The GUI release archive does not bundle that runtime. Third-party components remain subject to their respective licenses and notices; review upstream terms before redistributing them.

## Support and feedback

Found a bug or have an idea?

- [Open an issue](https://github.com/leesya237/ScrcpyStudio/issues)
- [Browse existing issues](https://github.com/leesya237/ScrcpyStudio/issues)

When reporting a connection problem, include your Windows version, Android version, connection type (USB or wireless), and the exact error message. Do not include passwords, pairing codes, or other private credentials.

---

<div align="center">

**ScrcpyStudio** · A simpler way to manage Android mirroring on Windows.

[Back to top](#scrcpystudio)

</div>
