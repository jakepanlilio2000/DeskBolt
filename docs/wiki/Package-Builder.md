Build a branded archive for a device owner to review locally. An archive contains a logo, proposed settings, a setup page and checksums. You can also include an original desktop release package. The builder leaves that package unchanged.

## Locate the tool

| Download | Program |
| --- | --- |
| Windows x64 ZIP | `deskbolt-pkg-builder.exe` in the extracted folder |
| Linux x86-64 tarball | `deskbolt-pkg-builder` in the extracted directory |
| Universal macOS disk image | `bin/deskbolt-pkg-builder` |

Use [{{tag}}]({{repo}}/releases/tag/{{tag}}) or a release containing the builder. Check `--help` if you are unsure which utility you have.

## 1. Prepare a small settings template

Create an empty working folder. Copy in a self-contained SVG or PNG named `logo.svg` or `logo.png`. The logo limit is 4 MiB. PNG dimensions must not exceed 4,096 pixels per side. Choose a visible design with at least one nontransparent pixel.

Create `settings.toml` with these preferences.

```toml
max_fps = 45
capture_cursor = true
single_controller_lock = true
show_tray_icon = true
confirm_connect = true
confirm_default_allow = false
start_with_os = false
```

| Setting | Accepted value |
| --- | --- |
| `max_fps` | Integer from 15 to 120 |
| `capture_cursor`, `force_view_only`, `single_controller_lock` | `true` or `false` |
| `show_tray_icon`, `confirm_connect` | `true` only |
| `start_with_os`, `confirm_default_allow` | `false` only |
| `port` | Integer in the template. The command's `--port` determines the final value. |

The builder accepts a limited template. A full production configuration can include unsupported or confidential fields. Keep usernames, credentials, private keys and existing access policies out of the bundle.

## 2. Choose an archive format

From a folder containing the program, logo and template, use one example. Adjust the filename if you chose a PNG.

**Windows PowerShell**

```powershell
.\deskbolt-pkg-builder.exe --logo logo.svg --config settings.toml --port 4899 --out office.zip
```

**Linux or macOS**

```sh
./deskbolt-pkg-builder --logo logo.svg --config settings.toml --port 4899 --out office.tar.gz
```

Both formats use the same review process. Choose a nonzero port up to 65535 and a new output filename. An existing archive is protected against accidental replacement.

## 3. Optionally include the installer

Download an original desktop package and the checksum list from the same release. Preserve the original filename. Append `--package <path> --sha256 <digest>` to the chosen command, replacing both placeholders. Use the 64-character digest for that exact file. The maximum package size is 128 MiB.

The builder compares the package bytes with the supplied digest. A mismatch stops the build. Check the version, filename and download before retrying. Do not substitute a freshly calculated value for an independently published checksum.

## 4. Inspect the finished archive

Extract all files into one folder. Open **Setup.html** locally.

| File | What to inspect |
| --- | --- |
| `logo.png` | Correct organization and readable image |
| `config.toml` | Intended port, frame rate, confirmation and tray behavior |
| `README.txt` and `Setup.html` | Offline instructions and a preview of proposed settings |
| Original package, if included | Same filename and digest as the release |
| `SHA256SUMS.txt` | A checksum for each other file in the bundle |

The logo appears on the setup page. It does not replace the application icon. Review settings with the owner, preserve existing restrictions and configure authentication locally. Opening the page does not start installation or grant access.

**Related** · [Verify a release]({{repo}}/wiki/Installation-and-Updates) · [Host settings]({{repo}}/wiki/Host-Settings-and-Access) · [First connection]({{repo}}/wiki/First-Connection)
