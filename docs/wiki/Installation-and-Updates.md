Choose a version from [Releases]({{repo}}/releases). Get the installer and checksum list from that same release. These examples use [{{tag}}]({{repo}}/releases/tag/{{tag}}).

## Package chooser

| System | File ending | Best fit |
| --- | --- | --- |
| Windows x64 | `windows-x64-setup.exe` | Installed host service or viewer |
| Windows x64 | `windows-x64.zip` | Portable host, viewer and package builder |
| Linux x86-64 | `.deb` or `.rpm` | Separate host and viewer packages |
| Linux x86-64 | `.pkg.tar.zst` | Arch package |
| Linux x86-64 | `linux-x86_64.tar.gz` | Extracted desktop binaries and builder |
| Linux x86-64 | `.AppImage` | Standalone viewer |
| macOS | `macos-universal.dmg` | Universal apps and command-line tools |
{{android_row}}

See the [setup reference]({{repo}}/wiki/Setup-and-Controls) for platform-specific installation commands. The desktop package builder and the fleet command-line client are separate programs.

{{downloads}}

## Verify the file

Find the exact filename in the release's `SHA256SUMS.txt`. Compare all 64 hexadecimal characters against the local result. Case does not matter. A match confirms your copy matches the listed file. Also check the source of the checksum list.

**Windows** · Run in PowerShell from the download directory.

```powershell
Get-FileHash -Algorithm SHA256 .\DeskBolt-{{tag}}-windows-x64.zip
```

**Linux**

```sh
sha256sum DeskBolt-{{tag}}-linux-x86_64.tar.gz
```

**macOS**

```sh
shasum -a 256 DeskBolt-{{tag}}-macos-universal.dmg
```

If the values differ, stop. Check for a partial download, renamed file or mismatched version. Obtain a fresh copy before running it.

## Choose how the host runs

**Windows.** Extract the ZIP into a new folder before launching `deskbolt-server.exe` or `deskbolt-viewer.exe`. In the portable dashboard, review **Settings**, then choose **Start Sharing**. Double-click the tray icon to restore the dashboard. Right-click for **Settings**, **Disconnect All**, **Stop Sharing** and **Exit Host**. Closing the portable dashboard stops that host. The installed service has a separate lifecycle.

**Linux.** Use the signed-in desktop session when you need local approval prompts and panel controls. Approve the intended display if a screen-sharing prompt appears. Remote input needs the appropriate permissions for `/dev/uinput`. A background service and a desktop process cannot both listen on the same address and port.

**macOS.** Open the disk image and copy the apps you need. Grant **Screen Recording** for viewing and **Accessibility** for control. A system service and a signed-in menu bar host may read different settings. Check the [host directories]({{repo}}/wiki/Host-Settings-and-Access) before making changes.

## Upgrade with a recovery path

1. Note the current version, port and verified host fingerprint. Keep the previous installer and a protected backup of your settings.
2. Finish transfers, stop recordings and disconnect viewers. Make sure someone can reach the host locally.
3. Update the existing installation or extract the new version separately. Keep one listener active on the chosen port.
4. Repeat the [first connection check]({{repo}}/wiki/First-Connection) and test the functions your users need.
5. If the new version fails, record the symptom. Preserve newer data before returning to a known working installation.

**Related** · [Branded bundles]({{repo}}/wiki/Package-Builder) · [Release history]({{repo}}/wiki/Release-History)
