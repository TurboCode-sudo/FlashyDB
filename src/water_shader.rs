use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui::{self, Color32, PaintCallback, Pos2, Rect};
use eframe::egui_wgpu::{self, Callback, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;

/// Byte size of the WGSL `WaterUniforms` struct (20 x `vec4<f32>` = 320 bytes).
const UNIFORM_SIZE: usize = 20 * 16;

/// Parameters describing a single liquid backdrop or 3D water-drop slab draw call.
#[derive(Clone, Copy)]
pub struct WaterPanelParams {
    pub vp_rect: Rect,
    pub panel_rect: Rect,
    pub draw_rect: Rect,
    pub corner_radius: f32,
    /// `0` = full-viewport liquid wave backdrop, `1` = 3D water drop panel, `2` = modal water slab,
    /// `3` = unified multi-panel liquid water layer (panel 0 = `draw_rect`, panels 1..4 = `other_panels`).
    pub mode: u32,
    pub optics: crate::style::Optics,
    pub time: f32,
    pub is_light: bool,
    pub bg_base: Color32,
    pub mesh_a: Color32,
    pub mesh_b: Color32,
    pub mesh_c: Color32,
    pub accent: Color32,
    pub bulge_pos: Pos2,
    pub bulge_strength: f32,
    pub ripple_origin: Pos2,
    pub ripple_age: f32,
    pub cursor_pos: Pos2,
    pub cursor_speed: f32,
    pub cursor_active: bool,
    pub other_panels: [(Rect, f32); 4],
    pub other_panel_count: u32,
}

struct UniformSlot {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

struct WaterResources {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    is_srgb_target: bool,
    slots: Vec<UniformSlot>,
    next_slot: AtomicUsize,
}

impl WaterResources {
    fn ensure_slot(&mut self, device: &wgpu::Device, idx: usize) {
        while self.slots.len() <= idx {
            let slot_id = self.slots.len();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("flashydb_water_uniform_{slot_id}")),
                size: UNIFORM_SIZE as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("flashydb_water_bg_{slot_id}")),
                layout: &self.bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            self.slots.push(UniformSlot { buffer, bind_group });
        }
    }
}

/// Initializes the shared WGSL water & 3D liquid-glass refraction pipeline inside
/// `render_state.renderer`'s callback resource map. Safe to call once at startup.
pub fn init(render_state: &egui_wgpu::RenderState, msaa_samples: u32) {
    let device = &render_state.device;
    let target_format = render_state.target_format;

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("flashydb_water_shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(WATER_WGSL)),
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("flashydb_water_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(UNIFORM_SIZE as u64),
            },
            count: None,
        }],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("flashydb_water_pipeline_layout"),
        bind_group_layouts: &[Some(&bind_group_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("flashydb_water_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: msaa_samples.max(1),
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                // Matches egui-wgpu's exact premultiplied-alpha compositing state.
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::One,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: None,
    });

    let mut renderer = render_state.renderer.write();
    renderer.callback_resources.insert(WaterResources {
        pipeline,
        bind_group_layout,
        is_srgb_target: target_format.is_srgb(),
        slots: Vec::with_capacity(24),
        next_slot: AtomicUsize::new(0),
    });
}

/// Builds an `egui::PaintCallback` that renders the specified liquid backdrop or 3D water drop.
pub fn make_paint_callback(params: WaterPanelParams) -> PaintCallback {
    let rect = if params.mode == 0 {
        params.draw_rect
    } else {
        params.panel_rect
    };
    Callback::new_paint_callback(
        rect,
        WaterCallback {
            params,
            slot_idx: Arc::new(AtomicUsize::new(0)),
        },
    )
}

struct WaterCallback {
    params: WaterPanelParams,
    slot_idx: Arc<AtomicUsize>,
}

impl CallbackTrait for WaterCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get_mut::<WaterResources>() {
            let idx = res.next_slot.fetch_add(1, Ordering::Relaxed);
            res.ensure_slot(device, idx);
            let bytes = encode_uniforms(
                &self.params,
                screen_descriptor.pixels_per_point.max(0.5),
                res.is_srgb_target,
            );
            queue.write_buffer(&res.slots[idx].buffer, 0, &bytes);
            self.slot_idx.store(idx, Ordering::Relaxed);
        }
        Vec::new()
    }

    fn finish_prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = callback_resources.get_mut::<WaterResources>() {
            res.next_slot.store(0, Ordering::Relaxed);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<WaterResources>() else {
            return;
        };
        let idx = self.slot_idx.load(Ordering::Relaxed);
        let Some(slot) = res.slots.get(idx) else {
            return;
        };
        render_pass.set_pipeline(&res.pipeline);
        render_pass.set_bind_group(0, &slot.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
    }
}

