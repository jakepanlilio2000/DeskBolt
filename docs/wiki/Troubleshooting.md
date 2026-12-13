Start with the earliest step that fails. A reachable computer, an authenticated session, a live screen and permission to control that screen are four different checks. Change one thing at a time and repeat the same test.

## Installation or startup

| Symptom | First check | Next step |
| --- | --- | --- |
| Checksum differs | Match the full filename and release tag | Download a fresh copy from [Releases]({{repo}}/releases) |
| Android reports “app already exists” or −7 | Check the installed version, source and signing identity | Follow the [Android update checklist]({{repo}}/wiki/Android-Guide) before removing anything |
| Host reports the port is in use | Check for an installed service and a portable host running together | Keep the intended listener and confirm the port in the viewer |
| Settings appear to reset | Identify whether the service or signed-in desktop started the host | Check the [settings directory]({{repo}}/wiki/Host-Settings-and-Access) for that account |
| Tray icon is missing | Check whether the desktop supports a tray and the setting is enabled | Keep the portable dashboard open or minimize to the taskbar |

## Narrow down a connection failure

1. **Check the host first.** Confirm that sharing is active. Note the port shown by the running host.
2. **Test on the host computer.** If a viewer is available there, try `127.0.0.1` and the configured port. If this fails, check the listener and chosen address before investigating the wider network.
3. **Test from the intended device.** Enter the host's actual network address. If only the local check works, review the host's listening interface, approved network rules and source restrictions. Do not disable the firewall for a test.
4. **Separate transport from discovery.** Try a known address with a normal desktop connection. A missing discovery result does not mean the host is down.
5. **Check trust.** A certificate mismatch requires an independent check of the new fingerprint. Disconnect until the host owner confirms it.
6. **Check sign-in.** Confirm the intended account and whether a current one-time code or local approval is required. Stop repeated attempts if a lockout is reported.
7. **Check the mode.** A verified session can still be View Only. Review the host policy and who currently controls the desktop.

If the host is rebooting, leave the reconnect tab open. If it was asleep, use the [direct wake checklist]({{repo}}/wiki/Wake-and-Hardware-Health).

## Picture and input

| Symptom | What to try |
| --- | --- |
| An endless stack of smaller desktop images | You may be viewing the screen that contains your own viewer. Minimize it or check from another device. |
| Black picture immediately after blanking | Reverse the last display change and ask the local user to confirm the screen state |
| No picture after sign-in | Check the active desktop, capture consent, selected monitor and whether a display exists |
| Picture works but typing does not | Check Full Control, active controller, pane focus and operating-system input permissions |
| Text appears in the terminal instead of the desktop | Release held keys, click the desktop and test one character |
| The picture looks stretched | Switch to **Fit Window** or **1:1 Pixel** |
| Image freezes only during rapid motion | Use [Quality HUD]({{repo}}/wiki/Desktop-Workspace) to compare network time and decoding time |
| Touch moves the pointer somewhere unexpected | Check **Direct Touch** versus **Virtual Trackpad** on the [mobile toolbar]({{repo}}/wiki/Android-Guide) |

## Files, sound and recordings

- **Directory unavailable** · Check the account's permitted file roots, whether the directory still exists and the operating-system permissions of the host process.
- **Resume begins at zero** · Confirm the source is unchanged and the destination matches the interrupted copy. Missing, expired or mismatched checkpoint data can require a fresh copy.
- **Sync looks reversed** · Stop before running it. Read the selected source and target in [the sync mode table]({{repo}}/wiki/Clipboard-and-Files). Recheck both roots and exclusions, then rescan.
- **Quick Edit refuses a file** · Download the complete file. A partial response, binary content or invalid text cannot be edited safely in place.
- **Voice works but playback is silent** · Review **System Audio**, its independent mute and the host's playback permission. See [audio controls]({{repo}}/wiki/Audio-and-Collaboration).
- **Wrong screen in an export** · Open the original recording, select the intended display and export to a new filename. See [Recording and replay]({{repo}}/wiki/Recording-and-Replay).
- **A card shows a dash** · Check whether the viewer has a live session in the required mode. [Fleet Wall]({{repo}}/wiki/Fleet-and-Reports) distinguishes stale readings from zero usage.

## Report a reproducible issue

Use the [issue tracker]({{repo}}/issues) for a reproducible application problem. Copy this checklist and remove identifying details before posting.

```text
Host version and operating system
Viewer version and operating system
Package type and connection mode
Last known working version
Steps using sample data
Expected result
Actual result and exact error
Does the same check work locally?
Approximate time and time zone
```

Do not attach passwords, session codes, keys, address book databases or full configuration files. Check screenshots and transcripts for private information. If the issue concerns a sensitive security problem, keep its details out of public reports.
