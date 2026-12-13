**Auto-Wake on Connect** asks a sleeping desktop to wake before a direct connection. **Hardware Health** reads a separate management controller. A desktop can be offline while its controller is still reachable.

## Configure a direct wake

1. Verify that the saved desktop connects normally while awake. Record the correct network adapter's individual MAC address.
2. Open **Properties → Wake-on-LAN**. Fill in **Target MAC Address** and enable **Auto-Wake on Connect**.
3. Confirm the **Broadcast address** with the network owner. The default is `255.255.255.255`. The viewer also accepts private IPv4 addresses ending in `.255`. Whether a particular address is appropriate depends on the network.
4. Set **Boot wait**. The default is 60 seconds and the available range is 5–300 seconds. Allow for the time until the host starts listening, not just the time until the display lights up.
5. Save and choose **Connect**.

The viewer tries the configured desktop port first. If that succeeds, no wake packet is sent. Otherwise it sends one direct wake packet, then retries until the deadline. Certificate verification and normal sign-in still apply. **Cancel** stops the wait. It cannot put a computer that has already woken back to sleep.

| Symptom | Check |
| --- | --- |
| Address rejected | Use an individual adapter address. An all-zero or multicast MAC is invalid. |
| No change in power state | Confirm wake support is enabled on the intended adapter and that the machines share a suitable network |
| Host wakes but connection times out | Check host startup, address, port and boot wait |
| Sign-in appears but fails | Wake has finished. Check the account and local approval. |

## Read controller health

Use a controller you are authorized to monitor. Obtain its management address and TLS certificate fingerprint independently from the desktop sign-in details.

1. Open **Properties → Out-of-Band Hardware** and enable **Out-of-Band Hardware Control**.
2. Select **Redfish REST**. Enter the controller's management address, TLS port and **SHA-256 fingerprint**. A blank management address falls back to the desktop host address. Check that this is intentional.
3. Supply the controller's approved read-only credentials and save. Open the host's connection menu and choose **Hardware Health**.
4. Compare the system IDs and chassis labels against the intended hardware. Close the window when finished to cancel outstanding requests.

The viewer verifies the controller independently of the desktop certificate. A changed management certificate needs its own verification. **WS-Management** is a separate protocol choice. The Redfish view reads status and sensors.

## Interpret the panel

| Reading | Meaning |
| --- | --- |
| Health and power state | Controller's reported state for each listed system |
| Processor and memory | Component health summaries when the controller supplies them |
| Temperature | Sensor reading in the displayed temperature unit |
| Fan | Rotational speed or a percentage. Compare values in the same unit. |
| Voltage, current, power | Values in V, A or W when reported |
| Warning or critical | The status supplied by the controller. Check its local management screen for details. |

The panel reads up to eight systems, four distinct linked chassis and 96 individual sensor links per chassis, alongside thermal and power summaries. Some controllers expose only a subset. A missing or timed-out reading does not establish that a component is healthy. Check controller access and available sensors before diagnosing missing hardware.

**Related** · [Host identity]({{repo}}/wiki/First-Connection) · [Fleet Wall]({{repo}}/wiki/Fleet-and-Reports) · [Troubleshooting]({{repo}}/wiki/Troubleshooting)
