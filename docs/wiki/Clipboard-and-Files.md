Use the clipboard for small items, **File Transfer** for actual files, and **Compare & Sync** for groups of files. Confirm which host and directory are active before sending anything.

## Pick the right transfer method

| Need | Control | Check first |
| --- | --- | --- |
| Copy text, a PNG or HTML | **Clipboard → Send Local Clipboard** | The receiving app must accept that format |
| Receive changes automatically | **Auto-sync clipboard** | Keep the intended Full Control session active |
| Enter text where paste is unavailable | **Type Clipboard** | Check focus, keyboard layout and the text to be sent |
| Copy a local file | Drop it on the session canvas or use **Upload →** | Verify the destination directory |
| Save a remote file locally | **← Download** | Check the local folder and any overwrite prompt |

A clipboard file list contains paths. To put the bytes on the other computer, transfer the files. For shared or sensitive work, keep automatic clipboard receipt off unless you need it. Clipboard contents can change when you switch applications.

The initial host limit is 2 MiB. Review `clipboard_max_bytes` and the viewer limit in **Options → Display & Input**. Test a short plain-text line first. Images, markup and text can have different sizes even when they look similar.

**Type Clipboard** uses keystrokes in Full Control. Its default shortcut is **Ctrl+Shift+V**, with a 10 ms delay per character. Test with a short non-sensitive string. Increase the delay if characters go missing. Choose **Stop Typing** if focus changes. Keyboard layout and support for Unicode vary by target.

## Copy a file and resume an interruption

1. Open **File Transfer**. Navigate to both the local and remote folders. Check that the remote folder is within the account's approved roots.
2. Select a local file and choose **Upload →**, or select a remote file and choose **← Download**. Read the full destination before agreeing to overwrite.
3. For a quick upload, drop a local file over the active desktop. The selected remote folder takes priority. With no selection the viewer targets the remote user's Desktop. Check progress on the canvas.
4. After an interruption, reconnect and queue the same source and destination. Leave the partial file and its metadata together. A matching prefix can resume. A mismatch can require a fresh copy.
5. Refresh the destination and check the resulting file. The host's upload checkpoint lifetime defaults to 24 hours. Expired checkpoints may have been cleaned up.

## Compare directories before running sync

Open **Compare & Sync**, check both roots and set **Sync Mode**. Enter one exclusion per line. The supplied patterns cover common build folders and partial files.

```text
node_modules/
.git/
target/
*.tmp
*.part
*.part.meta
```

Choose **Scan folders**. Inspect the relative paths, sizes and change status before choosing **Run Sync**. Scan again after changing the source, destination or exclusions.

| Mode | How to interpret a difference |
| --- | --- |
| **Mirror Local → Remote** | Local wins for differing files, even when the remote copy is newer |
| **Mirror Remote → Local** | Remote wins for differing files, even when the local copy is newer |
| **Two-Way (Newest Wins)** | Copies files missing on one side and uses modification time to choose between changed copies |

The copy plan preserves destination-only files in a one-way sync. Two-way sync does not merge edits within a file. If clocks disagree or both sides contain valuable edits, keep separate copies and reconcile them first.

**Dry check with ordinary files** · In two disposable folders put `local.txt` only on the left, `remote.txt` only on the right and `ignore.tmp` on either side. Scan with the default exclusions. Confirm you see the two text files and no temporary file. Run the chosen direction and inspect the result before using the same mode on real data.

## Edit or follow a remote file

Right-click a remote file and choose **Quick Edit**. Check the UTF-8 and line-ending indicator. Use **Find**, **Previous**, **Next**, **Replace** or **Replace all**. Press **Ctrl+S** for a two-column review. Each side has its own line numbers. A gap can mark an addition or deletion. Hover over a shortened line to read it in full.

Choose **Back to editor** to revise or **Confirm upload** to write the change. Reopen the file to check it. If the file is incomplete, binary or invalid UTF-8, download a full copy before editing.

For a changing log, choose **Tail Live Log** and enable **Follow**. Use [a split pane]({{repo}}/wiki/Desktop-Workspace) to keep the log beside the desktop.

**Related** · [Access to folders]({{repo}}/wiki/Host-Settings-and-Access) · [Troubleshooting]({{repo}}/wiki/Troubleshooting)
