package com.framerust.mobile

import android.os.Handler
import android.os.HandlerThread
import android.service.wallpaper.WallpaperService
import android.view.MotionEvent
import android.view.SurfaceHolder

class FrameWallpaperService : WallpaperService() {

    override fun onCreateEngine(): Engine = FrameEngine()

    private inner class FrameEngine : Engine() {
        private var renderThread: HandlerThread? = null
        private var renderHandler: Handler? = null
        private var nativeHandle: Long = 0L
        private var isVisible = false

        // 30 FPS cap (~33 ms per frame) for mobile thermals and battery life.
        private val frameIntervalMs = 33L

        private val drawRunnable = object : Runnable {
            override fun run() {
                if (!isVisible || nativeHandle == 0L) return
                NativeBridge.nativeRenderFrame(nativeHandle)
                renderHandler?.postDelayed(this, frameIntervalMs)
            }
        }

        override fun onCreate(surfaceHolder: SurfaceHolder) {
            super.onCreate(surfaceHolder)
            setTouchEventsEnabled(true)
            val thread = HandlerThread("FrameRustRender").also { it.start() }
            renderThread = thread
            renderHandler = Handler(thread.looper)
        }

        override fun onSurfaceChanged(
            holder: SurfaceHolder,
            format: Int,
            width: Int,
            height: Int
        ) {
            super.onSurfaceChanged(holder, format, width, height)
            renderHandler?.post {
                if (nativeHandle == 0L) {
                    nativeHandle = NativeBridge.nativeCreate(holder.surface, width, height)
                } else {
                    NativeBridge.nativeResize(nativeHandle, width, height)
                }
                scheduleLoopIfVisible()
            }
        }

        override fun onVisibilityChanged(visible: Boolean) {
            isVisible = visible
            renderHandler?.post {
                if (visible) {
                    scheduleLoopIfVisible()
                } else {
                    renderHandler?.removeCallbacks(drawRunnable)
                }
            }
        }

        override fun onTouchEvent(event: MotionEvent) {
            if (event.action == MotionEvent.ACTION_MOVE || event.action == MotionEvent.ACTION_DOWN) {
                val x = event.x
                val y = event.y
                renderHandler?.post {
                    if (nativeHandle != 0L) {
                        NativeBridge.nativeTouch(nativeHandle, x, y)
                    }
                }
            }
            super.onTouchEvent(event)
        }

        override fun onSurfaceDestroyed(holder: SurfaceHolder) {
            isVisible = false
            renderHandler?.removeCallbacks(drawRunnable)
            val handle = nativeHandle
            nativeHandle = 0L
            if (handle != 0L) {
                renderHandler?.post {
                    NativeBridge.nativeDestroy(handle)
                }
            }
            super.onSurfaceDestroyed(holder)
        }

        override fun onDestroy() {
            isVisible = false
            renderHandler?.removeCallbacks(drawRunnable)
            val handle = nativeHandle
            nativeHandle = 0L
            if (handle != 0L) {
                renderHandler?.post {
                    NativeBridge.nativeDestroy(handle)
                }
            }
            renderThread?.quitSafely()
            renderThread = null
            renderHandler = null
            super.onDestroy()
        }

        private fun scheduleLoopIfVisible() {
            renderHandler?.removeCallbacks(drawRunnable)
            if (isVisible && nativeHandle != 0L) {
                renderHandler?.post(drawRunnable)
            }
        }
    }
}
