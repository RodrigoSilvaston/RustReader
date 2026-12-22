
#![cfg(windows)]

use eframe::egui;
use eframe::epaint::{self, Color32, ImageData, Primitive, TextureId, Vertex};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    GetDC, ReleaseDC, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Icon, Window, WindowAttributes, WindowId};

pub struct SoftWindowConfig {
    pub title: String,
    pub inner_size: [f32; 2],
    pub min_inner_size: Option<[f32; 2]>,
    pub max_inner_size: Option<[f32; 2]>,
    pub resizable: bool,
    pub visible: bool,
    pub icon_rgba: Option<(u32, u32, Vec<u8>)>,
}

struct Texture {
    w: usize,
    h: usize,
    pixels: Vec<[u8; 4]>,
}

impl Texture {
    fn from_image_data(data: &ImageData) -> Self {
        match data {
            ImageData::Color(img) => {
                let pixels = img
                    .pixels
                    .iter()
                    .map(|c| [c.r(), c.g(), c.b(), c.a()])
                    .collect();
                Self {
                    w: img.size[0],
                    h: img.size[1],
                    pixels,
                }
            }
            ImageData::Font(img) => {
                let pixels = img
                    .srgba_pixels(None)
                    .map(|c| [c.r(), c.g(), c.b(), c.a()])
                    .collect();
                Self {
                    w: img.size[0],
                    h: img.size[1],
                    pixels,
                }
            }
        }
    }

    fn patch(&mut self, pos: [usize; 2], data: &ImageData) {
        let sub = Self::from_image_data(data);
        for sy in 0..sub.h {
            let dy = pos[1] + sy;
            if dy >= self.h {
                break;
            }
            for sx in 0..sub.w {
                let dx = pos[0] + sx;
                if dx >= self.w {
                    break;
                }
                self.pixels[dy * self.w + dx] = sub.pixels[sy * sub.w + sx];
            }
        }
    }

