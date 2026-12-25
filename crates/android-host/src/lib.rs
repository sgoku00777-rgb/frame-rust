use std::collections::HashMap;
use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use jni::objects::{JClass, JObject};
use jni::sys::{jfloat, jint, jlong};
use jni::JNIEnv;
use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
};

struct WindowTarget {
    native_window: *mut ndk_sys::ANativeWindow,
    raw_window: RawWindowHandle,
    raw_display: RawDisplayHandle,
}

unsafe impl Send for WindowTarget {}
unsafe impl Sync for WindowTarget {}

impl raw_window_handle::HasWindowHandle for WindowTarget {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(self.raw_window) })
    }
}

impl raw_window_handle::HasDisplayHandle for WindowTarget {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(self.raw_display) })
    }
}

impl Drop for WindowTarget {
    fn drop(&mut self) {
        if !self.native_window.is_null() {
            unsafe { ndk_sys::ANativeWindow_release(self.native_window) };
        }
    }
}

struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    start_time: Instant,
    touch_x: f32,
    touch_y: f32,
    _target: Box<WindowTarget>,
}

impl Renderer {
    fn new(native_window: *mut ndk_sys::ANativeWindow, width: u32, height: u32) -> Result<Self, String> {
        let win_ptr = NonNull::new(native_window as *mut c_void)
            .ok_or_else(|| "ANativeWindow pointer was null".to_string())?;
        let raw_window = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(win_ptr));
        let raw_display = RawDisplayHandle::Android(AndroidDisplayHandle::new());

        let target = Box::new(WindowTarget {
            native_window,
            raw_window,
            raw_display,
        });

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });

        // SAFETY: `target` is kept alive inside `Renderer` and dropped after `surface`.
        let surface = unsafe {
            let target_ref: &WindowTarget = &*target;
            let raw = wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: target_ref.raw_display,
                raw_window_handle: target_ref.raw_window,
            };
            instance.create_surface_unsafe(raw)
        }
        .map_err(|e| format!("create_surface_unsafe failed: {e}"))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| "No suitable Vulkan/GLES adapter found".to_string())?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("frame-rust-android-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .map_err(|e| format!("request_device failed: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // TODO: Plug in frame-rust's `frame-pkg`, `frame-scene`, `frame-script`,
        // and `frame-render` pipeline here once `check_core_crates` passes in CI.

        Ok(Self {
            surface,
            device,
            queue,
            config,
            start_time: Instant::now(),
            touch_x: 0.5,
            touch_y: 0.5,
            _target: target,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    fn set_touch(&mut self, x: f32, y: f32) {
        let w = self.config.width.max(1) as f32;
        let h = self.config.height.max(1) as f32;
        self.touch_x = (x / w).clamp(0.0, 1.0);
        self.touch_y = (y / h).clamp(0.0, 1.0);
    }

    fn render_frame(&mut self) {
        let output = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(wgpu::SurfaceError::OutOfMemory) => {
                log::error!("wgpu SurfaceError::OutOfMemory");
                return;
            }
            Err(_) => return,
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Animated placeholder clear color that reacts gently to time and touch.
        let t = self.start_time.elapsed().as_secs_f64();
        let r = 0.08 + 0.14 * (t * 0.45).sin().abs() + 0.12 * self.touch_x as f64;
        let g = 0.10 + 0.12 * (t * 0.31 + 1.4).sin().abs() + 0.08 * self.touch_y as f64;
        let b = 0.18 + 0.22 * (t * 0.27 + 2.8).sin().abs();

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame-rust-android-encoder"),
            });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame-rust-android-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
        }

        self.queue.submit(Some(encoder.finish()));
        output.present();
    }
}

fn registry() -> &'static Mutex<HashMap<jlong, Renderer>> {
    static REG: OnceLock<Mutex<HashMap<jlong, Renderer>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(HashMap::new()))
}

fn next_id() -> jlong {
    use std::sync::atomic::{AtomicI64, Ordering};
    static COUNTER: AtomicI64 = AtomicI64::new(1);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

fn init_logger() {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("FrameRust"),
        );
    });
}

#[no_mangle]
pub extern "system" fn Java_com_framerust_mobile_NativeBridge_nativeCreate(
    mut env: JNIEnv,
    _class: JClass,
    surface: JObject,
    width: jint,
    height: jint,
) -> jlong {
    init_logger();
    let native_window = unsafe {
        ndk_sys::ANativeWindow_fromSurface(env.get_raw(), surface.as_raw())
    };
    if native_window.is_null() {
        log::error!("ANativeWindow_fromSurface returned null");
        return 0;
    }

    match Renderer::new(native_window, width.max(1) as u32, height.max(1) as u32) {
        Ok(renderer) => {
            let id = next_id();
            if let Ok(mut map) = registry().lock() {
                map.insert(id, renderer);
                log::info!("Created frame-rust Android renderer #{id} ({width}x{height})");
                id
            } else {
                0
            }
        }
        Err(err) => {
            log::error!("Renderer init failed: {err}");
            0
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_framerust_mobile_NativeBridge_nativeResize(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    width: jint,
    height: jint,
) {
    if let Ok(mut map) = registry().lock() {
        if let Some(renderer) = map.get_mut(&handle) {
            renderer.resize(width.max(1) as u32, height.max(1) as u32);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_framerust_mobile_NativeBridge_nativeTouch(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    x: jfloat,
    y: jfloat,
) {
    if let Ok(mut map) = registry().lock() {
        if let Some(renderer) = map.get_mut(&handle) {
            renderer.set_touch(x, y);
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_framerust_mobile_NativeBridge_nativeRenderFrame(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if let Ok(mut map) = registry().lock() {
        if let Some(renderer) = map.get_mut(&handle) {
            renderer.render_frame();
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_framerust_mobile_NativeBridge_nativeDestroy(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if let Ok(mut map) = registry().lock() {
        let removed = map.remove(&handle).is_some();
        if removed {
            log::info!("Destroyed frame-rust Android renderer #{handle}");
        }
    }
    let _ = NonZeroIsize::new(1);
}
