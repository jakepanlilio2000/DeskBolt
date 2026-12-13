Use **Quick Connect** to check a new destination. Save a host when you need a recognizable name, a default mode or per-host preferences.

## Organize a saved host

1. Choose **New Folder** for a site or team, then **New Host**. Use a distinct **Display Name** such as `Lab display 02`.
2. Enter **Host / IP**, the protocol and the configured port. Confirm the address with the host owner. Leave optional hardware information empty for a normal desktop.
3. Pick the **Default Session Mode** that fits the work. For observation, choose **View Only**. A file-only connection uses **File Transfer**.
4. Add useful search terms in **Notes**, such as `#training #floor2`. Keep credentials out of notes. Save the entry.
5. Select the host and choose **Connect**. Complete [identity verification]({{repo}}/wiki/First-Connection). If you later move the host, use **Properties** to review the address and trusted identity.

Use **F2** to rename a selected entry or **Alt+Enter** for its properties. **All Connections** helps find an entry when the current folder is too narrow.

## Pick a connection method

| Choice | When to choose it | What to check |
| --- | --- | --- |
| Direct desktop | You know the host name or address | The default connection uses TCP on the host's configured port |
| **Find nearby hosts** | An administrator has enabled local discovery | Nearby hosts advertise their address and operating system. Verify identity separately. |
| QUIC | Both sides support it and the network permits UDP | The host needs `quic` enabled. In Quick Connect, `quic://hostname` requests this transport. |
| **Quick Support** | Someone is present to approve an attended session | Confirm the invitation and host fingerprint with that person. Keep the invitation private. |
| **Open SSH Terminal** | You need an authorized shell rather than the desktop | Verify the destination and account for the selected protocol |
| **Open SFTP Browser** | You need file access using an existing SFTP account | Its directory permissions come from that account |

**Live Ping** is a reachability hint. A response does not prove that sign-in, desktop capture or file access will succeed. If a host does not appear under nearby hosts, try its known address before changing discovery settings.

## Find actions without leaving the keyboard

Press **Ctrl+K**, type a few letters in order, then use the arrow keys and **Enter**. A continuous match generally ranks ahead of letters spread across a label.

| Search for | Choose the result to… |
| --- | --- |
| A saved name, address or tag | Start the corresponding connection |
| A session title | Switch to that desktop |
| `window` or `tabs` | Detach or return a desktop |
| `quality` or `latency` | Show or hide **Quality HUD** |
| `fit`, `1:1` or `stretch` | Change scale for the named desktop |
| A snippet name or category | Copy the text for review |
| A saved tunnel preset | Open the host's preset settings for review |
| `options` | Open viewer preferences |

Read the action and host name before pressing Enter. A **Connect** result can start a new session. **Switch to** brings an existing session back into view. Snippets are copied for review. Preset search opens properties and does not start a connection by itself.

## When the host restarts

Leave the tab open after an accepted restart. DeskBolt waits between attempts and retries. Choose **Cancel** to stop waiting. If available, **Send wake packet** uses the configured wake information. A host that needs someone to sign in locally may not return until that happens.

**Next** · [Desktop workspace]({{repo}}/wiki/Desktop-Workspace) · [Wake and hardware health]({{repo}}/wiki/Wake-and-Hardware-Health) · [Fleet reports]({{repo}}/wiki/Fleet-and-Reports)
