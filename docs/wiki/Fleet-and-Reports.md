Use **Fleet Wall** to see which saved desktops are reachable. Use the command-line client to inspect a verified host or turn previously collected observations into reports.

## Read a folder at a glance

Open an Address Book folder and select **View → Fleet Wall**. Choose a card to return to Full Control or begin the normal sign-in flow.

| Card element | Where it comes from | Why it might be missing |
| --- | --- | --- |
| Reachability and round-trip time | Latest reachability result | No recent response or the destination is unavailable |
| Thumbnail | A connected desktop, sampled about once a second | No active desktop image |
| CPU, memory and fixed-disk gauges | Visible Full Control sessions, requested about every five seconds | Session mode, permissions or stale data |

A dash represents unavailable or stale data. It does not mean zero usage. If a connected card is missing values, check the session mode and system administration permission before changing network settings.

## Choose a command

The client can be built from the [source tree]({{repo}}/tree/{{tag}}) with `cargo build --release -p deskbolt-cli --locked`. The desktop archive's `deskbolt-pkg-builder` has a different purpose.

| Command | What it does | Requires a saved host? |
| --- | --- | --- |
| `inspect --json` | Reports processor model, architecture, cores, uptime and utilization | Yes |
| `snapshot --json` | Includes processes, services and disks | Yes |
| `sync --mirror` | Copies new and changed local files to an existing remote folder | Yes |
| `playbook` | Evaluates previously captured results and writes reports | No |
| `verify-update` | Checks an existing binary and signed manifest locally | No |

For remote requests, first save a direct connection and verify its fingerprint in the viewer. Identify the host by a unique saved name or UUID. The client reads the address book without modifying it. `DESKBOLT_PHONEBOOK` selects an alternative database. Password input uses standard input. Keep secrets out of command arguments and reports. See [Setup and Controls]({{repo}}/wiki/Setup-and-Controls) for the input format.

## Run an offline report

This example uses two fictional observations. No connection is made and no service is changed. Save the following as `plan.toml`.

```toml
[[steps]]
id = "check"
kind = "RunCommand"
expect_exit = 0

[[steps]]
id = "status"
kind = "ServiceAction"
state = "running"
```

Save this second file as `results.json` in the same folder.

```json
[
  {"host":"desk-a","results":[
    {"id":"check","exit_code":0,"output":"Ready"},
    {"id":"status","state":"running"}
  ]},
  {"host":"desk-b","results":[
    {"id":"check","exit_code":0,"output":"Ready"},
    {"id":"status","state":"running"}
  ]}
]
```

Run the following with the client on your executable search path. Use new output filenames for each run.

```sh
deskbolt-cli playbook plan.toml results.json --csv report.csv --html report.html
```

Open `report.html` to compare results, or use `report.csv` for further review. Both checks should pass on both hosts. The first host supplies the baseline text for comparison.

**Try a failure** · Change only the second host's `exit_code` to `1`. Run again with fresh output names. The first step for `desk-b` fails, the second is skipped, the other host still passes and the client exits with a nonzero status after writing the reports.

The two rows for the second host should now look like this.

```csv
"desk-b","check","Fail","Ready",""
"desk-b","status","Skipped","",""
```

The word `Ready` is the recorded output. The failed exit-code assertion determines the verdict.

Keep step IDs unique and the results in plan order. A `RunCommand` matches `expect_exit` to `exit_code`. An `UploadFile` compares a 64-character hexadecimal `sha256`. A `ServiceAction` compares the exact `state` string. The plan limit is 256 steps and the input limit is 4,096 hosts.

## Verify an update separately

`deskbolt-cli verify-update <binary> <manifest.json> <signature.hex> <public-key.hex>` checks the detached signature, byte count and SHA-256 digest. Obtain the trusted public key independently. Confirm the reported version and platform before proceeding. This local check does not install or restart a host. A release checksum list alone cannot replace the signed manifest.

**Related** · [Folder and host properties]({{repo}}/wiki/Address-Book-and-Connections) · [File sync]({{repo}}/wiki/Clipboard-and-Files) · [Package builder]({{repo}}/wiki/Package-Builder)
