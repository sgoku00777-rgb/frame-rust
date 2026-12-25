package com.framerust.mobile

import android.app.WallpaperManager
import android.content.ComponentName
import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(48, 48, 48, 48)
        }

        val title = TextView(this).apply {
            text = "Frame Rust Android PoC"
            textSize = 22f
            gravity = Gravity.CENTER
        }

        val subtitle = TextView(this).apply {
            text = "Rust + wgpu live wallpaper host (30 FPS, auto-pause when hidden)"
            textSize = 14f
            gravity = Gravity.CENTER
            setPadding(0, 16, 0, 40)
        }

        val applyButton = Button(this).apply {
            text = "Set as Live Wallpaper"
            setOnClickListener { openWallpaperPicker() }
        }

        root.addView(title)
        root.addView(subtitle)
        root.addView(applyButton)
        setContentView(root)
    }

    private fun openWallpaperPicker() {
        val intent = Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER).apply {
            putExtra(
                WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT,
                ComponentName(this@MainActivity, FrameWallpaperService::class.java)
            )
        }
        startActivity(intent)
    }
}
