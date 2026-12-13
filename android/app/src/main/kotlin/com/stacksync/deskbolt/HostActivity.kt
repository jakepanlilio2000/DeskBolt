package com.stacksync.deskbolt

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.widget.*
import androidx.core.widget.doAfterTextChanged

class HostActivity : Activity() {
    private val prefs by lazy { getSharedPreferences("host", MODE_PRIVATE) }
    private val navy = Color.rgb(18, 39, 68)
    private val muted = Color.rgb(68, 91, 119)
    private val blue = Color.rgb(9, 92, 195)
    private val pale = Color.rgb(230, 240, 253)
    private val red = Color.rgb(177, 39, 53)
    private val editable = mutableListOf<View>()
    private val rates = listOf(15, 30, 45, 60)
    private lateinit var status: TextView
    private lateinit var address: TextView
    private lateinit var details: TextView
    private lateinit var help: TextView
    private lateinit var access: TextView
    private lateinit var fingerprint: TextView
    private lateinit var copy: Button
    private lateinit var action: Button
    private lateinit var local: Switch
    private lateinit var control: Switch
    private lateinit var single: Switch
    private lateinit var clipboard: Switch
    private lateinit var port: EditText
    private lateinit var route: TextView
    private lateinit var pcPort: EditText
    private lateinit var viewer: EditText
    private lateinit var password: EditText
    private lateinit var fps: Spinner
    private var pending: HostOptions? = null
    private var lan: String? = null
    private var emulator = false
    private var endpoint = ""
    private var showingSession = false