    #[inline(always)]
    fn sample_bilinear(&self, u: f32, v: f32) -> [u8; 4] {
        if self.w == 0 || self.h == 0 {
            return [255, 255, 255, 255];
        }
        let u = u.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let fx = (u * self.w as f32 - 0.5).clamp(0.0, (self.w - 1) as f32);
        let fy = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let x0 = fx as usize;
        let y0 = fy as usize;
        let x1 = (x0 + 1).min(self.w - 1);
        let y1 = (y0 + 1).min(self.h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;

        if tx == 0.0 && ty == 0.0 {
            return self.pixels[y0 * self.w + x0];
        }

        let p00 = self.pixels[y0 * self.w + x0];
        let p10 = self.pixels[y0 * self.w + x1];
        let p01 = self.pixels[y1 * self.w + x0];
        let p11 = self.pixels[y1 * self.w + x1];

        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;

        [
            (p00[0] as f32 * w00 + p10[0] as f32 * w10 + p01[0] as f32 * w01 + p11[0] as f32 * w11)
                as u8,
            (p00[1] as f32 * w00 + p10[1] as f32 * w10 + p01[1] as f32 * w01 + p11[1] as f32 * w11)
                as u8,
            (p00[2] as f32 * w00 + p10[2] as f32 * w10 + p01[2] as f32 * w01 + p11[2] as f32 * w11)
                as u8,
            (p00[3] as f32 * w00 + p10[3] as f32 * w10 + p01[3] as f32 * w01 + p11[3] as f32 * w11)
                as u8,
        ]
    }
}

struct SoftFramebuffer {
    w: usize,
    h: usize,
    bgra: Vec<u32>,
}

impl SoftFramebuffer {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            bgra: vec![0x0012_1216; w.saturating_mul(h)],
        }
    }

    fn resize(&mut self, w: usize, h: usize) {
        if self.w != w || self.h != h {
            self.w = w;
            self.h = h;
            self.bgra.resize(w.saturating_mul(h), 0x0012_1216);
        }
    }

    fn clear(&mut self, bg: Color32) {
        let px = ((bg.r() as u32) << 16) | ((bg.g() as u32) << 8) | (bg.b() as u32);
        self.bgra.fill(px);
    }

    #[inline(always)]
    fn blend_pixel(&mut self, x: usize, y: usize, src: [u8; 4]) {
        let sa = src[3];
        if sa == 0 {
            return;
        }
        let idx = y * self.w + x;
        if sa == 255 {
            self.bgra[idx] = ((src[0] as u32) << 16) | ((src[1] as u32) << 8) | (src[2] as u32);
            return;
        }
        let dst = self.bgra[idx];
        let dr = ((dst >> 16) & 0xFF) as u32;
        let dg = ((dst >> 8) & 0xFF) as u32;
        let db = (dst & 0xFF) as u32;
        let inv_a = (255 - sa) as u32;
        let r = (src[0] as u32 + ((dr * inv_a + 127) / 255)).min(255);
        let g = (src[1] as u32 + ((dg * inv_a + 127) / 255)).min(255);
        let b = (src[2] as u32 + ((db * inv_a + 127) / 255)).min(255);
        self.bgra[idx] = (r << 16) | (g << 8) | b;
    }

    fn rasterize_mesh(
        &mut self,
        mesh: &epaint::Mesh,
        clip: egui::Rect,
        ppp: f32,
        textures: &HashMap<TextureId, Texture>,
    ) {
        if self.w == 0 || self.h == 0 {
            return;
        }
        let clip_x0 = (clip.min.x * ppp).floor().max(0.0) as i32;
        let clip_y0 = (clip.min.y * ppp).floor().max(0.0) as i32;
        let clip_x1 = (clip.max.x * ppp).ceil().min(self.w as f32) as i32;
        let clip_y1 = (clip.max.y * ppp).ceil().min(self.h as f32) as i32;
        if clip_x0 >= clip_x1 || clip_y0 >= clip_y1 {
            return;
        }

        let tex = textures.get(&mesh.texture_id);
        let is_untextured_hint = |v0: &Vertex, v1: &Vertex, v2: &Vertex| {
            v0.uv.x == 0.0
                && v0.uv.y == 0.0
                && v1.uv.x == 0.0
                && v1.uv.y == 0.0
                && v2.uv.x == 0.0
                && v2.uv.y == 0.0
        };

        for tri in mesh.indices.chunks_exact(3) {
            let v0 = &mesh.vertices[tri[0] as usize];
            let v1 = &mesh.vertices[tri[1] as usize];
            let v2 = &mesh.vertices[tri[2] as usize];

            let x0 = v0.pos.x * ppp;
            let y0 = v0.pos.y * ppp;
            let x1 = v1.pos.x * ppp;
            let y1 = v1.pos.y * ppp;
            let x2 = v2.pos.x * ppp;
            let y2 = v2.pos.y * ppp;

            let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
            if area.abs() < 1e-4 {
                continue;
            }
            let inv_area = 1.0 / area;

            let min_x = x0.min(x1).min(x2).floor().max(clip_x0 as f32) as i32;
            let max_x = (x0.max(x1).max(x2).ceil() as i32).min(clip_x1 - 1);
            let min_y = y0.min(y1).min(y2).floor().max(clip_y0 as f32) as i32;
            let max_y = (y0.max(y1).max(y2).ceil() as i32).min(clip_y1 - 1);
            if min_x > max_x || min_y > max_y {
                continue;
            }

            let same_color = v0.color == v1.color && v1.color == v2.color;
            let solid_white_uv = is_untextured_hint(v0, v1, v2);
            let white_texel = tex.map(|t| t.sample_bilinear(0.0, 0.0)).unwrap_or([255; 4]);

            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = ((x1 - fx) * (y2 - fy) - (y1 - fy) * (x2 - fx)) * inv_area;
                    let w1 = ((x2 - fx) * (y0 - fy) - (y2 - fy) * (x0 - fx)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                        continue;
                    }
                    let w0 = w0.clamp(0.0, 1.0);
                    let w1 = w1.clamp(0.0, 1.0);
                    let w2 = (1.0 - w0 - w1).clamp(0.0, 1.0);

                    let vc = if same_color {
                        [v0.color.r(), v0.color.g(), v0.color.b(), v0.color.a()]
                    } else {
                        [
                            (v0.color.r() as f32 * w0
                                + v1.color.r() as f32 * w1
                                + v2.color.r() as f32 * w2) as u8,
                            (v0.color.g() as f32 * w0
                                + v1.color.g() as f32 * w1
                                + v2.color.g() as f32 * w2) as u8,
                            (v0.color.b() as f32 * w0
                                + v1.color.b() as f32 * w1
                                + v2.color.b() as f32 * w2) as u8,
                            (v0.color.a() as f32 * w0
                                + v1.color.a() as f32 * w1
                                + v2.color.a() as f32 * w2) as u8,
                        ]
                    };

                    let tc = if solid_white_uv {
                        white_texel
                    } else if let Some(t) = tex {
                        let u = v0.uv.x * w0 + v1.uv.x * w1 + v2.uv.x * w2;
                        let v = v0.uv.y * w0 + v1.uv.y * w1 + v2.uv.y * w2;
                        t.sample_bilinear(u, v)
                    } else {
                        [255, 255, 255, 255]
                    };

                    let src = [
                        ((vc[0] as u16 * tc[0] as u16 + 127) / 255) as u8,
                        ((vc[1] as u16 * tc[1] as u16 + 127) / 255) as u8,
                        ((vc[2] as u16 * tc[2] as u16 + 127) / 255) as u8,
                        ((vc[3] as u16 * tc[3] as u16 + 127) / 255) as u8,
                    ];
                    self.blend_pixel(px as usize, py as usize, src);
                }
            }
        }
    }

    fn present_to_hwnd(&self, hwnd: HWND) {
        if hwnd.is_null() || self.w == 0 || self.h == 0 {
            return;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: self.w as i32,
                biHeight: -(self.h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [Default::default()],
        };
        unsafe {
            let hdc = GetDC(hwnd);
            if !hdc.is_null() {
                SetDIBitsToDevice(
                    hdc,
                    0,
                    0,
                    self.w as u32,
                    self.h as u32,
                    0,
                    0,
                    0,
                    self.h as u32,
                    self.bgra.as_ptr().cast(),
                    &bmi,
                    DIB_RGB_COLORS,
                );
                ReleaseDC(hwnd, hdc);
            }
        }
    }
}