fn encode_uniforms(p: &WaterPanelParams, ppp: f32, is_srgb_target: bool) -> [u8; UNIFORM_SIZE] {
    let mut buf = [0u8; UNIFORM_SIZE];
    let mut off = 0usize;

    let mut push_vec4 = |x: f32, y: f32, z: f32, w: f32| {
        for v in [x, y, z, w] {
            let b = v.to_ne_bytes();
            buf[off..off + 4].copy_from_slice(&b);
            off += 4;
        }
    };

    let push_color = |c: Color32, f: &mut dyn FnMut(f32, f32, f32, f32)| {
        f(
            c.r() as f32 / 255.0,
            c.g() as f32 / 255.0,
            c.b() as f32 / 255.0,
            c.a() as f32 / 255.0,
        );
    };

    // 0: vp_rect
    push_vec4(
        p.vp_rect.left(),
        p.vp_rect.top(),
        p.vp_rect.width().max(1.0),
        p.vp_rect.height().max(1.0),
    );
    // 1: draw_rect
    push_vec4(
        p.draw_rect.left(),
        p.draw_rect.top(),
        p.draw_rect.width().max(1.0),
        p.draw_rect.height().max(1.0),
    );
    // 2: panel_rect
    push_vec4(
        p.panel_rect.left(),
        p.panel_rect.top(),
        p.panel_rect.width().max(1.0),
        p.panel_rect.height().max(1.0),
    );
    // 3: params0: (corner_radius, time, mode, is_light)
    push_vec4(
        p.corner_radius.max(0.0),
        p.time,
        p.mode as f32,
        if p.is_light { 1.0 } else { 0.0 },
    );
    // 4: params1: (pixels_per_point, bulge_strength, ripple_age, is_srgb_target)
    push_vec4(
        ppp,
        p.bulge_strength.max(0.0),
        p.ripple_age,
        if is_srgb_target { 1.0 } else { 0.0 },
    );
    // 5: bulge: (bulge_x, bulge_y, ripple_x, ripple_y)
    push_vec4(
        p.bulge_pos.x,
        p.bulge_pos.y,
        p.ripple_origin.x,
        p.ripple_origin.y,
    );
    // 6: cursor: (cursor_x, cursor_y, cursor_speed, cursor_active)
    push_vec4(
        p.cursor_pos.x,
        p.cursor_pos.y,
        p.cursor_speed.max(0.0),
        if p.cursor_active { 1.0 } else { 0.0 },
    );
    // 7..=11: colors in sRGB 0..1
    push_color(p.bg_base, &mut push_vec4);
    push_color(p.mesh_a, &mut push_vec4);
    push_color(p.mesh_b, &mut push_vec4);
    push_color(p.mesh_c, &mut push_vec4);
    push_color(p.accent, &mut push_vec4);

    // 12: other_meta
    let other_count = p.other_panel_count.min(4);
    push_vec4(
        other_count as f32,
        p.optics.specular,
        u8::from(p.optics.liquid) as f32,
        0.0,
    );

    // 13..=16: other_rect_0..=3
    let mut radii = [0.0f32; 4];
    for i in 0..4 {
        let (r, rad) = p.other_panels[i];
        push_vec4(r.left(), r.top(), r.width().max(1.0), r.height().max(1.0));
        radii[i] = rad.max(0.0);
    }
    // 17: other_radii
    push_vec4(radii[0], radii[1], radii[2], radii[3]);

    let o = p.optics;
    push_color(o.tint, &mut push_vec4);
    push_vec4(o.opacity, o.blur, o.elevation, o.shadow);

    debug_assert_eq!(off, UNIFORM_SIZE);
    buf
}

const WATER_WGSL: &str = r#"
struct WaterUniforms {
    vp_rect: vec4<f32>,
    draw_rect: vec4<f32>,
    panel_rect: vec4<f32>,
    params0: vec4<f32>,      // corner_radius, time, mode, is_light
    params1: vec4<f32>,      // pixels_per_point, bulge_strength, ripple_age, is_srgb_target
    bulge: vec4<f32>,        // bulge_x, bulge_y, ripple_x, ripple_y
    cursor: vec4<f32>,       // cursor_x, cursor_y, cursor_speed, cursor_active
    bg_base: vec4<f32>,
    mesh_a: vec4<f32>,
    mesh_b: vec4<f32>,
    mesh_c: vec4<f32>,
    accent: vec4<f32>,
    other_meta: vec4<f32>,   // other_panel_count, specular, liquid, 0
    other_rect_0: vec4<f32>,
    other_rect_1: vec4<f32>,
    other_rect_2: vec4<f32>,
    other_rect_3: vec4<f32>,
    other_radii: vec4<f32>,
    tint: vec4<f32>,
    optics: vec4<f32>,       // opacity, blur radius / viewport height, elevation, shadow
};

