package com.stacksync.deskbolt

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import org.json.JSONObject
import java.net.Inet4Address

internal const val LOOPBACK = "127.0.0.1"

internal fun Context.lanAddress(): String? {
    val manager = getSystemService(ConnectivityManager::class.java)
    val network = manager.activeNetwork ?: return null
    val capabilities = manager.getNetworkCapabilities(network) ?: return null
    if (!capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
        !capabilities.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) return null
    return manager.getLinkProperties(network)?.linkAddresses
        ?.map { it.address }?.firstOrNull { it is Inet4Address && it.isSiteLocalAddress }?.hostAddress
}

internal data class HostOptions(
    val address: String,
    val port: Int,
    val pcPort: Int,
    val allowedViewer: String,
    val control: Boolean,
    val singleController: Boolean,
    val clipboard: Boolean,
    val fps: Int
) {
    val local get() = address == LOOPBACK
    val endpoint get() = "$address:" + if (local) pcPort else port

    fun encode() = JSONObject().apply {
        put("address", address)
        put("port", port)
        put("allowed_viewer", allowedViewer.takeIf { !local && it.isNotEmpty() })
        put("control", control)
        put("single_controller", singleController)
        put("clipboard", control && clipboard)
        put("max_fps", fps)
    }.toString()
}

// The activity and foreground service share the same process and main thread.
// Keep session details out of saved settings and intents from other applications.
internal object Sharing {
    var options: HostOptions? = null
    var fingerprint = ""
    var viewers = -1
    var message = ""
    var stopping = false

    fun reset() {
        options = null
        fingerprint = ""
        viewers = -1
        stopping = false
    }
}
