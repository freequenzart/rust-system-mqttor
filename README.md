# RustSystemMQTTor

A small Rust background application publishing system telemetry to Home Assistant over MQTT.
Windows includes a native tray menu and settings dialog. Linux has separate terminal and optional
desktop builds, sharing the same core. Both Linux variants have been tested on Ubuntu 24.04 x86_64
under WSL2, including the settings window through WSLg. Other target distributions and ARM hardware
still need runtime validation. See [Linux installation](deploy/linux/README.md).

Source code: [freequenzart/rust-system-mqttor](https://github.com/freequenzart/rust-system-mqttor).

## Windows Quick Start

The Windows x64 release is a single executable. Copy `RustSystemMQTTor.exe` to a permanent
folder and launch it. Rust, .NET and LibreHardwareMonitor are not required to run it.
The supplied artwork is embedded in the executable, tray and settings window.

1. Configure Home Assistant's MQTT integration and an MQTT broker, such as the Mosquitto add-on.
   Create a dedicated MQTT user.
2. On the first launch, **Settings** opens automatically. Enter the broker hostname/IP, port
   and credentials. This is the **MQTT broker address**, not the Home Assistant web address
   or port 8123. No Home Assistant access token is required.
3. Check device name, unique ID and interval. Leave **Enable publishing** selected and click
   **Save**. Validated settings are saved atomically and applied immediately.
4. Find six base sensors and four sensors per mounted drive under Home Assistant's
   Settings > Devices & services > MQTT.

Cancel leaves the initial configuration disabled, without connecting to MQTT. Finish setup later
through **Settings ...** in the tray menu. The icon may be in Windows' hidden-icons area.
No broker, sensor provider or autostart entry is installed automatically.

To upgrade, exit the old app, replace the executable and restart. Existing configuration is preserved;
open Settings through the tray. There is no need to delete the configuration.

## Linux Quick Start

The terminal variant has no GUI dependencies and is intended for servers and Raspberry Pi OS Lite.
The optional `desktop` feature adds a settings window and StatusNotifier tray for X11/Wayland.
Both include a terminal setup assistant, and services never prompt interactively.

```sh
rustsystemmqttor setup
rustsystemmqttor check
rustsystemmqttor run --headless
```

On a desktop build, `rustsystemmqttor` starts monitoring with its graphical settings; `settings` opens
only the editor. Without a tray host, the window remains available. The application-menu entry provides
a separate Settings action. Terminal builds are the default (`--no-default-features`); build desktop
with `--features desktop`. Native build/package instructions, user/system services and security notes
are in [Linux Installation](deploy/linux/README.md).

### Distribution Instructions

Follow the steps in order, as your normal Linux user. Do not run Cargo or the setup assistant as root.
The examples assume the complete source tree is at `~/src/rust-system-mqttor`; a Windows `.exe` cannot
be installed as a Linux executable. After installing your distribution's dependencies, follow
[Source Checkout](deploy/linux/README.md#source-checkout) to clone the GitHub repository before building.
Prebuilt ARM releases are not provided.

| System | Preparation and installation sequence |
| --- | --- |
| Ubuntu / Debian / Linux Mint | [Install dependencies](deploy/linux/README.md#ubuntu--debian--linux-mint), then [Rust and a native build](deploy/linux/README.md#rust-and-native-build), then [system-wide installation](deploy/linux/README.md#system-wide-installation) |
| Raspberry Pi OS Lite / Desktop | [Pi preparation](deploy/linux/README.md#raspberry-pi-os), then the same build/install steps; for unattended operation finish with the [system service](deploy/linux/README.md#system-service--unattended-pi) |
| Fedora Workstation / Server | [Fedora dependencies](deploy/linux/README.md#fedora-workstation--server), then the same build/install steps |
| Bazzite | [Toolbox build and user-local installation](deploy/linux/README.md#bazzite-toolbox-and-user-installation); run the resulting application on the host, not inside Toolbox |
| Windows with WSL2 | [Local WSL commands](deploy/linux/README.md#local-wsl-tests); Linux build output is separate from Windows output |

Choose **one** monitoring mode per configuration: an interactive desktop process, a systemd user
service after sign-in, or a system service at boot. Do not start all three with the same configuration.
The installation recipes include exact commands for setup, validation, start, logs, reload and updates.

### Linux File Locations

| File / purpose | Location |
| --- | --- |
| Complete source checkout | `~/src/rust-system-mqttor/` in these examples |
| Native executable before installation | `target/release/RustSystemMQTTor` inside the source tree |
| Packaged release | `target/RustSystemMQTTor-linux-<architecture>-<terminal-or-desktop>.tar.gz` |
| Installed executable, normal distributions | `/usr/local/bin/rustsystemmqttor` |
| Installed executable, Bazzite user installation | `~/.local/bin/rustsystemmqttor` |
| User configuration, including a stored password | `~/.config/RustSystemMQTTor/config.toml`, mode `0600` |
| Generated user service | `~/.config/systemd/user/rustsystemmqttor.service` |
| System-service configuration | `/etc/rustsystemmqttor/config.toml`, owner `root:rustsystemmqttor`, mode `0640` |
| Optional system-service password environment file | `/etc/rustsystemmqttor/environment`, owner `root:root`, mode `0600` |
| Optional public MQTT CA certificate for a system installation | `/usr/local/share/rustsystemmqttor/ca.pem`, owner `root:root`, mode `0644` |
| System-service unit | `/etc/systemd/system/rustsystemmqttor.service` |
| Desktop menu entry, system-wide / user-local | `/usr/local/share/applications/rustsystemmqttor.desktop` / `~/.local/share/applications/rustsystemmqttor.desktop` |
| Desktop icon, system-wide / user-local | `/usr/local/share/icons/hicolor/256x256/apps/rustsystemmqttor.png` / `~/.local/share/icons/hicolor/256x256/apps/rustsystemmqttor.png` |
| System-service runtime / state directories | `/run/rustsystemmqttor/` / `/var/lib/rustsystemmqttor/`, created by systemd |
| Headless service logs | systemd journal; use `journalctl`, not a log file beside the executable |

User configuration and user-service paths follow `XDG_CONFIG_HOME` when set. Custom `--config` paths
are supported. Do not place writable configuration beside `/usr/local/bin/rustsystemmqttor`, and do
not use a private home-directory CA certificate for the system service: its home access is blocked.

## Language

English is the default and fallback. German is automatically selected for a German Windows display
language, including Austrian and Swiss variants. Menus, settings, status, validation and sensor names
are localized, with proper umlauts and `ß`. Non-Windows detection uses `LC_ALL`, `LC_MESSAGES`, then
`LANG`. Technical logs and documentation are English; command names and configuration keys stay English.
Restart after changing the system language. Custom Home Assistant entity names may override discovery names.

## Measurements

| Sensor | Unit / behavior |
| --- | --- |
| CPU usage | Total usage in %, after an initial warm-up measurement |
| RAM usage | % of physical RAM |
| RAM used / total | GiB in Home Assistant |
| Uptime | Seconds since system boot, not application start |
| Temperature | Highest valid matching sensor value, in degrees Celsius |
| Drive total / free / used | GiB per mounted drive in Home Assistant |
| Drive usage | % per mounted drive |

MQTT JSON includes readable strings: `ram_used`, `ram_total` and, inside each drive,
`total`, `used`, `free`, for example `"59.65 GiB"` or `"512.00 MiB"`. Units are chosen automatically
from B through EiB. Binary units are intentional: 1 GiB = 1,073,741,824 bytes.

Exact integer byte fields (`ram_used_bytes`, `ram_total_bytes`, drive `*_bytes`) remain available.
Home Assistant templates convert them to numeric GiB while preserving entity unique IDs.
Percentages and temperatures are rounded to two decimals. Discovery suggests two display decimals
except for uptime; custom Home Assistant unit/display settings can override these defaults.
JSON numbers may show `12.5` instead of `12.50`; readable size strings always include two decimals.

The `disks` object contains name, mount point, file system, SSD/HDD type when available, removable flag,
capacity and usage. These are mounted volumes, not physical-drive or SMART health statistics.
Zero-capacity media is omitted. IDs use mount points, so enumeration order and volume label changes
do not create new entities. A different mount point creates new entities; another drive at the same
letter reuses them. New drives are discovered at the next sample. Removed drives become unavailable
while their entities remain for reconnection. Discovery is sent in bounded batches.

### Optional Windows Temperatures

Windows has no universal reliable CPU temperature interface. Without a compatible provider,
temperature is **unavailable**; other measurements continue. No temperatures are fabricated.

The optional [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor)
WMI integration is unchanged. LibreHardwareMonitor is **not embedded, bundled or started** by this app.
It must run separately and expose `ROOT\LibreHardwareMonitor`. Version 0.9.4 is known to provide that
interface; newer versions may not. Check upstream security/support information before choosing any
provider version. Its hardware access may require administrator privileges; RustSystemMQTTor does not.

Enable **LibreHardwareMonitor (WMI)** and optionally set **Sensor filter** to `CPU Package`, or use:

```toml
[temperature]
libre_hardware_monitor = true
label_contains = "CPU Package"
```

The filter is a case-insensitive substring. Empty selects the highest temperature, which may belong
to a GPU or motherboard rather than the CPU. `sample` reports `temperature_source`. The provider must
remain running; unavailable WMI is logged. Linux uses `sysinfo` hardware-monitor/thermal sensors where
hardware and permissions allow.

## Windows Settings And Autostart

Settings cover device identity, interval, broker, port, credentials, password environment variable,
TLS/CA file, topic prefix, Home Assistant discovery and temperature filtering. Save reloads MQTT.
Broker errors do not close the app. Configuration: `%APPDATA%\RustSystemMQTTor\config.toml`.
See [config.example.toml](config.example.toml) for the complete format.

The tray also offers status, manual reload, publish now, log folder, start with Windows and quit.
Autostart uses the current user's Run registry key and absolute executable/configuration paths.
Move the executable to a permanent location before enabling it. Enable again after moving it.
This is not a Windows service: the tray starts after sign-in.

One running instance is allowed per configuration file. Separate configurations require unique device IDs.
A leftover `.lock` file is harmless; the OS lock determines ownership. Logs are at
`%LOCALAPPDATA%\RustSystemMQTTor\logs`, with daily rotation and at most seven files.

## CLI

```powershell
.\RustSystemMQTTor.exe setup
.\RustSystemMQTTor.exe settings
.\RustSystemMQTTor.exe init
.\RustSystemMQTTor.exe check
.\RustSystemMQTTor.exe sample
.\RustSystemMQTTor.exe --config C:\Monitoring\pc.toml run
.\RustSystemMQTTor.exe run --headless
.\RustSystemMQTTor.exe autostart enable
.\RustSystemMQTTor.exe autostart disable
```

No subcommand starts the Windows tray. Only `run` (also the default) connects to MQTT.
`setup` explicitly runs the terminal assistant and saves only after confirmation; it requires a terminal.
`settings` opens the graphical editor (native Windows dialog or optional Linux desktop feature).
`init` creates a disabled configuration without overwriting existing files or opening the dialog.
`check` validates configuration, password environment and CA file access, not broker reachability.
`sample` measures locally without MQTT. `--config` works for every command. Headless mode has no dialog
and requires an existing configuration; run `setup` or `init` first. Stop with Ctrl+C, or SIGTERM on Unix.
Linux headless logs go to stdout/stderr. SIGHUP reloads a running Unix headless process.
Linux `autostart` manages a systemd user service rather than a desktop tray process.

## MQTT And Security

Default topics: `rustsystemmqttor/<device_id>/state` and `.../availability`.
JSON measurements are not retained, avoiding stale values on a new subscription. Discovery and
availability are retained with QoS 1. On unexpected disconnection the broker publishes the `offline`
last will. Reconnect is attempted after five seconds. `homeassistant/status = online` triggers fresh
discovery and measurements. Discovery/status topics are configurable. Sensors expire after
`3 * interval_seconds + 30` seconds without updates. Shutdown/reload attempts an acknowledged offline
publication, with a three-second timeout.

Enable TLS and set the broker's TLS port, usually 8883, for encryption. Certificate and hostname
verification remain enabled. The OS certificate store is used; optionally select a PEM CA certificate.
Use an absolute CA path and a hostname matching the certificate. Without TLS, MQTT passwords are
transmitted unencrypted.

The password field is masked, but a directly entered password is stored as plaintext in TOML.
Alternatively set **Password env.** / `mqtt.password_env` to `RSMM_MQTT_PASSWORD`. That variable takes
precedence over the stored password and must exist in the started process. For autostart, create a user
environment variable and sign in again. There is no fallback if it is missing. Environment variables
are not a credential vault; Windows Credential Manager is not integrated. Protect configuration/logs
and restrict broker permissions to the required topics. Passwords are not intentionally logged;
malformed TOML errors do not echo file contents.

Keep `device_id` stable. Changing IDs or topic prefixes leaves old retained discovery records until
explicitly removed from the broker. Disabling discovery does not remove existing records.

## Development

Rust stable (at least 1.88), `rustfmt` and `clippy` are required. The lockfile is included.
Use Windows MSVC with Visual Studio C++ Build Tools, or GNU with LLVM-MinGW. The resource compiler
embeds the JPEG artwork and native dialog at build time; no runtime image/UI files are needed.

With Git installed, clone the repository and enter the project directory:

```powershell
git clone https://github.com/freequenzart/rust-system-mqttor.git
cd rust-system-mqttor
```

For Linux dependency installation, source checkout and native builds, follow
[Linux Installation](deploy/linux/README.md). If you download a source ZIP from GitHub instead,
extract the complete archive, including hidden configuration directories and the root JPEG artwork.

The local setup uses Rust at `%USERPROFILE%\.cargo\bin` and LLVM-MinGW at
`%LOCALAPPDATA%\RustSystemMQTTor\toolchains\llvm-mingw-20261202-ucrt-x86_64`. VS Code and the development
script find these without a system-wide PATH change. On another machine install Rust from
[rustup.rs](https://rustup.rs), extract the official
[LLVM-MinGW release](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202) and add its `bin` to PATH.
The local archive was verified against its published SHA256. [.cargo/config.toml](.cargo/config.toml)
contains GNU-only linker settings.

```powershell
.\scripts\dev.ps1 validate
.\scripts\dev.ps1 sample
.\scripts\dev.ps1 release
.\target\release\RustSystemMQTTor.exe
```

On an interactive Windows desktop also run:

```powershell
cargo test --locked -- --ignored --test-threads=1
```

CI checks formatting, tests and Clippy on Windows/MSVC and Ubuntu (terminal and desktop features),
and is configured to create Windows executables and architecture-specific Linux variant archives.
Local MQTT tests cover discovery, real measurements, broker loss, reconnect, Home Assistant birth and
offline shutdown without an external broker. Native tests cover tray lifecycle, settings validation,
password masking, Unicode, Save and Cancel. A real Home Assistant instance and actual sensor hardware
still require testing with your environment.

## Platform Structure

- `config`: validated TOML and atomic saving.
- `metrics`: CPU/RAM/drives/uptime using `sysinfo`, optional Windows WMI temperatures.
- `discovery` and `mqtt`: shared Home Assistant and MQTT logic.
- `i18n`: automatic German detection with English fallback.
- `app`: background supervision and reload.
- `setup`: explicit interactive terminal configuration with masked password input.
- `platform/windows` and `platform/settings`: native tray, settings and user autostart.
- `platform/desktop` and `platform/desktop_tray`: optional Linux settings and StatusNotifier tray.
- `platform/linux` and `deploy/linux`: systemd user integration and deployment templates.

Linux native TLS builds require OpenSSL development libraries and pkg-config. Desktop builds additionally
require OpenGL/X11/Wayland development libraries. Lite builds have no GUI runtime dependencies.
Bazzite, Mint and Raspberry Pi OS hardware/desktop behavior are not yet runtime-validated; ARM binaries,
deb/rpm packages and Flatpak integration are not provided. For Bazzite, prefer Toolbox/Distrobox
development instead of changing the immutable base system.