struct SoftRunner<A> {
    config: SoftWindowConfig,
    init_fn: Option<Box<dyn FnOnce(&egui::Context, isize) -> A>>,
    update_fn: Box<dyn FnMut(&mut A, &egui::Context)>,
    app: Option<A>,
    ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    window: Option<Arc<Window>>,
    hwnd: HWND,
    fb: SoftFramebuffer,
    textures: HashMap<TextureId, Texture>,
    next_repaint: Option<Instant>,
    close_requested_this_frame: bool,
}

impl<A> ApplicationHandler<Duration> for SoftRunner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = WindowAttributes::default()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(
                self.config.inner_size[0] as f64,
                self.config.inner_size[1] as f64,
            ))
            .with_resizable(self.config.resizable)
            .with_visible(self.config.visible);

        if let Some(min) = self.config.min_inner_size {
            attrs = attrs.with_min_inner_size(LogicalSize::new(min[0] as f64, min[1] as f64));
        }
        if let Some(max) = self.config.max_inner_size {
            attrs = attrs.with_max_inner_size(LogicalSize::new(max[0] as f64, max[1] as f64));
        }
        if let Some((w, h, rgba)) = &self.config.icon_rgba {
            if let Ok(icon) = Icon::from_rgba(rgba.clone(), *w, *h) {
                attrs = attrs.with_window_icon(Some(icon));
            }
        }

        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(err) => {
                eprintln!("[win_soft_egui] Falha ao criar janela Win32: {err}");
                event_loop.exit();
                return;
            }
        };

        let mut hwnd: HWND = std::ptr::null_mut();
        let mut hwnd_isize: isize = 0;
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                hwnd_isize = win32.hwnd.get();
                hwnd = hwnd_isize as HWND;
            }
        }

        let state = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let size = window.inner_size();
        self.fb.resize(size.width.max(1) as usize, size.height.max(1) as usize);

        if let Some(init) = self.init_fn.take() {
            self.app = Some(init(&self.ctx, hwnd_isize));
        }
        self.hwnd = hwnd;
        self.egui_state = Some(state);
        self.window = Some(window.clone());
        window.request_redraw();
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, delay: Duration) {
        let target = Instant::now() + delay;
        if self.next_repaint.map_or(true, |cur| target < cur) {
            self.next_repaint = Some(target);
        }
        if delay.is_zero() {
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some(egui_state) = self.egui_state.as_mut() else {
            return;
        };

        match &event {
            WindowEvent::CloseRequested => {
                self.close_requested_this_frame = true;
                egui_state
                    .egui_input_mut()
                    .viewports
                    .entry(egui::ViewportId::ROOT)
                    .or_default()
                    .events
                    .push(egui::ViewportEvent::Close);
                window.request_redraw();
                return;
            }
            WindowEvent::Resized(PhysicalSize { width, height }) => {
                self.fb
                    .resize((*width).max(1) as usize, (*height).max(1) as usize);
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                self.render_frame(event_loop, &window);
                return;
            }
            _ => {}
        }

        let resp = egui_state.on_window_event(&window, &event);
        if resp.repaint {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(next) = self.next_repaint {
            let now = Instant::now();
            if now >= next {
                self.next_repaint = None;
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(next));
                return;
            }
        }
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

impl<A> SoftRunner<A> {
    fn render_frame(&mut self, event_loop: &ActiveEventLoop, window: &Window) {
        let (Some(app), Some(egui_state)) = (self.app.as_mut(), self.egui_state.as_mut()) else {
            return;
        };

        let raw_input = egui_state.take_egui_input(window);
        let full_output = self.ctx.run(raw_input, |ctx| {
            (self.update_fn)(app, ctx);
        });

        let mut cancel_close = false;
        let mut should_close = false;
        if let Some(root_vp) = full_output.viewport_output.get(&egui::ViewportId::ROOT) {
            for cmd in &root_vp.commands {
                match cmd {
                    egui::ViewportCommand::CancelClose => cancel_close = true,
                    egui::ViewportCommand::Close => should_close = true,
                    egui::ViewportCommand::Visible(vis) => window.set_visible(*vis),
                    egui::ViewportCommand::Minimized(min) => window.set_minimized(*min),
                    egui::ViewportCommand::Focus => {
                        window.set_visible(true);
                        window.set_minimized(false);
                        window.focus_window();
                    }
                    egui::ViewportCommand::Title(t) => window.set_title(t),
                    egui::ViewportCommand::InnerSize(sz) => {
                        let _ = window.request_inner_size(LogicalSize::new(sz.x as f64, sz.y as f64));
                    }
                    _ => {}
                }
            }
            if root_vp.repaint_delay.is_zero() {
                self.next_repaint = Some(Instant::now());
            } else if root_vp.repaint_delay < Duration::from_secs(3600) {
                let t = Instant::now() + root_vp.repaint_delay;
                if self.next_repaint.map_or(true, |cur| t < cur) {
                    self.next_repaint = Some(t);
                }
            }
        }

        if (self.close_requested_this_frame && !cancel_close) || should_close {
            self.close_requested_this_frame = false;
            event_loop.exit();
            return;
        }
        self.close_requested_this_frame = false;

        egui_state.handle_platform_output(window, full_output.platform_output);

        for (id, delta) in &full_output.textures_delta.set {
            if let Some(pos) = delta.pos {
                if let Some(existing) = self.textures.get_mut(id) {
                    existing.patch(pos, &delta.image);
                }
            } else {
                self.textures.insert(*id, Texture::from_image_data(&delta.image));
            }
        }

        let size = window.inner_size();
        if size.width > 0 && size.height > 0 && window.is_visible().unwrap_or(true) {
            self.fb.resize(size.width as usize, size.height as usize);
            let bg = self.ctx.style().visuals.window_fill;
            self.fb.clear(bg);
            let ppp = full_output.pixels_per_point;
            let clipped = self.ctx.tessellate(full_output.shapes, ppp);
            for egui::ClippedPrimitive { clip_rect, primitive } in &clipped {
                if let Primitive::Mesh(mesh) = primitive {
                    self.fb.rasterize_mesh(mesh, *clip_rect, ppp, &self.textures);
                }
            }
            self.fb.present_to_hwnd(self.hwnd);
        }

        for id in &full_output.textures_delta.free {
            self.textures.remove(id);
        }
    }
}

pub fn run<A: 'static>(
    config: SoftWindowConfig,
    init_fn: impl FnOnce(&egui::Context, isize) -> A + 'static,
    update_fn: impl FnMut(&mut A, &egui::Context) + 'static,
) -> anyhow::Result<()> {
    let event_loop = EventLoop::<Duration>::with_user_event()
        .build()
        .map_err(|e| anyhow::anyhow!("EventLoop: {e}"))?;
    let proxy = event_loop.create_proxy();
    let ctx = egui::Context::default();
    ctx.set_request_repaint_callback(move |info| {
        let _ = proxy.send_event(info.delay);
    });

    let mut runner = SoftRunner {
        config,
        init_fn: Some(Box::new(init_fn)),
        update_fn: Box::new(update_fn),
        app: None,
        ctx,
        egui_state: None,
        window: None,
        hwnd: std::ptr::null_mut(),
        fb: SoftFramebuffer::new(1, 1),
        textures: HashMap::new(),
        next_repaint: None,
        close_requested_this_frame: false,
    };

    event_loop
        .run_app(&mut runner)
        .map_err(|e| anyhow::anyhow!("run_app: {e}"))?;
    Ok(())
}

#[allow(dead_code)]
fn _unused_markers(_: MouseButton, _: ElementState) {}