@group(0) @binding(0)
var<uniform> u: WaterUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var out: VsOut;
    let x = f32((vid & 1u) << 2u) - 1.0;
    let y = f32((vid & 2u) << 1u) - 1.0;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn hash12(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn smooth_len(v: vec2<f32>, eps: f32) -> f32 {
    return sqrt(dot(v, v) + eps * eps);
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r_in: f32) -> f32 {
    let r = clamp(r_in, 0.0, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

fn sd_rect(p: vec2<f32>, rect_xywh: vec4<f32>, r_in: f32) -> f32 {
    let center = rect_xywh.xy + rect_xywh.zw * 0.5;
    let half_size = max(rect_xywh.zw * 0.5, vec2<f32>(0.5));
    return sd_rounded_box(p - center, half_size, r_in);
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.001 {
        return min(a, b);
    }
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn theme_seeds() -> vec4<f32> {
    let ma = u.mesh_a.rgb;
    let mb = u.mesh_b.rgb;
    let mc = u.mesh_c.rgb;
    let ac = u.accent.rgb;
    return vec4<f32>(
        (ma.r * 43.0 + ma.g * 79.0 + ma.b * 28.0) * 0.07,
        (mb.r * 58.0 + mb.g * 33.0 + mb.b * 74.0) * 0.07,
        (mc.r * 48.0 + mc.g * 69.0 + mc.b * 43.0) * 0.07,
        (ac.r + ac.g * 2.0 + ac.b) * 3.57
    );
}

fn rot2(a: f32) -> mat2x2<f32> {
    let s = sin(a);
    let c = cos(a);
    return mat2x2<f32>(c, -s, s, c);
}

fn safe_pow(x: f32, e: f32) -> f32 {
    return select(0.0, pow(max(x, 0.0001), e), x > 0.0001);
}

// Calm, serene domain-warped liquid silk backdrop with whisper-soft caustic shimmer.
fn sample_liquid(uv_in: vec2<f32>, t_raw: f32) -> vec3<f32> {
    let uv = clamp(uv_in, vec2<f32>(-0.08), vec2<f32>(1.08));
    let seeds = theme_seeds();
    let is_light = u.params0.w > 0.5;
    let aspect = clamp(u.vp_rect.z / max(u.vp_rect.w, 1.0), 0.5, 2.8);
    // ~45% calmer and slower drift for tranquil, ultra-readable glass surfaces.
    let t = t_raw * (0.15 + abs(sin(seeds.w)) * 0.06);

    var q = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.5) * 1.85;

    // Gentle 2-stage trig domain warp (reduced amplitude so waves stay subtle & luxurious).
    let w1 = vec2<f32>(
        sin(q.y * 1.25 + t * 0.65 + seeds.x) + 0.45 * cos(q.x * 1.00 - t * 0.42 + seeds.y),
        cos(q.x * 1.15 - t * 0.55 + seeds.y) + 0.45 * sin(q.y * 1.10 + t * 0.48 + seeds.z)
    );
    let qw = q + w1 * 0.24;

    let w2 = vec2<f32>(
        sin(qw.y * 1.95 - qw.x * 0.72 - t * 0.72 + seeds.z),
        cos(qw.x * 1.80 + qw.y * 0.70 + t * 0.62 + seeds.w)
    );
    let qf = qw + w2 * 0.13;

    // Soft sweeping silk swells with restrained trough-to-crest contrast.
    let rib1 = 0.5 + 0.5 * sin(qf.x * 1.15 + qf.y * 1.75 + t * 0.78 + seeds.x);
    let rib2 = 0.5 + 0.5 * sin(qf.x * -1.45 + qf.y * 1.20 - t * 0.66 + seeds.y + 1.8);
    let rib3 = 0.5 + 0.5 * cos(qf.x * 0.85 - qf.y * 2.05 + t * 0.58 + seeds.z + 3.1);
    let rib4 = 0.5 + 0.5 * sin((qf.x * 1.7 + qf.y * 0.9) + sin(qf.y * 1.4 - t * 0.46) + seeds.w);

    let s1 = smoothstep(0.16, 0.90, rib1);
    let s2 = smoothstep(0.20, 0.92, rib2);
    let s3 = smoothstep(0.24, 0.94, rib3);
    let crest = safe_pow(rib1 * 0.55 + rib4 * 0.45, 3.8);

    // Whisper-soft Voronoi-free animated caustic threads.
    let qc = q * 2.25 + w1 * 0.34;
    let c1 = sin(dot(rot2(0.32) * qc, vec2<f32>(1.50, 1.05)) + t * 0.95 + seeds.x);
    let c2 = sin(dot(rot2(-1.05) * qc, vec2<f32>(1.32, 1.22)) - t * 0.82 + seeds.y);
    let c3 = sin(dot(rot2(2.12) * qc, vec2<f32>(1.65, -0.85)) + t * 0.72 + seeds.z);
    let ridge_a = 1.0 - abs(c1 + c2 * 0.70) * 0.58;
    let ridge_b = 1.0 - abs(c2 + c3 * 0.74) * 0.56;
    let caustics = clamp(
        safe_pow(clamp(ridge_a, 0.0, 1.0), 5.6) * 0.55
            + safe_pow(clamp(ridge_b, 0.0, 1.0), 6.0) * 0.52,
        0.0,
        1.0
    );

    let base = u.bg_base.rgb;
    let ma = u.mesh_a.rgb;
    let mb = u.mesh_b.rgb;
    let mc = u.mesh_c.rgb;
    let ac = u.accent.rgb;

    var col = base;
    if is_light {
        let wash = mix(base, mix(ma, mb, 0.5 + 0.5 * sin(t * 0.28 + seeds.x)), 0.20);
        col = wash;
        col = mix(col, mix(ma, mb, s2), s1 * 0.25);
        col = mix(col, mix(mb, ac, 0.36), s2 * 0.19);
        col = mix(col, mix(mc, ma, s1), s3 * 0.15);
        col = mix(col, vec3<f32>(1.0), crest * 0.11);
        let caustic_col = mix(vec3<f32>(1.0), mix(mb, ac, 0.22), 0.20);
        col = col + caustic_col * (caustics * 0.09);
        let diag = clamp((uv.x * 0.45 + uv.y * 0.55), 0.0, 1.0);
        col = col * (1.02 - diag * 0.04);
        col = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
    } else {
        let deep_base = base * 0.94;
        col = mix(deep_base, mix(ma, mb, s2) * 0.72, 0.10 + s1 * 0.19);
        col = mix(col, mix(mb, ac, 0.45) * 0.68, s2 * 0.15);
        col = mix(col, mix(mc, ac, 0.28) * 0.64, s3 * 0.12);
        col = col + mix(mb, vec3<f32>(0.84, 0.92, 1.0), 0.42) * (crest * 0.055);
        let caustic_col = mix(ac, vec3<f32>(0.80, 0.94, 1.0), 0.50);
        col = col + caustic_col * (caustics * 0.065);
        let diag = clamp((uv.x * 0.45 + uv.y * 0.55), 0.0, 1.0);
        col = col * (1.04 - diag * 0.09);
        col = clamp(col, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    if u.other_meta.z > 0.5 {
        // Curved bands give the frosted lens a recognizable backdrop to bend.
        let band = smoothstep(0.15, 0.92, rib4) * smoothstep(0.12, 0.8, rib2);
        let hue = mix(ma, mc, s3);
        col = mix(col, hue, band * select(0.20, 0.25, is_light));
        col = mix(col, mb, crest * 0.19);
    }
    return col;
}

// Regularized, singularity-free self + cursor-bulge SDF.
fn self_bulge_sdf(p: vec2<f32>) -> f32 {
    let d_box = sd_rect(p, u.draw_rect, u.params0.x);

    let bs = u.params1.y;
    if bs <= 0.002 {
        return d_box;
    }

    let b_t = clamp(bs, 0.0, 1.15);
    let inside_p = clamp(u.bulge.xy, u.draw_rect.xy, u.draw_rect.xy + u.draw_rect.zw);
    let out_v = u.bulge.xy - inside_p;
    let out_d = smooth_len(out_v, 0.5);
    let max_out = 7.0 * min(b_t, 1.0);
    let bulge_c = inside_p + out_v * (min(out_d, max_out) / max(out_d, 0.5));

    // Soft-floored Euclidean distance (eps = 12.0 px) removes the cone tip / pinched hole
    // singularity completely: gradient at p == bulge_c is smoothly (0, 0).
    let eps = 12.0;
    let target_r = 9.5 * min(b_t, 1.08);
    let eff_r = sqrt(target_r * target_r + eps * eps);
    let d_bulge = smooth_len(p - bulge_c, eps) - eff_r;

    let k = 18.0 * smoothstep(0.0, 0.38, b_t) + 8.0 * min(b_t, 1.0);
    return smin(d_box, d_bulge, k);
}

fn neighbor_bridge_eval(
    p: vec2<f32>,
    d_base: f32,
    n_rect: vec4<f32>,
    n_radius: f32,
    cursor_pos: vec2<f32>,
    c_self: f32,
    bridge_w: f32,
) -> f32 {
    let d_n = sd_rect(p, n_rect, n_radius);
    let c_n = sd_rect(cursor_pos, n_rect, n_radius);

    // Bridge activates smoothly when the cursor approaches the gap between BOTH panels.
    let prox_self = 1.0 - smoothstep(4.0, 56.0, max(c_self, 0.0));
    let prox_n = 1.0 - smoothstep(4.0, 56.0, max(c_n, 0.0));
    let prox = prox_self * prox_n;
    if prox <= 0.002 {
        return d_base;
    }

    let k = 38.0 * prox * bridge_w;
    if k <= 0.08 {
        return d_base;
    }

    return smin(d_base, d_n, k);
}

// Combined SDF including seamless multi-panel liquid metaball bridges under the cursor.
// In mode == 3, evaluates up to 5 simultaneous panels in ONE pass with zero seams or double edges.
fn scene_sdf(p: vec2<f32>) -> f32 {
    let mode = u32(u.params0.z + 0.5);
    let cursor_active = u.cursor.w > 0.5;
    let count = min(u32(u.other_meta.x + 0.5), 4u);

    if mode == 3u {
        var d = sd_rect(p, u.draw_rect, u.params0.x);

        let cursor_pos = u.cursor.xy;
        let dp = p - cursor_pos;
        let w_c = select(0.0, exp(-dot(dp, dp) / (2.0 * 78.0 * 78.0)), cursor_active);

        let c0 = sd_rect(cursor_pos, u.draw_rect, u.params0.x);
        var max_prox = select(0.0, 1.0 - smoothstep(0.0, 62.0, max(c0, 0.0)), cursor_active);

        if count >= 1u {
            let d1 = sd_rect(p, u.other_rect_0, u.other_radii.x);
            let p1 = select(0.0, 1.0 - smoothstep(0.0, 62.0, max(sd_rect(cursor_pos, u.other_rect_0, u.other_radii.x), 0.0)), cursor_active);
            let k1 = 44.0 * (max_prox * p1) * w_c;
            d = smin(d, d1, k1);
            max_prox = max(max_prox, p1);
        }
        if count >= 2u {
            let d2 = sd_rect(p, u.other_rect_1, u.other_radii.y);
            let p2 = select(0.0, 1.0 - smoothstep(0.0, 62.0, max(sd_rect(cursor_pos, u.other_rect_1, u.other_radii.y), 0.0)), cursor_active);
            let k2 = 44.0 * (max_prox * p2) * w_c;
            d = smin(d, d2, k2);
            max_prox = max(max_prox, p2);
        }
        if count >= 3u {
            let d3 = sd_rect(p, u.other_rect_2, u.other_radii.z);
            let p3 = select(0.0, 1.0 - smoothstep(0.0, 62.0, max(sd_rect(cursor_pos, u.other_rect_2, u.other_radii.z), 0.0)), cursor_active);
            let k3 = 44.0 * (max_prox * p3) * w_c;
            d = smin(d, d3, k3);
            max_prox = max(max_prox, p3);
        }
        if count >= 4u {
            let d4 = sd_rect(p, u.other_rect_3, u.other_radii.w);
            let p4 = select(0.0, 1.0 - smoothstep(0.0, 62.0, max(sd_rect(cursor_pos, u.other_rect_3, u.other_radii.w), 0.0)), cursor_active);
            let k4 = 44.0 * (max_prox * p4) * w_c;
            d = smin(d, d4, k4);
        }

        // Singularity-free Gaussian bulge smoothly kissing the fused sheet near cursor/exit.
        let bs = u.params1.y;
        if bs > 0.002 {
            let b_t = clamp(bs, 0.0, 1.15);
            let eps = 12.0;
            let target_r = 9.0 * min(b_t, 1.05);
            let eff_r = sqrt(target_r * target_r + eps * eps);
            let d_bulge = smooth_len(p - u.bulge.xy, eps) - eff_r;
            let k_b = 18.0 * smoothstep(0.0, 0.38, b_t) + 8.0 * min(b_t, 1.0);
            d = smin(d, d_bulge, k_b);
        }

        return d;
    }

    var d = self_bulge_sdf(p);

    if mode != 1u || !cursor_active || count == 0u {
        return d;
    }

    let cursor_pos = u.cursor.xy;
    let dp = p - cursor_pos;
    let d2 = dot(dp, dp);
    // Strict spatial localization around cursor (sigma = 54 px).
    if d2 > 220.0 * 220.0 {
        return d;
    }
    let bridge_w = exp(-d2 / (2.0 * 54.0 * 54.0));
    let c_self = sd_rect(cursor_pos, u.draw_rect, u.params0.x);

    if count >= 1u {
        d = neighbor_bridge_eval(p, d, u.other_rect_0, u.other_radii.x, cursor_pos, c_self, bridge_w);
    }
    if count >= 2u {
        d = neighbor_bridge_eval(p, d, u.other_rect_1, u.other_radii.y, cursor_pos, c_self, bridge_w);
    }
    if count >= 3u {
        d = neighbor_bridge_eval(p, d, u.other_rect_2, u.other_radii.z, cursor_pos, c_self, bridge_w);
    }
    if count >= 4u {
        d = neighbor_bridge_eval(p, d, u.other_rect_3, u.other_radii.w, cursor_pos, c_self, bridge_w);
    }

    return d;
}

// Compute smooth ownership fade so fused bridges stay identical across adjacent panels
// without cutting off sharply inside a neighbor panel's interior.
// Disabled in unified mode == 3 (returns 1.0) so ONE single pass owns the entire sheet.
fn bridge_owner_alpha(p: vec2<f32>) -> f32 {
    let mode = u32(u.params0.z + 0.5);
    let cursor_active = u.cursor.w > 0.5;
    let count = u32(u.other_meta.x + 0.5);
    if mode != 1u || !cursor_active || count == 0u {
        return 1.0;
    }
    let d_self = sd_rect(p, u.draw_rect, u.params0.x);
    if d_self <= 14.0 {
        return 1.0;
    }
    // Smoothly yield to the neighbor panel once we are well past the gap midline.
    return 1.0 - smoothstep(14.0, 26.0, d_self);
}

fn scene_normal_2d(p: vec2<f32>) -> vec2<f32> {
    // Wider central-difference step (e = 1.75 px) produces ultra-silky curved meniscus normals.
    let e = 1.75;
    let gx = scene_sdf(p + vec2<f32>(e, 0.0)) - scene_sdf(p - vec2<f32>(e, 0.0));
    let gy = scene_sdf(p + vec2<f32>(0.0, e)) - scene_sdf(p - vec2<f32>(0.0, e));
    let g = vec2<f32>(gx, gy);
    let len = smooth_len(g, 0.0001);
    return g / len;
}

fn sample_liquid_blurred_dispersion(
    base_uv: vec2<f32>,
    n_xy: vec2<f32>,
    disp: f32,
    blur_r: f32,
    t: f32,
    aspect: f32,
) -> vec3<f32> {
    let s = vec2<f32>(blur_r / aspect, blur_r);
    let d_off = vec2<f32>(n_xy.x / aspect, n_xy.y) * disp;

    // 9-tap soft Gaussian disk blur (1 center + 4 cardinal + 4 diagonal).
    let c0 = sample_liquid(base_uv, t);
    let c1 = sample_liquid(base_uv + vec2<f32>(s.x, 0.0), t);
    let c2 = sample_liquid(base_uv - vec2<f32>(s.x, 0.0), t);
    let c3 = sample_liquid(base_uv + vec2<f32>(0.0, s.y), t);
    let c4 = sample_liquid(base_uv - vec2<f32>(0.0, s.y), t);
    // A broad five-tap kernel suffices under the denser tinted material.
    if u.other_meta.z > 0.5 {
        return c0 * 0.32 + (c1 + c2 + c3 + c4) * 0.17;
    }
    let c5 = sample_liquid(base_uv + vec2<f32>(s.x * 0.72, s.y * 0.72), t);
    let c6 = sample_liquid(base_uv + vec2<f32>(-s.x * 0.72, s.y * 0.72), t);
    let c7 = sample_liquid(base_uv + vec2<f32>(s.x * 0.72, -s.y * 0.72), t);
    let c8 = sample_liquid(base_uv + vec2<f32>(-s.x * 0.72, -s.y * 0.72), t);

    var blurred = c0 * 0.22
        + (c1 + c2 + c3 + c4) * 0.125
        + (c5 + c6 + c7 + c8) * 0.07;

    if disp > 0.0002 {
        let cr = sample_liquid(base_uv - d_off, t).r;
        let cb = sample_liquid(base_uv + d_off, t).b;
        blurred = vec3<f32>(
            mix(blurred.r, cr, 0.56),
            blurred.g,
            mix(blurred.b, cb, 0.56)
        );
    }

    return blurred;
}

fn finalize_color(srgb: vec3<f32>, alpha: f32, pixel_pos: vec2<f32>) -> vec4<f32> {
    let dither = (hash12(pixel_pos) - 0.5) * (1.0 / 255.0);
    let out_srgb = clamp(srgb + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));
    let out_rgb = select(out_srgb, srgb_to_linear(out_srgb), u.params1.w > 0.5);
    let a = clamp(alpha, 0.0, 1.0);
    return vec4<f32>(out_rgb * a, a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let ppp = max(u.params1.x, 0.5);
    let p = in.pos.xy / ppp;
    let t = u.params0.y;
    let mode = u32(u.params0.z + 0.5);
    let is_light = u.params0.w > 0.5;
    let vp_origin = u.vp_rect.xy;
    let vp_size = max(u.vp_rect.zw, vec2<f32>(1.0));
    let aspect = clamp(vp_size.x / vp_size.y, 0.5, 2.8);
    let uv = (p - vp_origin) / vp_size;

    let cursor_pos = u.cursor.xy;
    let cursor_speed = clamp(u.cursor.z / 480.0, 0.0, 1.0);
    let cursor_active = u.cursor.w > 0.5;

    // MODE 0: Full-viewport calm liquid silk backdrop + interactive optical cursor water-lens.
    if mode == 0u {
        let center = u.draw_rect.xy + u.draw_rect.zw * 0.5;
        let half_size = u.draw_rect.zw * 0.5;
        let r = u.params0.x;
        let d = sd_rounded_box(p - center, half_size, r);

        var sample_uv = uv;
        var lens_sheen = 0.0;
        var ring_glow = 0.0;

        if cursor_active {
            let cv = p - cursor_pos;
            let c_dist2 = dot(cv, cv);
            // Smooth regularized distance & direction (zero singularity at cursor center).
            let c_dist = sqrt(c_dist2 + 100.0);
            let c_dir = cv / c_dist;

            // Gentle floating optical water-lens warp bending the calm waves around cursor.
            let lens_env = exp(-c_dist2 / (2.0 * 92.0 * 92.0));
            let warp_str = 0.009 + cursor_speed * 0.008;
            sample_uv = uv - vec2<f32>(c_dir.x / aspect, c_dir.y) * (lens_env * warp_str);

            // Soft luminous highlight pool beneath the cursor.
            lens_sheen = exp(-c_dist2 / (2.0 * 54.0 * 54.0)) * (0.065 + cursor_speed * 0.055);

            // Subtle trailing concentric wake ring modulated by cursor speed.
            if cursor_speed > 0.015 {
                let raw_r = sqrt(c_dist2);
                let wave_arg = (raw_r - t * 62.0) * 0.11;
                let ring_env = exp(-c_dist2 / (2.0 * 115.0 * 115.0)) * smoothstep(6.0, 26.0, raw_r);
                ring_glow = (0.5 + 0.5 * cos(wave_arg)) * ring_env * cursor_speed * 0.085;
            }
        }

        var col = sample_liquid(sample_uv, t);
        let sheen_col = select(
            mix(u.accent.rgb, vec3<f32>(0.85, 0.94, 1.0), 0.52),
            mix(vec3<f32>(1.0), u.accent.rgb, 0.16),
            is_light
        );
        col = clamp(col + sheen_col * (lens_sheen + ring_glow), vec3<f32>(0.0), vec3<f32>(1.0));

        // Razor-crisp subtle perimeter rim for rounded frameless window corners.
        if r > 0.5 {
            let rim = smoothstep(-1.6, -0.4, d) * (1.0 - smoothstep(-0.4, 0.8, d));
            let rim_col = select(vec3<f32>(0.78, 0.85, 0.96), vec3<f32>(0.18, 0.24, 0.36), is_light);
            let rim_amt = select(0.24, 0.16, is_light);
            col = mix(col, rim_col, rim * rim_amt);
        }

        let alpha = select(1.0, 1.0 - smoothstep(-0.7, 0.7, d), r > 0.5);
        return finalize_color(col, alpha, in.pos.xy);
    }

    // MODE 1 (3D Water Drop Panel), MODE 2 (Modal Water Slab), MODE 3 (Unified Multi-Panel Sheet)
    let is_modal = mode == 2u;
    let is_unified = mode == 3u;
    let center = u.draw_rect.xy + u.draw_rect.zw * 0.5;
    let half_size = max(u.draw_rect.zw * 0.5, vec2<f32>(1.0));
    let d = scene_sdf(p);
    let owner_a = bridge_owner_alpha(p);

    // 1. Exact analytical soft drop shadow outside the combined SDF.
    let sh_offset = vec2<f32>(0.0, u.optics.z);
    let d_sh = scene_sdf(p - sh_offset);
    let sh_spread = select(17.0, 23.0, is_modal);
    let sh_str = u.optics.w;
    let sh_fall = exp(-max(d_sh, 0.0) * (3.2 / sh_spread)) * (1.0 - smoothstep(0.0, sh_spread, d_sh));
    let sh_alpha = clamp(sh_fall * sh_str, 0.0, 0.65) * smoothstep(-2.0, 1.5, d) * owner_a;
    let sh_rgb = select(vec3<f32>(0.0, 0.02, 0.06), vec3<f32>(0.06, 0.10, 0.19), is_light);

    let glass_alpha = (1.0 - smoothstep(-0.75, 0.75, d)) * owner_a;
    if glass_alpha <= 0.002 {
        return finalize_color(sh_rgb, sh_alpha, in.pos.xy);
    }

    // 2. Singularity-free 3D domed meniscus normal (SDF gradient + Gaussian cursor/bulge dome).
    let grad = scene_normal_2d(p);
    let depth = max(-d, 0.0);
    let liquid = u.other_meta.z > 0.5;
    let bevel = select(select(26.0, 34.0, is_modal), 12.0, liquid);
    let t_depth = clamp(depth / bevel, 0.0, 1.0);

    let rim_slope = safe_pow(1.0 - t_depth, 2.05);
    let dome_xy = select(((p - center) / half_size) * 0.05, vec2<f32>(0.0), is_unified);
    var n_xy = grad * (rim_slope * 0.88) + dome_xy;

    // Smooth Gaussian heightfield meniscus dome for cursor bulge (C∞, zero cone/hole!).
    let bs = clamp(u.params1.y, 0.0, 1.15);
    if bs > 0.002 {
        let bv = p - u.bulge.xy;
        let b_sigma = 30.0;
        let b_gauss = exp(-dot(bv, bv) / (2.0 * b_sigma * b_sigma));
        // Analytical gradient of Gaussian heightfield vanishes linearly at bv == (0, 0).
        n_xy = n_xy + (bv / (b_sigma * b_sigma)) * (6.5 * bs * b_gauss);
    }

    // Subtle interactive surface-tension dome + wake following the active cursor across panels.
    var cursor_glint = 0.0;
    if cursor_active {
        let cv = p - cursor_pos;
        let c_d2 = dot(cv, cv);
        let c_sigma = 48.0;
        let c_gauss = exp(-c_d2 / (2.0 * c_sigma * c_sigma));
        let wake_amp = 4.2 + cursor_speed * 5.0;
        n_xy = n_xy + (cv / (c_sigma * c_sigma)) * (wake_amp * c_gauss);
        cursor_glint = exp(-c_d2 / (2.0 * 44.0 * 44.0)) * (0.075 + cursor_speed * 0.075);
    }

    // Regularized expanding circular surface-tension ripple wave (zero origin singularity!).
    let rip_age = u.params1.z;
    var rip_crest = 0.0;
    if rip_age >= 0.0 && rip_age < 2.2 {
        let r_vec = p - u.bulge.zw;
        let r_d2 = dot(r_vec, r_vec);
        let r_dist = sqrt(r_d2);
        let r_dir = r_vec / sqrt(r_d2 + 64.0);
        let front = rip_age * 225.0;
        let phase = (r_dist - front) * 0.135;
        let env = exp(-rip_age * 3.4) * exp(-r_dist * 0.0068) * smoothstep(0.0, 14.0, r_dist);
        let causal = 1.0 - smoothstep(front - 10.0, front + 62.0, r_dist);
        let rip_slope = cos(phase) * 0.24 * env * causal;
        n_xy = n_xy + r_dir * rip_slope;
        rip_crest = max(0.0, sin(phase)) * env * causal;
    }

    let n = normalize(vec3<f32>(n_xy, 1.0));

    // 3. Snell-style optical refraction + RGB chromatic dispersion + 9-tap soft water blur.
    let rim_band = safe_pow(1.0 - t_depth, 1.45);
    let refract_amt = 0.009 + 0.032 * rim_band + 0.008 * bs * rim_band;
    let refract_uv = uv - vec2<f32>(n.x / aspect, n.y) * refract_amt;
    let disp = rim_band * (0.0040 + 0.0022 * bs);
    let blur_r = u.optics.y;

    let refracted = sample_liquid_blurred_dispersion(refract_uv, n.xy, disp, blur_r, t, aspect);

    // Keep direct reflections confined to the bevel, away from text.
    var glass_rgb = mix(refracted, u.tint.rgb, u.optics.x);
    if liquid {
        let light_dir = normalize(vec2<f32>(-0.46, -0.89));
        let facing = dot(grad, light_dir);
        let key = max(facing, 0.0);
        let bounce = max(-facing, 0.0);
        let lip = 1.0 - smoothstep(0.35, 1.35, abs(depth - 0.85));
        let glow = exp(-depth * 0.28);
        let sky = mix(vec3<f32>(1.0), u.accent.rgb, 0.10);
        let sweep = 0.72 + 0.28 * cos(uv.x * 11.0 + uv.y * 6.0);
        let glint = lip * (0.18 + 0.82 * key + 0.43 * bounce * bounce) * sweep;
        let sheen = glow * (0.065 + 0.17 * key + 0.09 * bounce);
        let wake = (cursor_glint + rip_crest * 0.12) * (0.16 + 0.84 * glow);
        let bevel_shade = glow * (1.0 - lip) * (0.11 + 0.18 * bounce);
        glass_rgb *= 1.0 - bevel_shade;
        glass_rgb = mix(glass_rgb, u.accent.rgb, glow * 0.085);
        glass_rgb = mix(glass_rgb, sky, clamp(glint * u.other_meta.y + sheen + wake, 0.0, 1.0));
        let contact = (1.0 - smoothstep(0.0, 1.0, depth)) * select(0.10, 0.25, is_light);
        glass_rgb *= 1.0 - contact;
    } else {
        // Subtle internal sheen along ripple crests & active cursor wake.
        let rip_col = select(vec3<f32>(0.78, 0.92, 1.0), vec3<f32>(1.0), is_light);
        glass_rgb = mix(
            glass_rgb,
            rip_col,
            clamp(rip_crest * select(0.18, 0.24, is_light) + cursor_glint * select(0.48, 0.72, is_light), 0.0, 0.32)
        );

        // 5. Total Internal Reflection (TIR) subtle rim darkening at the thick curved edge.
        let tir_band = smoothstep(0.0, 2.2, depth) * (1.0 - smoothstep(2.2, 8.8, depth));
        let tir_str = select(0.20, 0.09, is_light);
        let tir_col = select(vec3<f32>(0.01, 0.02, 0.06), vec3<f32>(0.10, 0.18, 0.32), is_light);
        glass_rgb = mix(glass_rgb, tir_col, tir_band * tir_str);

        // 6. Softened Fresnel sky-light reflection tracing the exact SDF + fused bridge perimeter.
        let fresnel = safe_pow(1.0 - clamp(n.z, 0.0, 1.0), 2.8);
        let fresnel_col = select(vec3<f32>(0.84, 0.93, 1.0), vec3<f32>(1.0), is_light);
        let fresnel_amt = select(0.24, 0.40, is_light);
        glass_rgb = mix(glass_rgb, fresnel_col, clamp(fresnel * fresnel_amt, 0.0, 0.50));

        // 7. Softened Blinn-Phong glossy specular glints (upper-left key light + secondary lower-right rim).
        let view_dir = vec3<f32>(0.0, 0.0, 1.0);
        let l1 = normalize(vec3<f32>(-0.45, -0.65, 0.85));
        let h1 = normalize(l1 + view_dir);
        let spec_sharp = safe_pow(dot(n, h1), 46.0);
        let spec_broad = safe_pow(dot(n, h1), 10.0);

        let l2 = normalize(vec3<f32>(0.55, 0.65, 0.52));
        let h2 = normalize(l2 + view_dir);
        let spec_rim2 = safe_pow(dot(n, h2), 26.0);

        let spec_str = select(0.28, 0.48, is_light);
        let broad_str = select(0.05, 0.095, is_light);
        glass_rgb = glass_rgb + vec3<f32>(1.0) * (spec_sharp * spec_str + spec_broad * broad_str);

        // Focused opposite-side caustic glow hugging the inner bottom-right curve.
        let br_bias = max(dot(grad, normalize(vec2<f32>(0.55, 0.83))), 0.0);
        let br_band = smoothstep(0.0, 2.5, depth) * (1.0 - smoothstep(2.5, 22.0, depth));
        let caustic_col = mix(vec3<f32>(1.0), u.accent.rgb, 0.32);
        let caustic_str = select(0.14, 0.20, is_light);
        glass_rgb = glass_rgb + caustic_col * (br_band * br_bias * caustic_str + spec_rim2 * select(0.08, 0.12, is_light));

        // Upper-left crisp meniscus highlight kissing the outer rounded curve (~30% softer).
        let tl_bias = max(dot(grad, normalize(vec2<f32>(-0.52, -0.85))), 0.0);
        let edge_hair = smoothstep(-2.4, -0.7, d) * (1.0 - smoothstep(-0.7, 0.6, d));
        let top_glint = edge_hair * (0.28 + 0.72 * tl_bias);
        glass_rgb = mix(glass_rgb, vec3<f32>(1.0), top_glint * select(0.20, 0.48, is_light));

        // Subtle hairline outer meniscus definition so edges stay razor-clean on every backdrop.
        let outer_def = smoothstep(-1.1, -0.1, d) * (1.0 - smoothstep(-0.1, 0.75, d));
        let def_col = select(vec3<f32>(0.76, 0.85, 0.98), vec3<f32>(0.16, 0.24, 0.38), is_light);
        glass_rgb = mix(glass_rgb, def_col, outer_def * select(0.18, 0.13, is_light));

    }

    // Composite glass slab premultiplied OVER analytical soft shadow.
    let g_col = clamp(glass_rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let out_a = glass_alpha + sh_alpha * (1.0 - glass_alpha);
    let out_premul = g_col * glass_alpha + sh_rgb * sh_alpha * (1.0 - glass_alpha);
    let out_unpremul = select(vec3<f32>(0.0), out_premul / max(out_a, 0.0001), out_a > 0.0001);

    return finalize_color(out_unpremul, out_a, in.pos.xy);
}
"#;
