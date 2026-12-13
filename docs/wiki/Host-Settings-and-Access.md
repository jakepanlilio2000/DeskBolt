Use this guide on the computer being shared. Keep a local way to reach it while changing access policy. For the connection sequence, see [First connection]({{repo}}/wiki/First-Connection).

## Check the active configuration

On Windows, open **Settings** from the portable dashboard or tray. When checking `config.toml` manually, first identify which account is running the host. A service can use different settings from a host started in your desktop session.

| Host environment | Default settings directory |
| --- | --- |
| Windows | `%ProgramData%\DeskBolt` |
| Linux desktop | `$XDG_CONFIG_HOME/deskbolt` if set to an absolute path, otherwise `$HOME/.config/deskbolt` |
| Linux system | `/etc/deskbolt` |
| macOS desktop | `$HOME/Library/Application Support/DeskBolt` |
| macOS system | `/Library/Application Support/DeskBolt` |
| Android | App-managed storage. Use the host screen. |

Before a manual edit, save a protected copy of the current file. Preserve unrelated settings, account entries and certificate files. Restart the intended host after editing and check the listening port and fingerprint. If the host rejects a change, restore the known working configuration locally.

## Decide who can do what

Several decisions apply to the same connection. The host checks network access, authentication, the requested mode and the permissions for each operation. Local confirmation may also apply. A saved viewer preference cannot grant a permission that the host denies.

| Named role | Maximum configured channels | Typical use |
| --- | --- | --- |
| `ReadOnly` | Desktop video | Observe a demonstration |
| `FileTransferOnly` | File transfer | Exchange files in approved folders |
| `Support` | Desktop video, input, files and communications | Attended desktop assistance |
| `Admin` | All named role channels, including system administration | Designated administrators |

For named accounts, each `[[users]]` entry has a unique `username` and a `role`. Accounts need a valid password hash or an associated public key. A configured `totp_secret` adds a time-based code. Keep account material private. Never put a plain password into `password_hash`.

- `allowed_channels` can narrow a role. A channel outside the role causes a configuration error.
- `file_roots` specifies existing directories for file operations. Omitted roots give non-admin roles no file roots. For an administrator, omitting the list leaves paths unrestricted by this account setting.
- Full Control needs both desktop video and input. View Only needs video. File Transfer needs the file channel and a usable directory.
- Single-controller mode limits who has the controls at a given time. See [control handoff]({{repo}}/wiki/Audio-and-Collaboration).

## Review defaults before sharing

These are initial values for a new desktop host. Existing installations can differ.

| Setting | Initial value | Effect |
| --- | --- | --- |
| `port` | `4899` | Desktop connection port |
| `confirm_connect` | `false` | Turn on to ask the local user about incoming connections |
| `confirm_timeout_secs` | `15` | Time allowed for the decision when confirmation is enabled |
| `confirm_default_allow` | `false` | An unanswered prompt defaults to denial |
| `force_view_only` | `false` | Can restrict desktop sessions to viewing |
| `single_controller_lock` | `false` | Can require handoff between controllers |
| `clipboard_max_bytes` | `2097152` | Initial clipboard limit of 2 MiB |
| `part_ttl_hours` | `24` | Retention window for partial uploads |
| `max_fps` | `60` | Host frame-rate ceiling |
| `mdns`, `quic` | `false` | Nearby discovery and the optional UDP transport are separate choices |

For an attended help desk, start with confirmation enabled and unanswered prompts denied. Review the feature permissions separately. In particular, system audio, display mode changes, screen blanking and local input locking start disabled. Leave unnecessary capabilities off.

## Validate a change

Test with a representative restricted account. Confirm that it can do its intended job and that a disallowed operation is unavailable. For files, check the approved folder and an unrelated folder using harmless test data. For local approval, let one prompt expire and confirm the expected result.

Keep configuration files, private keys, one-time codes and address book databases out of support tickets. Record the time, mode, version and exact error text instead.

**Related** · [Connection choices]({{repo}}/wiki/Address-Book-and-Connections) · [File access]({{repo}}/wiki/Clipboard-and-Files) · [Troubleshooting]({{repo}}/wiki/Troubleshooting)
