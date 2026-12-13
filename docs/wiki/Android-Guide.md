{{android_status}}

The Android app includes the viewer and host. It supports Android 8.0 or newer and includes `arm64-v8a` and `x86_64` libraries. Check the guest architecture when using an emulator. The desktop CPU alone does not identify the guest.

## Install or update

1. Choose a release that includes an APK. Get the APK and checksum list from that same release.
2. Verify the APK, then open it on the intended device or emulator instance.
3. Check that the app opens and that existing saved connections are still present before changing anything.

### Three different fingerprints

| Value | What it identifies |
| --- | --- |
| File SHA-256 | One exact APK download. It changes when the file changes. |
| Signing certificate SHA-256 | The identity signing the app. This matters for updates. |
| Host certificate SHA-256 | The computer you connect to. This is separate from app signing. |

{{android_digest}}

For comparison, the **historical v0.1.1-beta7 and v0.1.1-beta9** packages shared this signing certificate SHA-256. Verify the signer of a new build separately.

```text
A2:D1:38:44:8E:E2:ED:D8:ED:CE:71:78:2A:AC:4F:40:77:F4:17:AA:BD:F0:D8:9D:1B:7D:C1:C8:64:1A:58:94
```

### “App already exists” or error −7

A conflicting installation can have the same application ID, `com.stacksync.deskbolt`, with a different signing certificate. The dialog alone cannot establish which build is installed. Android checks [update compatibility](https://developer.android.com/google/play/app-updates), including signing identity and version.

- Confirm the emulator instance and the version and source of the installed app. Check whether the new package is older.
- Keep the existing app installed if you need its data. Try the signed APK on a spare device or fresh emulator instance first.
- For an in-place update, obtain a compatible signed build. If replacing an incompatible installation, **back up your saved connections and settings first**. Uninstalling removes local app data.
- Root access is unnecessary for a normal installation. Leave package signature checks enabled.

## Control a desktop

Connect in **Full Control**. Switch modes on the floating bar.

| Gesture | Direct Touch | Virtual Trackpad |
| --- | --- | --- |
| Tap | Click the touched location | Click at the pointer |
| Slide one finger | Drag directly | Move the pointer relative to its current position |
| Tap twice, hold and move | Begin a drag | Drag from the pointer position |
| Two-finger tap | Right-click | Right-click at the pointer |
| Two-finger drag | Scroll | Scroll |

Use **Ctrl**, **Alt**, **Win**, **Tab**, **Esc** or **F1–F12** for keys missing from the on-screen keyboard. **Virtual Keyboard** opens typing controls. If a physical key appears held, release it, switch away from the session and return. Test modifiers in an empty document.

## Share this device

1. Open **DeskBolt Host** on the device you want to share. The other launcher opens the viewer.
2. Choose a connection below. Use **Refresh network details** after changing networks. The address at the top is for the viewer. **Copy address** copies only the address and port.
3. Start with **Allow remote control** off. Set a strong session password, tap **Start Sharing** and approve screen capture in the system dialog. Wait for **Listening**. Keep the password private.
4. On the PC, use **Quick Connect** and paste the viewer address. With an older viewer, enter the host and port separately. Choose **View Only**, compare the entire SHA-256 fingerprint to the one displayed on the device, and use the session password. A matching ping alone cannot verify the host.
5. Check the number of connected viewers on Android. Choose **Stop Sharing** on the host or in its notification to disconnect everyone. Stop sharing before changing settings.

### Phone or tablet on the same network

Turn off **USB or emulator only**. The host listens on the private IPv4 address of its active wireless or wired network. For example, if **Viewer address** reads `192.168.1.42:4899`, use host `192.168.1.42` and TCP port `4899`. A guest network may isolate clients. If the address changes, stop sharing and restart with the new address.

### Emulator or USB connection

The guest address (often `10.0.2.15`) may be reachable only inside the emulator. Use **USB or emulator only** to listen on the device's loopback address. On the PC, use the [Android debugging bridge](https://developer.android.com/tools/adb) with an authorized device. For the example ports below, select Android port `4899` and PC port `14899`. The PC port setting describes your mapping. Changing it on Android cannot create a forward on your PC.

```text
adb devices
adb -s DEVICE_SERIAL forward --no-rebind tcp:14899 tcp:4899
adb -s DEVICE_SERIAL forward --list
```

Replace `DEVICE_SERIAL` with the intended device listed as authorized. Use `127.0.0.1:14899` in the viewer on **that PC**. If the port is in use, check the mapping or choose a different unused PC port on both sides. Recheck after reconnecting the device. Remove just this forward with `adb -s DEVICE_SERIAL forward --remove tcp:14899` when finished.

### Settings

| Setting | Effect |
| --- | --- |
| Android listening port | TCP port on the device, 1024–65535. The default is 4899. |
| Only allow viewer IP | On a private network, limit access to one viewer IPv4 address. Leave blank to keep the existing network policy. Password authentication still applies. |
| Allow remote control | Enable DeskBolt in **Accessibility Settings** first. Then choose **Full Control** in the viewer. Leave off for viewing without input. |
| One controller at a time | Limit input to one controller while other viewers watch. |
| Share text and HTML clipboard | Optional with control. Bring DeskBolt to the foreground when testing local clipboard changes. Copied text may be sensitive. |
| Maximum frame rate | Choose 15, 30, 45 or 60 fps. Lower values can reduce load and bandwidth. |
| Save settings | Save preferences without starting a session. Starting a session also saves these settings. |
| Restore defaults | Reset the connection and access preferences. The device certificate stays the same. |

Connection preferences are kept on the device. Enter a fresh password for each sharing session. A permitted controller can use **Device** navigation, drag, long-press and type in supported fields. Some apps restrict capture or input.

**Related** · [First connection]({{repo}}/wiki/First-Connection) · [Desktop workspace]({{repo}}/wiki/Desktop-Workspace)
