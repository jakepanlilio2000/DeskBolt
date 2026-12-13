Choose a layout according to what needs to stay visible. A **tab** represents a session. A **pane** places another view beside it. A separate **window** can move to another local display.

## Keep two views visible

1. Open the primary desktop. If you want an independent SSH or SFTP connection in the second pane, open it first from the address book.
2. Select **Layout** and choose **Side by side** for a wide screen or **Top and bottom** for a tall one.
3. Under **Second pane**, choose **Terminal**, **Live log**, **File Transfer**, another desktop or an open SSH or SFTP connection.
4. Drag the divider. Click inside the terminal before typing. Click the desktop again before sending input to it.
5. Choose **Close pane** or **Single** to return to one view.

For a desktop plus a changing log, open **File Transfer**, right-click the remote file and choose **Tail Live Log**. Then select **Layout → Live log** and enable **Follow**. For two desktops, choose **Switch to** on the secondary image to make it the working desktop.

## Detach and rejoin

- **Desktop tab** · Drag the tab away from the strip or choose **Open in window** through Ctrl+K. Use **Return to tabs** or close the separate window to rejoin.
- **SSH or SFTP pane** · Click or drag **Open in window**. **Return to workspace** or closing the separate window brings it back. **Disconnect** ends that connection.
- **Multiple host displays** · Choose a monitor to work on one screen, **All Screens** for a combined canvas or **Pop Out Displays** for separate monitor windows. These are displays belonging to one host.

Before typing, check which window has focus. If typing reaches the wrong pane, release any held modifiers, click the intended view and test one character in a harmless field.

## Choose a scale

| Control | Use it for | Trade-off |
| --- | --- | --- |
| **Fit Window** | Keeping the entire image visible | Small text on high-resolution hosts |
| **1:1 Pixel** | Reading text at native size | You may need to scroll |
| **Stretch** | Filling the available rectangle | Shapes can appear distorted |
| **Match Viewer Window Size** | Temporarily changing a permitted host display | The host's actual resolution can change for other users |

Try local scaling first. Resolution matching needs Full Control and the host's display-mode permission. It selects a supported host mode and restores the original after the session. Headless hosts still need a working graphical session or compatible virtual display provider.

## Read Quality HUD

Select **Quality HUD** or search for it with **Ctrl+K**. Watch a quiet desktop for a few seconds, then move a window. A quiet image can require few updates.

| Observation | Check next |
| --- | --- |
| High round-trip time with modest decode time | Compare the network path with a known good local session |
| Low round-trip time and rising decode time | Try one monitor and reduce the host's frame-rate limit |
| Drops during movement with rising bandwidth | Reduce quality or capture area and repeat the same motion |
| Text looks soft even when motion stops | Compare **1:1 Pixel** with the current scale |
| Pointer looks duplicated | Review **Cursor Sync** and whether the host capture already includes the cursor |

The codec badge shows the active path. A software or tile path can be normal when hardware acceleration is unavailable. Compare latency, frame rate and decode time together.

## Privacy controls

**Blank Remote Screen** and **Lock Remote Keyboard & Mouse** are separate, permission-controlled actions. Agree on a recovery plan with the host user before using either. Some desktops also capture a blanking overlay in the remote image. If the viewer goes black after a change, reverse that change and have the local user confirm the display state.

**Related** · [Files and clipboard]({{repo}}/wiki/Clipboard-and-Files) · [Sharing control]({{repo}}/wiki/Audio-and-Collaboration) · [Android gestures]({{repo}}/wiki/Android-Guide)
