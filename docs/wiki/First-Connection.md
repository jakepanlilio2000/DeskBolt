**Goal** · Confirm that you can see the right computer, sign in and disconnect cleanly. Have someone at the host for the first connection.

The **Host** shares its screen. The **Viewer** opens it. One computer can run both for a local check.

## 1. Prepare the host

1. Choose a [desktop package]({{repo}}/wiki/Installation-and-Updates) or follow the [Android guide]({{repo}}/wiki/Android-Guide).
2. Set the host password. For attended use, enable connection confirmation and choose a default response of deny.
3. Start sharing. On portable Windows, choose **Start Sharing** and leave the dashboard open or use **Minimize to Tray**.
4. Note the port and the host's certificate fingerprint. The default port is **4899**. A listening address of `0.0.0.0` means the host is listening on available IPv4 interfaces. Use a real host address in the viewer.

## 2. Connect once

| Where the viewer runs | Address to enter | What this checks |
| --- | --- | --- |
| Same computer as the host | `127.0.0.1` | Local listener, identity and sign-in |
| Second device on the same network | Host's private address or DNS name | Network reachability as well as sign-in |
| Inside an emulator | Host address reachable from the guest | The emulator has its own loopback address |

Open **Quick Connect**, enter the address and port, select **View Only** and choose **Connect**. Start here to check the picture without sending keyboard or pointer input.

Seeing a repeating desktop when viewing your own computer is expected. Minimize the viewer or use another device to judge picture quality. A successful local connection alone cannot establish whether another device can reach the host.

## 3. Confirm identity

Compare the entire displayed SHA-256 fingerprint with the one read at the host, directly or through a trusted contact. Choose **Trust & Continue** only after they match. Supply the requested credentials and wait for approval if enabled.

If **Expected** and **Received** differ, choose **Disconnect**. Check for an address change, reinstallation or planned certificate replacement. Use **Replace Trusted Key** only after independently confirming the new fingerprint.

## 4. Check the result

- **View Only** should show a live desktop. Ask the host user to move a window.
- For an authorized input test, reconnect in **Full Control**, type a short line in an empty document and discard it.
- For a file test, use **File Transfer** with a disposable folder and one small file. Compare the contents on both sides.

Choose **Disconnect Active** or close the session tab. Check the viewer count on the host. On a portable host, use **Stop Sharing** when finished. Minimizing keeps sharing active.

**Next** · [Save a connection]({{repo}}/wiki/Address-Book-and-Connections) · [Review permissions]({{repo}}/wiki/Host-Settings-and-Access) · [Troubleshooting]({{repo}}/wiki/Troubleshooting)
