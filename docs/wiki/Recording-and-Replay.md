Use a local `.dbrec` file to review a session in the viewer. Use MP4 or WebM when a recipient needs a standard video of one display. Keep the original recording until you have checked the export.

## Before recording

- Get permission from participants and agree what will be retained.
- Hide unrelated windows and notifications. Check the selected host and displays.
- Decide whether voice and host playback should be active. Both can be included when active.
- Choose a private local destination with enough free space. Use a new filename, such as `training-display-01.dbrec`.

## Make a short test

1. Connect to the intended desktop and choose **Record Session**.
2. Enter a local path ending in `.dbrec`. Choose **Start Recording**.
3. Move a window or change a harmless document so you can see the recording advance. If audio matters, make a short sound and note when it occurred.
4. Choose **Stop Recording** before closing the session. Let the recording finish saving.
5. Open **Tools → Session Replay Player**, enter the saved recording path and choose **Open Recording**.

## Inspect the timeline

| Control | What to check |
| --- | --- |
| **Play** and **Pause** | Confirm the first visible desktop and the final action |
| Timeline | Seek before and after an event. The player uses the recording's frame index. |
| Display selector | Check which monitor contains the relevant event |
| **0.5×** | Review a short interaction slowly |
| **1×** | Check normal speed and audio timing |
| **2×** or **4×** | Locate the relevant interval in a long recording |

A different machine needs a compatible decoder for the video in the original file. If replay fails elsewhere, first test the original on the recording computer.

## Export a display

Choose the display in the player, select **Export MP4** or **Export WebM** and choose a new path with the corresponding extension. Select **Save**. Wait for the completion message before copying the result. **Cancel Export** stops the current export.

The export contains the selected display with mixed audio. Inspect a few seconds at the beginning, around the event and near the end. If the wrong monitor appears, select the other display in the original recording and export again. Treat the output as sensitive, even if it contains only a short support interaction.

**Related** · [Voice and playback]({{repo}}/wiki/Audio-and-Collaboration) · [Display selection]({{repo}}/wiki/Desktop-Workspace) · [Troubleshooting]({{repo}}/wiki/Troubleshooting)
