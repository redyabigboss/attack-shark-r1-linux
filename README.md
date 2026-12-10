<p align="center"><img src="packaging/attack-shark-r1-linux.png" width="112" alt="Attack Shark R1 Linux"></p>

# Attack Shark R1 Linux

**Native Linux configurator for the Attack Shark R1 gaming mouse.**

[English](README.md) · [Русский](README.ru.md)

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](LICENSE)
[![Platform: Linux](https://img.shields.io/badge/platform-Linux-informational.svg?style=flat-square&logo=linux&logoColor=white)](#requirements)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Last commit](https://img.shields.io/github/last-commit/redyabigboss/attack-shark-r1-linux?style=flat-square)](https://github.com/redyabigboss/attack-shark-r1-linux/commits/main)
[![Release](https://img.shields.io/github/v/release/redyabigboss/attack-shark-r1-linux?style=flat-square)](https://github.com/redyabigboss/attack-shark-r1-linux/releases)

---

## Contents

- [About](#about)
- [Screenshots](#screenshots)
- [Features](#features)
- [Requirements](#requirements)
- [Installation](#installation)
- [Usage](#usage)
- [Command line](#command-line)
- [How it works](#how-it-works)
- [Troubleshooting](#troubleshooting)
- [FAQ](#faq)
- [Building](#building)
- [Contributing](#contributing)
- [License](#license)
- [Disclaimer](#disclaimer)

## About

The Attack Shark R1 ships with a Windows-only configurator. This project replaces it with a native Linux client that talks to the mouse directly over `hidraw`, with no Wine, no Electron and no web wrapper.

The engine is split into four crates: a wire-format crate that builds and parses the vendor HID feature reports, a transport crate that owns the `hidraw` file and the read handshake, a CLI, and an `egui`/`eframe` desktop interface rendered with OpenGL on X11 and Wayland.

Everything the client writes goes through the vendor configuration collection of the receiver. The mouse keeps its own onboard state; the client reads a block, changes the fields that were edited, and writes the block back unchanged everywhere else.

## Screenshots

<p align="center">
  <img src="docs/screenshots/dpi-1.0.0-en.png" alt="DPI settings" width="700">
</p>

<p align="center">
  <img src="docs/screenshots/polling-1.0.0-en.png" alt="Polling rate" width="700">
</p>

<p align="center">
  <img src="docs/screenshots/power-1.0.0-en.png" alt="Power management" width="700">
</p>

<p align="center">
  <img src="docs/screenshots/buttons-1.0.0-en.png" alt="Button remapping" width="700">
</p>

<p align="center">
  <img src="docs/screenshots/about-1.0.0-en.png" alt="About" width="700">
</p>

Russian interface: [DPI](docs/screenshots/dpi-1.0.0-ru.png) · [Polling](docs/screenshots/polling-1.0.0-ru.png) · [Power](docs/screenshots/power-1.0.0-ru.png) · [Buttons](docs/screenshots/buttons-1.0.0-ru.png) · [About](docs/screenshots/about-1.0.0-ru.png)

## Features

| Function | Status | Notes |
| --- | :---: | --- |
| Eight DPI stages, per-stage colour, active stage | ✅ Works | Written to the mouse and read back |
| Angle snap, ripple control | ✅ Works | Sensor block `0x04` |
| 125 / 250 / 500 / 1000 Hz | ✅ Works | Report `0x06` |
| Deep sleep timer, key response time | ✅ Works | Report `0x05` |
| Button map, 18 slots, 37 actions | ✅ Works | Report `0x08`, slot mirror handled |
| Battery level | ✅ Works | Notification report `03 10 40 01 08` |
| English / Russian interface | ✅ Works | Switch in the header |
| Self-update | ✅ Works | GitHub release, SHA-256 checked, AppImage replaced in place |
| Lighting | — | No tab by design: the client never changes mode, brightness, speed or colour |
| Profiles, macros | ❌ Not implemented | Report `0x09` is not decoded |
| Motion Sync, lift-off height | ❌ Not implemented | No field identified in the vendor blocks |
| BLE | ❌ Not supported | GATT, not `hidraw` |

## Requirements

- Attack Shark R1 (`MS_3`), 2.4 GHz receiver `1d57:fa60` or wired `1d57:fa61`.
- Linux with `hidraw` and udev.
- X11 or Wayland session; OpenGL drivers for the GUI.
- Rust 1.85 or newer to build from source.

Other Attack Shark models are not covered. The vendor software also serves them from separate model folders, and their report layouts differ.

## Installation

### AppImage

Download `AttackSharkR1Linux-x86_64.AppImage` from the [releases](https://github.com/redyabigboss/attack-shark-r1-linux/releases) page.

```bash
chmod +x AttackSharkR1Linux-x86_64.AppImage
./AttackSharkR1Linux-x86_64.AppImage
```

### From source

```bash
git clone https://github.com/redyabigboss/attack-shark-r1-linux.git
cd attack-shark-r1-linux
cargo build --release
./target/release/attack-shark-r1-linux
```

### Device permissions

The configuration collection is a separate HID interface, and it is root-only until the rule is installed.

```bash
sudo cp udev/99-attack-shark-r1-linux.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Replug the receiver or the cable afterwards. Check access with:

```bash
./target/release/asr1 status
```

## Usage

The window has five pages:

- **DPI** — eight stages, each with a slider, an exact value, a colour and an on/off switch; the active stage is selected by the numbered chip; angle snap, ripple control and the DPI reset live in the sensor card.
- **Polling** — 125, 250, 500 or 1000 Hz, applied on click.
- **Power** — deep sleep timer, key response time and the battery card.
- **Buttons** — 18 slots mapped to 37 actions, including media keys, DPI control and browser commands.
- **About** — version, device identifiers and sensor specifications.

`Read` reloads every block from the mouse and drops unsaved edits. `Apply` writes the block of the current page only. The interface is available in English and Russian; the language switch is in the header.

## Command line

`asr1` exposes the same protocol without a window.

```bash
asr1 status
asr1 dpi --stages 800,1600,3200 --active 2
asr1 polling 500
asr1 power --sleep 5 --deep-sleep 15 --debounce 4
asr1 save
asr1 config
asr1 apply
```

`asr1 update --check` asks GitHub for a newer release; `asr1 update` downloads it, verifies the SHA-256 from `SHA256SUMS` and replaces the running AppImage. The window does the same from the About page, then restarts itself.

`save` stores the current values next to the binary, falling back to `~/.config/attack-shark-r1-linux/config.json`. `apply` writes the stored profile and keeps the lighting fields of the mouse untouched.

## How it works

The receiver exposes four HID interfaces. Interface 2 is the vendor configuration collection: usage page `0x000B`, feature reports only, no input or output endpoints. The client finds it by parsing report descriptors for that usage page and report id `0x04`, so the `hidrawN` number does not have to be hardcoded.

A read is a handshake, not a plain `GET_FEATURE`:

1. `SET_FEATURE 0xA0 [id, len, 0, flag, 0, 0, 0]` asks the mouse to prepare a block.
2. Wait 500 ms on the 2.4 GHz link, 100 ms on the wire.
3. `GET_FEATURE 0xA0` must answer `a0 01 …`; anything else means the mouse is asleep or busy.
4. `GET_FEATURE <id>` returns the block, which starts with its own id.

Writes are a single `SET_FEATURE` with the full block and its checksum. Every block is 14 or 15 bytes, and the last byte is a sum over the payload.

Blocks in use: `0x04` DPI stages and sensor flags, `0x05` power and lighting, `0x06` polling rate, `0x08` button map. Notifications arrive as `03 <model> <kind> <??> <value>`, which is where the battery percentage comes from.

The button map has a quirk worth knowing: on write the mouse swaps slots 17 and 18, so the client mirrors them on the way out to keep the read-back identical.

Protocol notes, block layouts, checksums and live byte captures are in [docs/PROTOCOL.md](docs/PROTOCOL.md) (Russian).

## Troubleshooting

| Symptom | Cause | Fix |
| --- | --- | --- |
| `permission denied` on the device | udev rule missing | Install the rule, run `udevadm trigger`, replug |
| Mouse not found | Receiver unplugged, or the mouse is off | Replug the receiver, turn the mouse on |
| `the mouse did not answer the read handshake` | The mouse is asleep | Move it or click a button, then press `Read` |
| Values reset after replug | The mouse was not asked to store them | Press `Apply` and leave the mouse idle for a second |
| Battery stays empty | Link is idle | Move the mouse; the value arrives with a notification |
| Window does not appear on Wayland | Missing `/dev/dri` access or software GL | Run with `LIBGL_ALWAYS_SOFTWARE=1` |
| Update says the directory is not writable | AppImage lives in `/opt` or `/usr` | Move it to `$HOME/Applications` and start it from there |

## FAQ

**Does this replace the Windows application completely?**
For DPI, polling, power, buttons and battery — yes. Profiles, macros, Motion Sync and lift-off height are not implemented.

**Does it change my lighting?**
No. The lighting block is read and written back byte for byte. There is no lighting page and no lighting command.

**Does it flash firmware?**
No. The client only sends configuration feature reports.

**Why is the debounce slider 2–25 ms when reviews mention 4 ms?**
The vendor model XML defines the range as 2–25. The hardware accepts any value in that range and reads it back unchanged; the review figure is a floor used by the stock profile, not a hardware limit.

**Will it work with the R1 SE, X11 or any other model?**
No. Only the R1 (`MS_3`) is implemented, and detection is by the vendor collection descriptor.

**Does the application update itself?**
Yes, when it runs as an AppImage. It asks the GitHub releases API, compares versions, downloads the asset next to the current file, verifies `SHA256SUMS`, replaces the file and restarts. Set `ASR1_NO_SELF_UPDATE=1` to disable it.

**Why hidraw and not libusb?**
The kernel already owns the device. `hidraw` keeps the mouse working as a mouse while the configurator is open.

## Building

```bash
cargo build --release
cargo test --release
cargo clippy --release --all-targets -- -D warnings
./scripts/build-appimage.sh
```

```
crates/protocol   feature report layouts, DPI table, checksums, live-byte tests
crates/device     hidraw transport, ioctl, collection discovery
crates/cli        asr1
crates/gui        attack-shark-r1-linux, egui + eframe (glow), X11 and Wayland
```

The AppImage is produced by `scripts/build-appimage.sh` and lands in `dist/`. The udev rule, the desktop entry and the icon are bundled inside.

## Contributing

Issues with a device dump are the most useful thing you can send: open the app, press `Read`, and attach the output of `asr1 status`. Report `0x09` captures are especially welcome — that is where macros live.

## License

MIT, see [LICENSE](LICENSE). The bundled Inter font is licensed under the SIL Open Font License, see [packaging/fonts/OFL.txt](packaging/fonts/OFL.txt).

## Disclaimer

Unofficial project. Not affiliated with, endorsed by or supported by Attack Shark. The client writes configuration blocks to the mouse; no firmware is touched. Use it at your own risk.
