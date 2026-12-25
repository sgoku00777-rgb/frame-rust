package com.framerust.mobile

import android.view.Surface

object NativeBridge {
    init {
        System.loadLibrary("frame_android")
    }

    external fun nativeCreate(surface: Surface, width: Int, height: Int): Long
    external fun nativeResize(handle: Long, width: Int, height: Int)
    external fun nativeTouch(handle: Long, x: Float, y: Float)
    external fun nativeRenderFrame(handle: Long)
    external fun nativeDestroy(handle: Long)
}
