# Linux Installation

There are two native build variants. Both share the same TOML configuration, sensors, terminal
setup assistant and MQTT implementation. The desktop variant additionally includes a settings
window and a StatusNotifierItem tray (X11/Wayland). No GTK dependency is needed for the terminal variant.

Source code: [freequenzart/rust-system-mqttor](https://github.com/freequenzart/rust-system-mqttor).

Both variants have passed native tests and strict Clippy checks on Ubuntu 24.04 x86_64 under WSL2.
The terminal wizard was tested in a real PTY, including password masking and Save/Cancel. The settings
window was opened through WSLg and closed through Cancel without saving a configuration.
Linux runtime validation on Bazzite, Mint and Raspberry Pi OS is still required, including real sensor
hardware and desktop tray integration. Archives are built for the architecture of the build machine,
not universally for all Linux systems. Build on a compatible target distribution for older glibc versions.

## Local WSL Tests

The Windows development workstation has an `Ubuntu-24.04` WSL2 distribution with systemd enabled,
an unprivileged default user `rsmm`, Rust, OpenSSL and desktop build dependencies installed.
WSLg provides Linux application windows on the Windows desktop; a separate Linux desktop is not needed.

From PowerShell in the repository root:

```powershell
wsl -d Ubuntu-24.04
# Exit the Linux shell before running the PowerShell commands below.
exit
.\scripts\wsl.ps1 validate
.\scripts\wsl.ps1 validate -Desktop
.\scripts\wsl.ps1 settings -Desktop
.\scripts\wsl.ps1 setup
```

`validate` runs formatting checks, native Linux tests, strict Clippy and the PTY wizard test.
The wrapper also supports `check`, `test`, `lint`, `build`, `release`, `run`, `sample` and `terminal-test`.
Use `-Distribution` to choose another already prepared distribution and `-Config /linux/path/config.toml`
for an application-specific configuration. The wrapper does not install dependencies itself.
Its source directory is the shared Windows checkout, but Cargo output is kept separately under
`$HOME/.cache/rustsystemmqttor/target` inside Linux so Windows and Linux builds cannot overwrite each other.

For direct Cargo commands inside Linux, first run `. "$HOME/.cargo/env"` and set
`export CARGO_TARGET_DIR="$HOME/.cache/rustsystemmqttor/target"`.
The local `rsmm` user has no password or sudo privileges configured; enter the guest as root with
`wsl -d Ubuntu-24.04 -u root` from PowerShell when guest administration is needed.
WSL tests do not establish native boot-service behavior, physical sensor support, or tray-host compatibility
on a full Linux desktop. Hardware measurements inside WSL describe its virtualized environment.

## Installation Order

Use a Bash shell as your normal Linux user. The native installation examples assume a complete
checkout of the GitHub repository at `~/src/rust-system-mqttor`. Keep the sources in the Linux
filesystem for these native build/package recipes under WSL; the local PowerShell wrapper above
instead supports the shared Windows checkout with separate Linux build output.

1. Follow the dependency section for your distribution.
2. Follow **Source Checkout** to obtain the project from GitHub.
3. Follow **Rust And Native Build**, choosing either terminal or desktop, not both command blocks.
4. Follow **System-Wide Installation**, except on Bazzite, which has its own user-local installation.
5. Choose **Desktop**, **User Service**, or **System Service / Unattended Pi**. Only one monitor may
   use a given configuration at a time.

## Ubuntu / Debian / Linux Mint

For Ubuntu 24.04+, Debian 12+ and corresponding Mint releases, install terminal build dependencies:

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev curl ca-certificates git
```

For the desktop variant, additionally run:

```sh
sudo apt-get install -y libxkbcommon-dev libwayland-dev libx11-dev libegl1-mesa-dev libgl1-mesa-dev libxcursor1 libxi6 libxrandr2
```

Continue with **Source Checkout**, **Rust And Native Build**, then **System-Wide Installation** below.
On GNOME, a compatible AppIndicator extension may be needed for the tray, but not for the settings window.

## Raspberry Pi OS

Use a current 64-bit Raspberry Pi OS where possible. Run these commands on the Pi itself, not on
the Windows PC. `uname -m` should report `aarch64` for a 64-bit Pi installation.

```sh
uname -m
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev curl ca-certificates git
```

Continue with **Source Checkout**, **Rust And Native Build** using `variant=terminal`, then **System-Wide Installation**,
then **System Service / Unattended Pi** for automatic startup without login. Lite needs no X11,
Wayland or desktop packages. Compilation may take considerably longer than on a PC.
For Raspberry Pi OS Desktop, optionally install the desktop dependencies from the Ubuntu/Debian
section and select `variant=desktop` instead. ARM32/ARM64 prebuilt releases are not provided.

## Fedora Workstation / Server

On a mutable Fedora installation, install terminal build dependencies:

```sh
sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config openssl-devel curl ca-certificates git
```

For the desktop variant, additionally run:

```sh
sudo dnf install -y libxkbcommon-devel wayland-devel libX11-devel mesa-libEGL-devel mesa-libGL-devel libXcursor libXi libXrandr
```

Continue with **Source Checkout**, **Rust And Native Build**, then **System-Wide Installation**.
Do not run these host `dnf` commands on Bazzite; use the Toolbox instructions instead.

## Source Checkout

After installing the dependencies, clone the repository as your normal user:

```sh
mkdir -p "$HOME/src"
git clone https://github.com/freequenzart/rust-system-mqttor.git "$HOME/src/rust-system-mqttor"
cd "$HOME/src/rust-system-mqttor"
```

If that directory already contains your checkout, use it instead of cloning over it. Do not discard
local changes or user configuration. Alternatively, download the source ZIP from the
[GitHub repository](https://github.com/freequenzart/rust-system-mqttor) and extract the complete tree
to the same location, including hidden configuration directories, `Cargo.lock`, `assets` and the
root JPEG artwork. A source ZIP is not a prebuilt executable.

## Rust And Native Build

Run the following as your normal user. The installer downloads and executes the official rustup
installer; inspect it first if required by your environment. If Rust is already installed through
rustup, skip the first command. Rust stable must be at least 1.88.

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
. "$HOME/.cargo/env"
rustup update stable
rustup default stable
rustc --version
cd "$HOME/src/rust-system-mqttor"
export CARGO_TARGET_DIR="$PWD/target"
```

For servers, Lite and headless services, run **only this build block**:

```sh
variant=terminal
bash scripts/package-linux.sh "$variant"
```

Or, for a graphical settings window and optional tray, run **this block instead**:

```sh
variant=desktop
bash scripts/package-linux.sh "$variant"
```

The script builds natively and creates `target/RustSystemMQTTor-linux-$(uname -m)-$variant.tar.gz`.
The uninstalled executable is `target/release/RustSystemMQTTor`. The archive contains the lowercase
`bin/rustsystemmqttor`, service templates, documentation and, for desktop builds, the generated PNG
and menu entry. The PNG is not a pre-existing source file: install it from the desktop archive.
Keep the same shell open for the installation block so `variant` remains set.
The explicit target directory matches the packaging script's expected `target/release` location;
do not point it at Windows build output. Binaries must match the target architecture and runtime libraries.

## System-Wide Installation

For Ubuntu, Debian, Mint, Fedora and Raspberry Pi OS, continue in the same source-directory shell.
This installs only the executable and optional desktop assets, not an automatic service:

```sh
package_dir="$HOME/.cache/rustsystemmqttor/install-$variant"
install -d "$package_dir"
tar -xzf "target/RustSystemMQTTor-linux-$(uname -m)-$variant.tar.gz" -C "$package_dir"
sudo install -m 755 "$package_dir/bin/rustsystemmqttor" /usr/local/bin/rustsystemmqttor
if [ "$variant" = desktop ]; then
	sudo install -D -m 644 "$package_dir/deploy/linux/rustsystemmqttor.desktop" /usr/local/share/applications/rustsystemmqttor.desktop
	sudo install -D -m 644 "$package_dir/deploy/linux/rustsystemmqttor.png" /usr/local/share/icons/hicolor/256x256/apps/rustsystemmqttor.png
fi
/usr/local/bin/rustsystemmqttor setup
/usr/local/bin/rustsystemmqttor check
/usr/local/bin/rustsystemmqttor sample
```

Enter MQTT credentials in the wizard, not in command-line arguments. Enable publishing before the
final save to start sending measurements when monitoring starts. `check` does not test broker reachability;
`sample` measures locally without connecting to MQTT. The configuration is normally
`~/.config/RustSystemMQTTor/config.toml`, created with mode `0600`; `XDG_CONFIG_HOME` can override its parent.
Continue with exactly one of the monitoring modes below. Do not use `sudo rustsystemmqttor setup`:
that would configure root instead of your own account.

## Bazzite: Toolbox And User Installation

Build in a Toolbox matching the host's Fedora release. Do not layer compilers or development packages
into Bazzite's immutable base. From a **host terminal**, create and enter a build container:

```sh
toolbox create --container rustsystemmqttor-build --release "$(rpm -E %fedora)"
toolbox enter --container rustsystemmqttor-build
```

If the container already exists, skip `toolbox create`. Inside Toolbox, follow **Fedora Workstation /
Server** for dependencies, then **Source Checkout** and **Rust And Native Build**.
The home directory and source tree are shared.
Choose terminal for a headless user service, or desktop for a graphical monitor. Then leave Toolbox:

```sh
exit
```

Back on the **host**, set `variant` to the same value used for the build (`terminal` or `desktop`) and
install into your home directory. The following example selects desktop; change the first line for terminal:

```sh
variant=desktop
cd "$HOME/src/rust-system-mqttor"
package_dir="$HOME/.cache/rustsystemmqttor/install-$variant"
install -d "$package_dir" "$HOME/.local/bin"
tar -xzf "target/RustSystemMQTTor-linux-$(uname -m)-$variant.tar.gz" -C "$package_dir"
install -m 755 "$package_dir/bin/rustsystemmqttor" "$HOME/.local/bin/rustsystemmqttor"
ldd "$HOME/.local/bin/rustsystemmqttor"
export PATH="$HOME/.local/bin:$PATH"
```

Check `ldd` for any `not found` entries before continuing. Container build dependencies do not install
host runtime libraries. Use a matching container/host release and supported host-provided runtimes;
do not solve an ABI mismatch by copying shared libraries into `/usr/lib`. This host recipe has not
been runtime-tested on Bazzite. Run the application on the host so it measures the host, not the container.

For a desktop build, also install a user-local icon and menu entry. The explicit executable paths work
even when the graphical session does not include `~/.local/bin` in its PATH:

```sh
install -D -m 644 "$package_dir/deploy/linux/rustsystemmqttor.png" "$HOME/.local/share/icons/hicolor/256x256/apps/rustsystemmqttor.png"
install -d "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/rustsystemmqttor.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=RustSystemMQTTor
Exec="$HOME/.local/bin/rustsystemmqttor"
Icon=rustsystemmqttor
Terminal=false
Categories=System;Monitor;
Actions=Settings;

[Desktop Action Settings]
Name=Settings
Name[de]=Einstellungen
Exec="$HOME/.local/bin/rustsystemmqttor" settings
EOF
chmod 644 "$HOME/.local/share/applications/rustsystemmqttor.desktop"
```

For either variant, configure and validate on the **host**, as your normal user:

```sh
"$HOME/.local/bin/rustsystemmqttor" setup
"$HOME/.local/bin/rustsystemmqttor" check
"$HOME/.local/bin/rustsystemmqttor" sample
```

Start the desktop monitor with `~/.local/bin/rustsystemmqttor`, or follow **User Service** below using
`"$HOME/.local/bin/rustsystemmqttor" autostart enable`. That generates a unit with the full executable
path. For a terminal-only foreground run use `~/.local/bin/rustsystemmqttor run --headless`.
System-service instructions below assume `/usr/local/bin` and are not the Bazzite installation recipe.

## Terminal / Lite

`setup` explicitly runs the interactive wizard. Existing values are editable defaults, passwords
are entered without echo, and a final confirmation is required to save. Empty password input keeps
the stored password; removing it requires a separate confirmation. Cancel does not change the file.
A password environment variable takes precedence over a stored password.

```sh
rustsystemmqttor setup
rustsystemmqttor run --headless
rustsystemmqttor --config /path/to/pc.toml setup
```

Stop a foreground monitor with Ctrl+C before starting a service with the same configuration.
Noninteractive `setup` fails without creating files. For automation, supply a TOML file, run `check`,
then `run --headless`. A headless start never opens a dialog or wizard and rejects a missing config.
On Linux, status/logs go to standard output/error for capture by systemd/journald.

## Desktop

Launch `rustsystemmqttor` to start monitoring with the settings window and optional tray.
Save validates and applies settings immediately. The initial disabled configuration does not connect
until saved with publishing enabled. `rustsystemmqttor settings` opens only the settings editor.
Editing through this separate editor or `setup` requires reloading/restarting an already running monitor.

Close/Hide keeps monitoring running only when a tray is available; **Quit** exits. Cancel discards
unsaved changes. On desktops without StatusNotifier support, the window stays accessible and closing
it exits. GNOME may require an AppIndicator extension. Without DISPLAY/WAYLAND_DISPLAY, the default
command runs headless; use `setup` first. The terminal build rejects `settings` with a useful message.

The system-wide and Bazzite installation recipes above already install the application-menu entry
and artwork for desktop builds. Start the monitor from the application menu or a terminal:

```sh
rustsystemmqttor
```

For a Bazzite user installation use `~/.local/bin/rustsystemmqttor` if it is not in PATH.
The application-menu action **Settings**, or `rustsystemmqttor settings`, opens only the editor even
when no tray is supported. A menu entry is not a login-autostart entry; launch the desktop monitor manually.

## User Service

After setup, `autostart enable` generates a systemd user unit with the current absolute executable
and config paths and enables it for future sign-ins. It does not start a second monitor immediately.
`autostart disable` disables future automatic starts without terminating an existing process.
The service is headless; open `settings` separately. Choose the service or a desktop monitor for a given
configuration, not both. Before switching, quit the desktop monitor or stop the service.

```sh
rustsystemmqttor autostart enable
systemctl --user start rustsystemmqttor
systemctl --user status rustsystemmqttor --no-pager
journalctl --user -u rustsystemmqttor -n 50 --no-pager
```

The template in `deploy/linux/user` assumes a system-wide executable at `/usr/local/bin/rustsystemmqttor`.
The CLI-generated unit instead quotes and escapes the actual installation/configuration paths.
It is written to `~/.config/systemd/user/rustsystemmqttor.service` by default, or beneath `XDG_CONFIG_HOME`.
User services normally start on sign-in; a system service is recommended for an unattended Pi.

After changing settings, reload the service. To stop it and disable future automatic starts:

```sh
systemctl --user reload rustsystemmqttor
systemctl --user stop rustsystemmqttor
rustsystemmqttor autostart disable
```

On Bazzite, use `~/.local/bin/rustsystemmqttor autostart disable` if needed. Opening the settings editor
for a headless service does not turn it into a tray process; after saving, run the reload command above.

## System Service / Unattended Pi

The service runs as its own unprivileged user, starts at boot without login, reads its configuration
under `/etc`, and writes only its runtime/state directories. Set up as your normal user first, then
install the validated configuration. These administration steps are explicit and never performed by the app:

```sh
if ! id rustsystemmqttor >/dev/null 2>&1; then
	sudo useradd --system --user-group --home-dir /var/lib/rustsystemmqttor --no-create-home --shell /usr/sbin/nologin rustsystemmqttor
fi
sudo install -d -o root -g rustsystemmqttor -m 750 /etc/rustsystemmqttor
user_config="${XDG_CONFIG_HOME:-$HOME/.config}/RustSystemMQTTor/config.toml"
sudo install -o root -g rustsystemmqttor -m 640 "$user_config" /etc/rustsystemmqttor/config.toml
sudo install -m 644 deploy/linux/system/rustsystemmqttor.service /etc/systemd/system/rustsystemmqttor.service
sudo systemctl daemon-reload
```

Run this from the source directory (or extracted package root containing `deploy/linux/system`).
Quit any foreground monitor and stop any user service before enabling this service. If the account
already existed, ensure its group is also named `rustsystemmqttor`. For a custom configuration created
with `--config`, change `user_config` accordingly. The system service reads only the installed `/etc`
copy, not later edits to your home-directory copy. systemd creates `/var/lib/rustsystemmqttor` and
`/run/rustsystemmqttor` for the service; do not make those directories world-writable.
When changing configuration, run the wizard on a user-owned copy, install it again and run
`sudo systemctl reload rustsystemmqttor`. SIGTERM performs a graceful offline publication; SIGHUP reloads.
Instance locks are in a per-user/runtime directory rather than next to the read-only `/etc` configuration.

If `password_env` is configured, an optional root-owned `/etc/rustsystemmqttor/environment` file can
provide it as `RSMM_MQTT_PASSWORD=...` (use systemd EnvironmentFile quoting for special characters).
Restrict that file to mode 0600. It is not a shell script. Environment variables are not a credential vault.
Create the file only if absent, then enter the variable through an editor rather than shell history:

```sh
if ! sudo test -e /etc/rustsystemmqttor/environment; then
	sudo install -o root -g root -m 600 /dev/null /etc/rustsystemmqttor/environment
fi
sudoedit /etc/rustsystemmqttor/environment
```

Prepare this file **before** the first service start if the configuration requires it. The service does
not inherit variables exported in your interactive shell. Changes to EnvironmentFile require a restart,
not just a reload; the wizard and `check` also need the configured variable in their own user environment.
Custom CA files must be readable by the service account and outside protected home directories.
No additional sensor permissions are granted automatically; unavailable temperature sensors stay unavailable.

After the configuration and any optional password environment/CA files are ready, enable boot startup
and start the service for the first time:

```sh
sudo systemctl enable --now rustsystemmqttor
sudo systemctl status rustsystemmqttor --no-pager
sudo journalctl -u rustsystemmqttor -n 50 --no-pager
```

## Configuration Changes And Updates

For a user service, edit as the same user and reload. The terminal build uses the wizard; a desktop
build may use `rustsystemmqttor settings` instead:

```sh
rustsystemmqttor setup
rustsystemmqttor check
systemctl --user reload rustsystemmqttor
```

For the system service, edit the original user-owned configuration, validate it, replace the protected
copy and reload. For a custom CA, first copy the **public CA certificate**, not a private key, to a location
readable by both the normal user and service. Assuming the supplied certificate is `~/Downloads/mqtt-ca.pem`:

```sh
sudo install -d -o root -g root -m 755 /usr/local/share/rustsystemmqttor
sudo install -o root -g root -m 644 "$HOME/Downloads/mqtt-ca.pem" /usr/local/share/rustsystemmqttor/ca.pem
```

Set the CA path to `/usr/local/share/rustsystemmqttor/ca.pem` in setup, enable TLS and use the broker's
TLS port. This does not add the certificate to the global OS trust store. Skip the CA installation when
the broker already uses a certificate trusted by the OS. Then install the changed configuration:

```sh
rustsystemmqttor setup
rustsystemmqttor check
user_config="${XDG_CONFIG_HOME:-$HOME/.config}/RustSystemMQTTor/config.toml"
sudo install -o root -g rustsystemmqttor -m 640 "$user_config" /etc/rustsystemmqttor/config.toml
sudo systemctl reload rustsystemmqttor
sudo journalctl -u rustsystemmqttor -n 50 --no-pager
```

When upgrading the executable, first build/package the new source version, then stop the active monitor,
repeat the matching installation block **without rerunning setup**, and start it again. Keep the installed
configuration, device ID and enabled state. For a user service, stop with
`systemctl --user stop rustsystemmqttor` and start with `systemctl --user start rustsystemmqttor`.
For the system service, use `sudo systemctl stop rustsystemmqttor` and
`sudo systemctl start rustsystemmqttor`, respectively. Quit/relaunch a desktop monitor.
Do not overwrite a running executable, and keep the installation path stable because the service stores it.
The source `target/` and staging directory under `~/.cache/rustsystemmqttor/` are build artifacts, not live
configuration. Do not delete the installed executable, `/etc/rustsystemmqttor`, or the user configuration
when cleaning build output.

## Validation

```sh
cargo test --locked
cargo test --locked --features desktop
cargo clippy --locked --all-targets --features desktop -- -D warnings
```

Linux CLI tests additionally exercise SIGHUP/SIGTERM. CI validates desktop/service files and tests
wizard Save/Cancel and password non-echo through a pseudo-terminal. The Linux desktop, tray-host behavior,
hardware sensors and Home Assistant must still be checked in the actual target environment.