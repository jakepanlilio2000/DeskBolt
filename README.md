<div align="center">

<img src="assets/icon.svg" alt="DeskBolt logo" width="96" />

# DeskBolt

Self-hosted remote desktop, file transfer, and system administration for Windows, Linux, macOS, and Android.

[![Release](https://img.shields.io/github/v/release/jakepanlilio2000/DeskBolt?include_prereleases)](https://github.com/jakepanlilio2000/DeskBolt/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/jakepanlilio2000/DeskBolt/version-and-release.yml)](https://github.com/jakepanlilio2000/DeskBolt/actions/workflows/version-and-release.yml)
[![License](https://img.shields.io/badge/license-MPL--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](Cargo.toml)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Android-lightgrey.svg)](#quick-start)

[Download DeskBolt](https://github.com/jakepanlilio2000/DeskBolt/releases) · [Wiki](https://github.com/jakepanlilio2000/DeskBolt/wiki) · [Changelog](CHANGELOG.md)

</div>

## Core Capabilities

- **Remote desktop.** Control a remote computer, view its screen, or open a file-only session. Use **Ctrl+K** for quick actions and **Layout** to split the workspace. Choose one display, stitch **All Screens** into one canvas, or open separate desktop windows with **Pop Out Displays**. Synchronize the clipboard over the same encrypted connection. Record desktop sessions locally for replay and share control between connected operators. Supported devices accelerate motion video and fall back to bundled codecs when needed. Open **Quality HUD** in the session toolbar to see latency, render rate, codec, bandwidth, decode time, and recent frame drops.
- **Terminal access.** Open an interactive host shell, connect to SSH and serial devices, reuse command snippets, and run a command on multiple saved hosts.
- **Files and logs.** Browse and transfer files, resume interrupted copies, compare directories with exclusion rules, review remote edits side by side, and follow live logs. Transfers use SHA-256 verification.
- **Network and system administration.** Discover nearby hosts, connect through your own relay or a saved jump host, forward TCP ports, and inspect remote processes and services. Use **Fleet Wall** to check a folder of saved desktops, or request a JSON snapshot with the command-line client.
- **Session communications.** Exchange text messages, send desktop alerts, and talk with echo cancellation and noise suppression. Use **System Audio** in the session toolbar to hear host playback with its own volume and mute controls.
- **Power and hardware control.** Restart or shut down an authorized host, wake a saved host on connect, check hardware health with Redfish REST, or use the BIOS console and network boot on compatible hardware.

## Quick Start

In a Full Control session, **Match Viewer Window Size** temporarily changes the selected host display to a supported mode and restores it after the session. **Blank Remote Screen** and **Lock Remote Keyboard & Mouse** are separate controls. Enable each action in Host Settings before using it. Headless capture requires a compatible virtual display provider or an existing graphical session that supports a virtual screen.


System audio is off by default. Enable **Allow System Audio Forwarding** in the host settings, then select **System Audio** in the Viewer toolbar. Set playback defaults under **Tools → Options → Audio & Chat**. Linux requires a compatible desktop audio service in the active session. On macOS 14.6 or later, grant system audio recording permission and select an output device without a microphone.

Install the **Host** on the computer you want to reach and the **Viewer** on the device you will use to connect. Set a host password, then add the host's IP address or DNS name in the viewer. Allow inbound TCP port **4899** on the host firewall if you use the default port.

The first connection shows the host certificate's SHA-256 fingerprint. Confirm it with the host administrator before accepting it. DeskBolt saves the approved fingerprint locally and alerts you if it changes.

### Fleet Wall and command-line access

Open an Address Book folder and choose **View > Fleet Wall**. Each desktop card shows its last reachability result and round-trip time when available. Connected desktop sessions supply a preview once a second. Visible Full Control sessions also request CPU, memory, and fixed-disk usage every five seconds. Dashes indicate unavailable or stale measurements. Select a card to return to Full Control or start the normal sign-in flow.

Build the command-line client with `cargo build --release -p deskbolt-cli --locked`. For remote requests, first save and verify a direct connection in the Viewer. Use a unique saved name or UUID. The client opens the same address book read-only. Set `DESKBOLT_PHONEBOOK` to select a different database.

Supply the password on standard input from a protected source. For a named password account, set `DESKBOLT_USER` and add the six-digit code on a second line when required. Close the input stream after the final line.

```text
deskbolt-cli inspect --json lab
deskbolt-cli snapshot --json lab
deskbolt-cli sync --mirror ./documents lab:/srv/documents
```

**Inspect** returns CPU model, architecture, core counts, uptime and current utilization. **Snapshot** includes processes, services and disks. Both require Full Control and system administration permission. **Sync** opens a file-only session and copies new and changed files into an existing remote directory. It overwrites changed files after verification and keeps remote-only files. It uses the default sync exclusions and can resume a matching partial copy.

### Playbook reports and package checks

Use `deskbolt-cli playbook plan.toml results.json --csv report.csv --html report.html` to check previously recorded outcomes. Choose new output filenames. The first host supplies the comparison text. A failed check skips the remaining steps for that host and returns a nonzero exit code after writing the reports.

A plan uses an ordered `steps` array in JSON or TOML. Each entry needs a unique `id` and a `kind`. Use `RunCommand` with `expect_exit`, `UploadFile` with a hexadecimal `sha256`, or `ServiceAction` with `state`. The client evaluates results offline. For example, save this as `plan.toml` and the corresponding observation as `results.json`.

```toml
[[steps]]
kind = "RunCommand"
id = "health"
expect_exit = 0
```

```json
[{"host":"lab","results":[{"id":"health","exit_code":0,"output":"Ready"}]}]
```

Match each result to its step in order with the same `id` and an observed `exit_code`, `sha256`, or `state`. Text `output` is optional.

Use `deskbolt-cli verify-update <binary> <manifest.json> <signature.hex> <public-key.hex>` for a local package check. Obtain the trusted key separately. The verifier checks the detached Ed25519 signature, byte count, and SHA-256 digest. Confirm the displayed version and target before installation. The command leaves installed services unchanged.

### Connection options

- **Nearby hosts** — Set `mdns = true` in the host's `config.toml`, restart it, and choose **Find nearby hosts** in Quick Connect. The list shows private IPv4 addresses and the host OS. Hover for the advertised fingerprint. Verify the actual fingerprint separately.
- **QUIC** — Set `quic = true` on the host, allow UDP on its configured port, and enter `quic://hostname` in Quick Connect. Ordinary hostnames still use TCP.
- **Jump host** — Choose a saved desktop connection or SSH bastion under **Jump host** in connection properties. Connect each intermediate tab first and leave it open. The host must permit tunnels. Each destination has its own certificate and sign-in.
- **Restart** — After a host accepts a restart, leave the tab open. The viewer retries with increasing delays. Select **Cancel** to stop or **Send wake packet** to use the wake settings, if configured.
- **Browser view** — Start `deskbolt-viewer --web-gateway 127.0.0.1:8443`, connect to the host, then select **Share in browser**. The read-only view runs on the same machine. Keep the generated URL private. Select **Stop sharing** or disconnect to end the stream.

### Attended Quick Support

For a self-hosted relay, set the same random `DESKBOLT_RELAY_KEY` of at least 32 characters on the relay, host, and viewer. Start `deskbolt-relay <bind-IP>:4900` on a reachable address. The default is loopback. Allow TCP and UDP on that port. The endpoints try direct QUIC and fall back to encrypted forwarding if UDP is unavailable. A host with source IP restrictions refuses relay support.

1. Set the host password and create a fresh random session code, such as 32 random hexadecimal characters. Share the code privately. Local users may be able to see command-line arguments.
2. Run `deskbolt-server --call-home <relay-address>:4900 --session-code <code>` on the host. The foreground `deskbolt-support` executable accepts the same options.
3. In **Quick Connect**, select **Quick Support**. Enter the relay address, port, code, and fingerprint displayed by the host. Connect and sign in. The local user must approve the session.

For a direct invitation, first obtain the host fingerprint from its foreground console. In **Quick Support** enter `viewer://<local-IP>`, the port, code and fingerprint. Start the viewer connection first. Run `deskbolt-server --call-home viewer://<viewer-IP>:4900 --session-code <code>` on the host, using the same port. The viewer accepts one connection on that interface for up to 90 seconds. This route requires an inbound connection to the viewer and no relay key.

### Saved-host wake and hardware health

In **Properties**, enable **Auto-Wake on Connect** for a saved desktop with a MAC address. Set the broadcast address and wait time for its local network. A direct connection tries the configured desktop port first. If the host is offline, the viewer sends one wake packet and retries until the deadline. Certificate checks and sign-in still apply.

For a separate hardware controller, choose **Redfish REST** in the hardware settings. Enable hardware access, enter the management address, TLS port and the controller’s independently verified SHA-256 certificate fingerprint. Choose **Hardware Health** from the connection menu to check up to eight systems and four linked chassis. Depending on the controller, you can see temperatures, fan speeds, voltages, current and power readings. The viewer checks up to 96 individual sensors per chassis in addition to the thermal and power summaries. The viewer keeps this fingerprint separate from the desktop certificate.

### Workspace shortcuts

- **Ctrl+K** finds saved hosts, tags in notes, snippets, tunnel presets and session actions. Use the arrow keys and Enter to choose. Snippets are copied for review. Search for **Quality HUD**, **Fit Window**, **1:1 Pixel**, **Stretch** or **Open in window** to adjust a session from the keyboard.
- In **Layout**, select **Side by side** or **Top and bottom**, then choose **Terminal**, **Live log**, **File Transfer** or another desktop. Open SSH and SFTP sessions also appear under **Second pane**. Click the terminal to focus it. Choose **Switch to** to work on the other desktop.
- Drag a tab away from the tab strip to open a separate window. Choose **Return to tabs** or close that window to rejoin the group. On desktop, click or drag **Open in window** in an SSH or SFTP pane to move it to another screen. Closing the separate window returns the pane to the workspace. **Disconnect** ends that session.
- In **Quick Edit**, use **Find** and **Replace** to edit UTF-8 text. Use **Previous** and **Next** to navigate matches. **Ctrl+S** aligns unchanged lines across both columns so you can spot additions and deletions. Hover over shortened lines to read them in full. Choose **Confirm upload** to save. Incomplete files stay read-only.

### Desktop session controls

- Select **Record Session**, choose a local .dbrec file, then select **Start Recording**. **Stop Recording** saves the indexed video and any active voice or system audio. Open the file in **Tools → Session Replay Player** to scrub the timeline, choose a display, change speed from ½× to 4×, or export that display with mixed audio as MP4 or WebM. Replay needs a compatible decoder for the video stored in the recording.
- Open **Annotate** to draw freehand marks, arrows, or rectangles, or use the fading laser pointer. **Clear Annotations** removes the marks. The host must allow desktop messages. On Linux, the overlay requires X11 or a desktop compositor that supports overlay surfaces.
- **Viewers** shows the connected operators and who has control. When the host allows only one controller, select **Request Control** and wait for that operator to select **Hand Off Control**. Host access rules still apply. Enable **Ghost Cursors** in **Viewers** to share your pointer position and see other participating operators' named pointers.
- **Cursor Sync** displays the host cursor over the remote desktop. Supported capture backends send its shape and position separately from the screen image.
- **Clipboard → Send Local Clipboard** sends text, PNG images, HTML, or a list of file paths. **Auto-sync clipboard** receives clipboard changes from the active full-control session. Set the size limit under **Options → Display & Input** or with `clipboard_max_bytes` in the host's `config.toml`.
- Drop local files on the remote desktop to upload them to the directory selected in **Files**, or to the host user's Desktop when no directory is selected. Transfer progress appears on the canvas.
- To resume an interrupted copy, reconnect and queue the same source and destination. DeskBolt verifies the retained bytes before resuming. Upload checkpoints are eligible for resume for 24 hours by default.
- In **Compare & Sync**, enter one exclusion rule per line and select **Scan folders**. Both folders use the same rules, such as `target/` to skip build directories and `*.tmp` to skip temporary files.
- **Type Clipboard** sends clipboard text as keystrokes in full-control sessions. The default shortcut is **Ctrl+Shift+V** and the default delay is **10 ms** per character. The shortcut and delay are configurable in **Options**. For firmware consoles and nested desktops, match the target keyboard layout to US scan codes. Unicode entry depends on the target application and input backend.

### Windows

Download the x64 setup executable and select the components you need. When installing the host, set a password during setup. The installer registers and starts the host service.

For a portable session, extract the Windows ZIP and open `deskbolt-server.exe`. Choose **Settings** to set a password and review the listening address and permissions. Choose **Start Sharing** to accept connections. The dashboard shows the listening address, viewer count and certificate fingerprint.

Choose **Minimize to Tray** to keep the host available. Double-click the tray icon to return, or right-click for **Settings**, **Disconnect All**, **Stop Sharing** and **Exit Host**. Closing the dashboard stops the portable host. If the tray is disabled or unavailable, minimize to the taskbar instead.

To run the host from a terminal, open PowerShell in the extracted directory.

```powershell
.\deskbolt-server.exe --set-password
.\deskbolt-server.exe --console
```

To configure a standalone installation as a service, run `.\deskbolt-server.exe --install` from an elevated PowerShell session. Use `.\deskbolt-server.exe --settings` to manage host preferences.

### Linux

Choose the x86-64 package for your distribution. Install the host and viewer packages you need.

| Distribution | Install command |
| --- | --- |
| Debian, Ubuntu, or Mint | `sudo apt install ./deskbolt-server_*.deb ./deskbolt-viewer_*.deb` |
| Fedora or RHEL | `sudo dnf install ./deskbolt-server-*.rpm ./deskbolt-viewer-*.rpm` |
| openSUSE | `sudo zypper install ./deskbolt-server-*.rpm ./deskbolt-viewer-*.rpm` |
| Arch Linux | `sudo pacman -U ./deskbolt-*.pkg.tar.zst` |

The portable archive contains both binaries in its top-level directory. The AppImage launches the viewer. Make it executable with `chmod +x` before opening it.

```bash
sudo deskbolt-server --set-password
sudo deskbolt-server --install
```

On Wayland, approve the screen-sharing prompt when DeskBolt requests access. For remote input, the host needs access to `/dev/uinput`.

To run the host in your signed-in desktop session, set its password and start it as your user with `deskbolt-server --set-password` and `deskbolt-server --console`. This uses per-user settings and enables desktop alerts, connection approval, and a panel menu on desktops with a compatible system tray. If a host service is already running, stop it or choose another port. Screen blanking needs a desktop that supports it. The blanking overlay can also appear in the remote view.

### macOS

Open the universal disk image and drag **DeskBolt Viewer** into Applications. If you want to host connections, copy `bin/deskbolt-server` from the image to `/usr/local/bin/`.

```bash
sudo /usr/local/bin/deskbolt-server --set-password
sudo /usr/local/bin/deskbolt-server --install
```

In **System Settings → Privacy & Security**, grant the host **Screen Recording** for viewing and **Accessibility** for remote control.

For the menu bar host, run `/usr/local/bin/deskbolt-server --set-password` and `/usr/local/bin/deskbolt-server --console` from your signed-in account. This uses per-user settings and allows local connection approval and desktop alerts. If a host service is already running, stop it or choose another port. To start the host at login, enable **Start host automatically with operating system** in Host Settings. macOS can require additional permission for power actions.

### Android

When an APK is available for your release, install it on a device with Android 8.0 or later, then open the viewer and add a host. Tap or drag with one finger to operate the pointer. Use a two-finger tap to right-click and a two-finger drag to scroll. In full control, switch between **Direct Touch** and **Virtual Trackpad**. In trackpad mode, slide to move, tap to click or tap twice and drag on the second touch. The floating bar has modifier and function keys. The toolbar also opens the virtual keyboard. With a physical keyboard, hold a key to repeat it. Switching away from the session releases held keys.

**Upgrading an older APK** — If the device reports a signing conflict, back up your saved connections and settings before uninstalling the old app. Uninstalling removes local app data. Install the signed APK from [Releases](https://github.com/jakepanlilio2000/DeskBolt/releases). Its signing certificate has SHA-256 fingerprint `A2:D1:38:44:8E:E2:ED:D8:ED:CE:71:78:2A:AC:4F:40:77:F4:17:AA:BD:F0:D8:9D:1B:7D:C1:C8:64:1A:58:94`.

To connect **to** Android, open **DeskBolt Host**. On a trusted private network, use the displayed IP and Android port (default `4899`). For USB or a network-isolated emulator, turn on **USB or emulator only** and [forward a PC port to the device](https://github.com/jakepanlilio2000/DeskBolt/wiki/Android-Guide#emulator-or-usb-connection). For example, forwarding PC port `14899` to Android port `4899` gives the viewer address `127.0.0.1:14899` on that PC.

Set a session password, tap **Start Sharing**, approve screen capture and wait for **Listening**. In the viewer, paste the address into **Quick Connect**, choose **View Only**, compare the SHA-256 fingerprint and use the same password. For **Full Control**, first enable DeskBolt in **Accessibility Settings** and turn on **Allow remote control**. The host can restrict the viewer IP on a private network, limit controllers, enable text and HTML clipboard sharing and set a frame rate cap. Stop sharing from the host screen or its notification.

## Developer Reference

### Workspace

| Crate | Responsibility |
| --- | --- |
| [`deskbolt-proto`](crates/deskbolt-proto) | Shared framing, authentication, and media codecs |
| [`deskbolt-server`](crates/deskbolt-server) | Host services, screen capture, input, and session handlers |
| [`deskbolt-viewer`](crates/deskbolt-viewer) | Viewer, address book, and administration tools |
| [`deskbolt-cli`](crates/deskbolt-cli) | Saved-host snapshots, file sync, playbook reports and package verification |
| [`deskbolt-pkg-builder`](crates/deskbolt-pkg-builder) | Prepare a logo and settings for manual installation |
| [`deskbolt-relay`](crates/deskbolt-relay) | Operator-authenticated pairing and encrypted forwarding |

The signed host manifest is a JSON object with `product` set to `deskbolt-server`, a semantic `version`, a `target` triple, a positive integer `size` in bytes and a hexadecimal `sha256`. The signed bytes are the ASCII prefix `DeskBolt host update v1`, one zero byte and the exact manifest file bytes. The signature and public key files contain 128 and 64 hexadecimal digits respectively.

### Wire Protocol

QUIC assigns one bidirectional stream to each channel. TCP uses a single TLS 1.3 stream. Both carry frames with a six-byte header. A big-endian 32-bit payload length is followed by one channel byte and one flags byte. Frame payloads are limited to 16 MiB and decompressed payloads to 32 MiB.

| Channel | Contents |
| --- | --- |
| `0x01` | Authentication, session and monitor controls, keepalives, Windows secure attention |
| `0x02` | Screen tiles, video, and cursor updates |
| `0x03` | Keyboard, pointer input, and Android device actions |
| `0x04` | Text, PNG, HTML, and file-list clipboard updates |
| `0x05` | File operations, directory synchronization, and log tailing |
| `0x06` | Host terminal and serial streams |
| `0x07` | Forward and reverse TCP tunnels |
| `0x08` | System, process, and service administration |
| `0x09` | Text chat, desktop alerts, voice, and system audio |
| `0x0A` | Host power actions |

### Custom settings archive

Create a small settings template containing preferences such as `max_fps = 30` and `capture_cursor = true`. Run the following command with an SVG or PNG logo.

```sh
deskbolt-pkg-builder --logo logo.svg --config settings.toml --port 4899 --out settings.tar.gz
```

The Windows ZIP and Linux tar.gz include the package builder. On macOS, look in the disk image’s `bin` directory. Use a new output filename ending in `.zip` or `.tar.gz`. Extract all files together and open **Setup.html** to view the organization logo, proposed host settings and installation instructions offline. The checksum list covers every other file in the bundle. Review the settings with the device owner, preserve any existing access policy and configure authentication locally. The builder rejects account material and requires connection confirmation. Install the app separately or include the original desktop package in the archive.

To include a package, add `--package <path> --sha256 <digest>` to the command. Keep its original release filename and copy its 64-character digest from the matching release checksum file. The builder checks the package, includes it unchanged and writes a checksum file alongside it. The package size limit is 128 MiB.

### Build from Source

Use the stable Rust toolchain and install CMake and NASM. On Linux, install the native development dependencies listed in the [Linux build job](.github/workflows/version-and-release.yml).

```bash
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --release --workspace --no-default-features --locked
```

For Android, use Java 17, Android SDK and build tools 35, NDK r27.2.12479018, and Gradle 8.11.1. Install `cargo-ndk` 4.1.2 and the `aarch64-linux-android` and `x86_64-linux-android` Rust targets. Provide `ANDROID_KEYSTORE_FILE`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD` in the build environment to create a signed APK in `android/app/build/outputs/apk/release/`.

```bash
cargo ndk --target arm64-v8a --target x86_64 --platform 26 \
  --link-libcxx-shared --output-dir android/app/src/main/jniLibs \
  build --release --no-default-features --locked -p deskbolt-viewer -p deskbolt-server
gradle -p android assembleRelease
```

## License

DeskBolt is licensed under the [Mozilla Public License 2.0](LICENSE). Copyright © StackSync Solutions.
