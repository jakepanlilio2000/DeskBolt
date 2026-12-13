A session can carry text, microphone audio, computer playback and visual annotations. Start with only the channels needed for the task. Ask the other participants before sharing audio or recording.

## Choose how to communicate

| Control | Purpose | How to check it |
| --- | --- | --- |
| **Chat** | Exchange messages during a session | Send a short line and wait for a reply |
| **Message** | Display a title and message on the host desktop | Confirm someone is signed into a graphical desktop |
| **Voice** | Talk through a microphone and speakers | Check input and output devices at both ends |
| **System Audio** | Hear sound played by the host | Test a short sound at low volume with voice muted |
| **Annotate** | Point out something on the desktop | Start with a fading pointer or a temporary mark |

**Save Transcript** creates a local text copy of the chat. Store it where only the intended participants can read it. A chat transcript and a [session recording]({{repo}}/wiki/Recording-and-Replay) serve different purposes.

## Set up a call

1. Open **Tools → Options → Audio & Chat**. Select the microphone input and speaker output. Check the voice bitrate and the chat alert setting.
2. Open **Voice** in the session. Check the call status at both ends before diagnosing sound.
3. For a quiet test, enable **Push-to-Talk** and use **Hold to Talk**. Release it and check that the other participant no longer hears your microphone.
4. **Mute Microphone** affects your voice. **End Call** finishes the voice conversation.

If one person hears their own voice, lower the other side's speaker volume and move the microphone away from the speaker. Test voice by itself, then re-enable playback. Echo cancellation and noise suppression cannot correct an output device accidentally selected as an input.

## Hear host playback separately

The host must permit **Allow System Audio Forwarding**. Enable **System Audio** on the viewer toolbar and use its separate volume and **Mute** controls. For a repeatable default, review **Play when a desktop session connects** in Audio & Chat.

- On Linux, check that the signed-in desktop has a working audio service and an active output.
- On supported macOS systems, check system audio recording permission and the selected output.
- If voice works but desktop sound is absent, check the host playback device, host permission and viewer playback mute before changing the microphone.

## Share control deliberately

Open **Viewers** to see participant names and who controls the host. With a single controller, a second operator can observe while waiting.

1. Agree who should control the desktop.
2. The receiving operator chooses **Request Control**.
3. The current controller checks the displayed name and selects **Hand Off Control**.
4. Confirm the new controller in **Viewers** before typing. The host still applies account and feature restrictions.

**Ghost Cursors** lets participating operators share named pointer positions. A visible pointer does not grant control. Use **Annotate** for freehand marks, arrows, rectangles or a fading pointer. Select **Clear Annotations** when finished. The host must permit desktop messages. An overlay also depends on desktop support, particularly on Linux.

**Related** · [Host permissions]({{repo}}/wiki/Host-Settings-and-Access) · [Desktop workspace]({{repo}}/wiki/Desktop-Workspace) · [Recording and replay]({{repo}}/wiki/Recording-and-Replay)