    private fun dp(n: Int) = (n * resources.displayMetrics.density + 0.5f).toInt()
    private fun box(color: Int, radius: Int = 12) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radius).toFloat()
    }
    private fun panel(parent: LinearLayout, color: Int) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(16), dp(14), dp(16), dp(14))
        background = box(color)
        parent.addView(this, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
    }
    private fun LinearLayout.label(value: String, size: Int = 14, ink: Int = muted) =
        TextView(this@HostActivity).also {
            it.text = value
            it.textSize = size.toFloat()
            it.setTextColor(ink)
            if (size >= 17) it.setTypeface(null, Typeface.BOLD)
            it.setPadding(0, dp(3), 0, dp(5))
            addView(it)
        }

    private fun LinearLayout.button(title: String, click: () -> Unit) =
        Button(this@HostActivity).also {
            it.text = title
            it.isAllCaps = false
            it.setTextColor(blue)
            it.background = box(pale, 9)
            it.minHeight = dp(48)
            it.setOnClickListener { click() }
            addView(it, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        }

    private fun LinearLayout.toggle(title: String, checked: Boolean) =
        Switch(this@HostActivity).also {
            it.text = title
            it.textSize = 15f
            it.setTextColor(navy)
            it.minHeight = dp(48)
            it.isChecked = checked
            editable.add(it)
            addView(it)
        }

    private fun LinearLayout.field(title: String, value: String, type: Int = InputType.TYPE_CLASS_NUMBER) =
        EditText(this@HostActivity).also {
            it.hint = title
            it.isSingleLine = true
            it.isSaveEnabled = false
            it.inputType = type
            it.setText(value)
            it.setTextColor(navy)
            it.setHintTextColor(muted)
            it.textSize = 16f
            it.minHeight = dp(48)
            it.setPadding(dp(12), 0, dp(12), 0)
            it.background = box(Color.rgb(244, 248, 253), 8).apply { setStroke(dp(1), Color.rgb(183, 201, 221)) }
            editable.add(it)
            addView(it, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(6) })
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        lan = lanAddress()
        emulator = lan == "10.0.2.15" || Build.HARDWARE in listOf("goldfish", "ranchu")
        val current = Sharing.options
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(14), dp(14), dp(14), dp(20))
        }
        val scroll = ScrollView(this).apply {
            setBackgroundColor(Color.rgb(239, 244, 250))
            addView(root)
            if (Build.VERSION.SDK_INT >= 35) setOnApplyWindowInsetsListener { v, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
                insets
            }
        }
        val columns = LinearLayout(this).apply {
            orientation = if (resources.configuration.screenWidthDp >= 700) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
        }
        root.addView(columns)
        fun column() = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            if (columns.orientation == LinearLayout.HORIZONTAL) {
                columns.addView(this, LinearLayout.LayoutParams(0, -2, 1f).apply {
                    if (columns.childCount > 0) marginStart = dp(12)
                })
            } else columns.addView(this)
        }
        val left = column()
        val right = column()
        with(panel(left, navy)) {
            label("DeskBolt Host", 20, Color.WHITE).apply {
                val icon = getDrawable(R.drawable.deskbolt)
                icon?.setBounds(0, 0, dp(30), dp(30))
                setCompoundDrawables(icon, null, null, null)
                compoundDrawablePadding = dp(9)
                gravity = Gravity.CENTER_VERTICAL
            }
            status = label("", 15, Color.WHITE)
            label("VIEWER ADDRESS", 12, Color.rgb(154, 200, 255))
            address = label("", 23, Color.WHITE).apply { setTextIsSelectable(true) }
            details = label("", 14, pale)
            copy = button("Copy address") {
                getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("DeskBolt address", endpoint))
                if (Build.VERSION.SDK_INT < 33) Toast.makeText(this@HostActivity, "Address copied", Toast.LENGTH_SHORT).show()
            }
        }
        with(panel(left, Color.WHITE)) {
            label("Share this screen", 18, navy)
            password = field("Session password", "", InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD).apply {
                importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
            }
            help = label("")
            action = button("Start Sharing") {
                if (Sharing.options != null) {
                    Sharing.stopping = true
                    stopService(Intent(this@HostActivity, DeskBoltScreenShareService::class.java))
                    render()
                } else requestSharing()
            }.apply { setTextColor(Color.WHITE) }
            fingerprint = label("", 13).apply {
                typeface = Typeface.MONOSPACE
                setTextIsSelectable(true)
            }
        }
        with(panel(right, Color.WHITE)) {
            label("Connection", 18, navy)
            local = toggle("USB or emulator only", current?.local ?: prefs.getBoolean("local", emulator || lan == null))
            label("Android listening port  ·  1024–65535")
            port = field("Android port", (current?.port ?: prefs.getInt("port", 4899)).toString())
            route = label("")
            pcPort = field("Forwarded port on PC", (current?.pcPort ?: prefs.getInt("pcPort", 14899)).toString())
            viewer = field("Only allow viewer IP (optional)", current?.allowedViewer ?: prefs.getString("viewer", "").orEmpty(),
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD)
            button("Refresh network details") { lan = lanAddress(); render() }
        }
        with(panel(right, Color.WHITE)) {
            label("Access & performance", 18, navy)
            control = toggle("Allow remote control", current?.control ?: prefs.getBoolean("control", false))
            access = label("")
            button("Accessibility Settings") { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }
            single = toggle("One controller at a time", current?.singleController ?: prefs.getBoolean("single", true))
            clipboard = toggle("Share text and HTML clipboard", current?.clipboard ?: prefs.getBoolean("clipboard", false))
            label("Maximum frame rate")
            fps = Spinner(android.view.ContextThemeWrapper(this@HostActivity, android.R.style.Theme_Material_Light)).apply {
                adapter = ArrayAdapter(context, android.R.layout.simple_spinner_dropdown_item, rates.map { "$it fps" })
                setSelection(rates.indexOf(current?.fps ?: prefs.getInt("fps", 30)).coerceAtLeast(0))
                minimumHeight = dp(48)
            }
            editable.add(fps)
            addView(fps)
            editable.add(button("Save settings") {
                val options = readOptions() ?: return@button
                saveOptions(options)
                Sharing.message = ""
                Toast.makeText(this@HostActivity, "Settings saved", Toast.LENGTH_SHORT).show()
                render()
            })
            editable.add(button("Restore defaults") {
                prefs.edit().clear().apply()
                local.isChecked = emulator || lan == null
                port.setText("4899")
                pcPort.setText("14899")
                viewer.text.clear()
                control.isChecked = false
                single.isChecked = true
                clipboard.isChecked = false
                fps.setSelection(1)
                Sharing.message = ""
                render()
            })
        }
        local.setOnCheckedChangeListener { _, _ -> render() }
        control.setOnCheckedChangeListener { _, enabled ->
            if (!enabled) clipboard.isChecked = false
            render()
        }
        listOf(port, pcPort, viewer).forEach { it.doAfterTextChanged { render() } }
        setContentView(scroll)
    }

    private val tick = object : Runnable {
        override fun run() {
            val previous = lan
            lan = lanAddress()
            if (previous != lan || Sharing.options != null || showingSession) render()
            status.postDelayed(this, 1000)
        }
    }

    override fun onResume() {
        super.onResume()
        lan = lanAddress()
        render()
        tick.run()
    }

    override fun onPause() {
        status.removeCallbacks(tick)
        super.onPause()
    }

    private fun EditText.portNumber() = text.toString().toIntOrNull()?.takeIf { it in 1024..65535 }

    private fun render() {
        val active = Sharing.options
        showingSession = active != null
        val busy = active != null || pending != null
        val usb = local.isChecked
        val ip = active?.address ?: if (usb) LOOPBACK else lan
        val listen = port.portNumber()
        val remote = if (usb) pcPort.portNumber() else listen
        val ready = DeskBoltHostBridge.refreshClipboard != null
        val count = Sharing.viewers
        endpoint = active?.endpoint ?: if (ip != null && remote != null && listen != null) "$ip:$remote" else ""
        status.text = when {
            Sharing.stopping -> "Stopping…"
            pending != null -> "Waiting for your permission"
            active == null -> "Sharing off"
            count < 0 -> "Starting listener…"
            else -> "Listening  •  $count connected  •  " + DeskBoltHostBridge.captureWidth + " × " + DeskBoltHostBridge.captureHeight
        }
        address.text = endpoint.ifEmpty { if (ip == null) "No private network" else "Check ports" }
        details.text = (if (usb) "PC port forwarding required" else "Local network") +
            "\nDevice IP  " + (lan ?: "Unavailable") + "   •   TCP  " + (listen ?: "–")
        copy.isEnabled = endpoint.isNotEmpty()
        copy.alpha = if (copy.isEnabled) 1f else 0.5f
        route.text = if (usb) "Forwarded port on PC  ·  1024–65535" else "Viewer restriction  ·  Leave blank for any authenticated IP"
        pcPort.visibility = if (usb) View.VISIBLE else View.GONE
        viewer.visibility = if (usb) View.GONE else View.VISIBLE
        editable.forEach { it.isEnabled = !busy }
        single.isEnabled = !busy && control.isChecked
        clipboard.isEnabled = !busy && control.isChecked
        access.text = if (control.isChecked) {
            if (ready) "Control service connected. Clipboard sharing can include sensitive text."
            else "Enable DeskBolt in Accessibility Settings to accept input."
        } else "View Only. No control or clipboard access. Accessibility is optional."
        val mode = if (control.isChecked) "Full Control" else "View Only"
        val guide = if (usb) "On the PC, forward a local port to this device with an authorized Android bridge:\n" +
            "adb forward tcp:" + (remote ?: "…") + " tcp:" + (listen ?: "…") +
            "\nRepeat after reconnecting. The app cannot set up the PC port."
            else "Use the same trusted network on both devices." +
                if (emulator) " An emulator IP may be unreachable from the PC. Try USB or emulator only." else ""
        help.text = when {
            Sharing.message.isNotEmpty() -> Sharing.message
            active != null && !usb && lan != active.address -> "Network changed. Stop sharing and restart with the new address."
            else -> "$guide\n\n" + (if (active == null) "Set a password and approve screen capture. " else "Stop sharing to change settings. ") +
                "In Quick Connect, use the address above, $mode and the same password."
        }
        password.visibility = if (active == null) View.VISIBLE else View.GONE
        fingerprint.text = if (count >= 0) "Compare the SHA-256 fingerprint before trusting this device.\n" + Sharing.fingerprint else ""
        fingerprint.visibility = if (count >= 0) View.VISIBLE else View.GONE
        action.text = if (active == null) "Start Sharing" else "Stop Sharing"
        action.background = box(if (active == null) blue else red, 9)
        action.isEnabled = pending == null && !Sharing.stopping
    }

    private fun readOptions(): HostOptions? {
        fun invalid(message: String, field: EditText? = null): HostOptions? {
            problem(message, field)
            return null
        }
        Sharing.message = ""
        lan = lanAddress()
        val usb = local.isChecked
        val ip = if (usb) LOOPBACK else lan ?: return invalid("Join a private Wi-Fi or wired network, or select USB or emulator only.")
        val listen = port.portNumber() ?: return invalid("Enter an Android port from 1024 to 65535.", port)
        val remote = pcPort.portNumber() ?: if (usb) return invalid("Enter the forwarded PC port from 1024 to 65535.", pcPort) else 14899
        val peer = if (usb) "" else viewer.text.toString().trim()
        if (peer.isNotEmpty()) {
            val parts = peer.split('.')
            if (parts.size != 4 || parts.any {
                it.length !in 1..3 || it.any { c -> c !in '0'..'9' } ||
                    (it.length > 1 && it.startsWith("0")) || it.toInt() > 255
            }) return invalid("Enter a single viewer IPv4 address.", viewer)
        }
        return HostOptions(ip, listen, remote, peer, control.isChecked, single.isChecked,
            control.isChecked && clipboard.isChecked, rates[fps.selectedItemPosition])
    }

    @Suppress("DEPRECATION")
    private fun requestSharing() {
        val options = readOptions() ?: return
        if (control.isChecked && DeskBoltHostBridge.refreshClipboard == null)
            return problem("Enable DeskBolt in Accessibility Settings or turn off remote control.")
        if (password.text.isEmpty()) return problem("Enter a password for this session.", password)
        pending = options
        val manager = getSystemService(MediaProjectionManager::class.java)
        val intent = if (Build.VERSION.SDK_INT >= 34) {
            manager.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
        } else manager.createScreenCaptureIntent()
        render()
        startActivityForResult(intent, SHARE_SCREEN)
    }

    private fun problem(message: String, field: EditText? = null) {
        Sharing.message = message
        field?.requestFocus()
        field?.error = message
        Toast.makeText(this, message, Toast.LENGTH_SHORT).show()
        render()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) DeskBoltHostBridge.refreshClipboard?.invoke()
    }

    @Deprecated("Uses the platform's activity result callback.")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != SHARE_SCREEN) return
        val options = pending
        pending = null
        val secret = password.text.toString()
        password.text.clear()
        if (resultCode != RESULT_OK || data == null || options == null || secret.isEmpty())
            return problem("Screen sharing was not started.")
        if (!options.local && options.address != lanAddress()) return problem("Network changed. Check the new IP and start again.")
        saveOptions(options)
        Sharing.options = options
        try {
            startForegroundService(Intent(this, DeskBoltScreenShareService::class.java).apply {
                putExtra("resultCode", resultCode)
                putExtra("data", data)
                putExtra("password", secret)
            })
        } catch (_: RuntimeException) {
            Sharing.reset()
            problem("Could not start screen sharing. Reopen DeskBolt Host and try again.")
        }
        render()
    }

    private fun saveOptions(options: HostOptions) {
        prefs.edit().putBoolean("local", options.local).putInt("port", options.port)
            .putInt("pcPort", options.pcPort).putBoolean("control", options.control)
            .putBoolean("single", options.singleController).putBoolean("clipboard", options.clipboard)
            .putInt("fps", options.fps).apply {
                if (!options.local) putString("viewer", options.allowedViewer)
            }.apply()
    }

    companion object {
        private const val SHARE_SCREEN = 1
    }
}
