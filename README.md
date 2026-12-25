# frame-rust Android PoC

Minimal Android live wallpaper skeleton for **aliumutidiz/frame-rust**, designed to build completely on **GitHub Actions** (no PC required).

## What this gives you

- **End-to-end Rust -> `wgpu` -> Android `WallpaperService` pipeline** (`libframe_android.so` for `arm64-v8a`).
- **30 FPS frame pacing & automatic visibility pause** so it stops drawing when an app covers the home screen or the display turns off.
- **One-tap live wallpaper picker** (`MainActivity`) that opens Android's live wallpaper preview directly.
- **GitHub Actions workflow** (`.github/workflows/build-android.yml`) that builds `app-debug.apk` and optionally runs a dry-run Android cross-compile check against `crates/pkg`, `crates/scene`, and `crates/render` from the upstream repo.

> **Note:** Out of the box, `crates/android-host/src/lib.rs` renders a smooth animated `wgpu` test frame (so the APK compiles and runs immediately before touching upstream internals). Once `check_core_crates` in Actions confirms which upstream crates build cleanly on `aarch64-linux-android`, you can plug `frame-pkg`, `frame-scene`, `frame-script`, and `frame-render` into `Renderer::new` and `Renderer::render`.

## Quick start (no PC needed)

1. Fork `https://github.com/aliumutidiz/frame-rust` on GitHub.
2. Upload/copy the folders from this zip into the root of your fork:
   - `.github/workflows/build-android.yml`
   - `crates/android-host/`
   - `android/`
3. Open your fork's **Actions** tab -> select **Build Android PoC APK** -> click **Run workflow**.
4. When it finishes, download the **`frame-rust-android-debug`** artifact (unzip to get `app-debug.apk`) and install it on your phone.
5. Open **Frame Rust PoC** -> tap **Set as Live Wallpaper** -> apply.

## Wiring upstream crates next

Run the workflow with **`check_core_crates = true`** to inspect which upstream crates compile for `aarch64-linux-android` without errors. Common mobile tweaks to check in the build log:
- Prefer **Vulkan** with an automatic **OpenGL ES 3** fallback (helpful on Mali GPUs like Mali-G57 MC2).
- Keep the default frame cap at **30 FPS** for battery and thermals.
- Replace desktop `libmpv` video playback with Android `MediaCodec` / `ExoPlayer` later (stick to H.264/HEVC MP4 if your device lacks AV1 hardware decode).
- Desktop-only features (`desktop-host`, Windows `.exe` wallpapers, Steam Workshop auto-sync) are intentionally skipped.

## License

Matches upstream `frame-rust`: **GPL-3.0-only**. Any public fork or APK you distribute must remain GPL-3.0.
