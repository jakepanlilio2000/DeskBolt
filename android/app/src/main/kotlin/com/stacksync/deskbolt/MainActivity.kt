package com.stacksync.deskbolt

import android.os.Bundle
import android.view.View
import android.view.WindowInsets
import com.google.androidgamesdk.GameActivity

class MainActivity : GameActivity() {
    private external fun nativeSetVideoCodecs(codecs: String)

    override fun onCreate(savedInstanceState: Bundle?) {
        nativeSetVideoCodecs(DeskBoltVideoCodecs.hardwareBuffers())
        super.onCreate(savedInstanceState)
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            val content = findViewById<View>(android.R.id.content)
            content.setOnApplyWindowInsetsListener { view, insets ->
                val edges = insets.getInsets(
                    WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
                )
                view.setPadding(edges.left, edges.top, edges.right, edges.bottom)
                insets
            }
            content.requestApplyInsets()
        }
    }

    companion object {
        init {
            System.loadLibrary("deskbolt_viewer_lib")
        }
    }
}
