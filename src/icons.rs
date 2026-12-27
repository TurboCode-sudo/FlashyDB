use std::collections::HashMap;

use eframe::egui::{self, Color32, ColorImage, Sense, TextureHandle, TextureOptions, Vec2};
use resvg::tiny_skia::Pixmap;
use resvg::usvg::{Options, Resolvers, Transform, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Logo,
    Database,
    Table,
    View,
    Index,
    Column,
    Key,
    Link,
    Folder,
    Plus,
    Trash,
    Refresh,
    Save,
    Code,
    Export,
    Filter,
    X,
    Lock,
    Unlock,
    Palette,
    Console,
    SqlFile,
    Plug,
    Unplug,
    Info,
    Copy,
}

fn logo_svg() -> &'static str {
    include_str!("../assets/flashydb-logo.svg")
}

fn svg_body(icon: Icon) -> &'static str {
    match icon {
        Icon::Logo => "",
        Icon::Database => r#"<ellipse cx="12" cy="5.5" rx="7.5" ry="2.8" fill="CURRENT" fill-opacity="0.14" stroke="CURRENT" stroke-width="1.65" stroke-linecap="round"/><path d="M4.5 5.5v13c0 1.55 3.36 2.8 7.5 2.8s7.5-1.25 7.5-2.8v-13" fill="none" stroke="CURRENT" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"/><path d="M4.5 9.8c0 1.55 3.36 2.8 7.5 2.8s7.5-1.25 7.5-2.8" fill="none" stroke="CURRENT" stroke-width="1.45" stroke-linecap="round"/><path d="M4.5 14.1c0 1.55 3.36 2.8 7.5 2.8s7.5-1.25 7.5-2.8" fill="none" stroke="CURRENT" stroke-width="1.45" stroke-linecap="round"/>"#,
        Icon::Table => r#"<path d="M3 7a3 3 0 0 1 3-3h12a3 3 0 0 1 3 3v2H3V7z" fill="CURRENT" fill-opacity="0.18"/><rect x="3" y="4" width="18" height="16" rx="3" fill="none" stroke="CURRENT" stroke-width="1.65" stroke-linejoin="round"/><path d="M3 9h18" fill="none" stroke="CURRENT" stroke-width="1.5" stroke-linecap="round"/><path d="M3 14.5h18M9 9v11M15 9v11" fill="none" stroke="CURRENT" stroke-width="1.35" stroke-opacity="0.65" stroke-linecap="round"/>"#,
        Icon::View => r#"<path d="M2.5 12s3.5-6 9.5-6 9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><circle cx="12" cy="12" r="2.75" fill="none" stroke="CURRENT" stroke-width="1.75"/>"#,
        Icon::Index => r#"<path d="M5.5 8.1v2.55M5.5 13.35v2.8" fill="none" stroke="CURRENT" stroke-width="1.25" stroke-opacity="0.35" stroke-linecap="round"/><circle cx="5.5" cy="6.5" r="1.65" fill="CURRENT"/><circle cx="5.5" cy="12" r="1.35" fill="none" stroke="CURRENT" stroke-width="1.5" stroke-opacity="0.82"/><circle cx="5.5" cy="17.5" r="1.35" fill="none" stroke="CURRENT" stroke-width="1.5" stroke-opacity="0.65"/><path d="M10 6.5h9.5" fill="none" stroke="CURRENT" stroke-width="1.85" stroke-linecap="round"/><path d="M10 12h6.8" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-opacity="0.82" stroke-linecap="round"/><path d="M10 17.5h4.2" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-opacity="0.65" stroke-linecap="round"/>"#,
        Icon::Column => r#"<rect x="3" y="4" width="18" height="16" rx="2.8" fill="none" stroke="CURRENT" stroke-width="1.45" stroke-opacity="0.40" stroke-linejoin="round"/><path d="M3 9.3h5.8M15.2 9.3H21M3 14.7h5.8M15.2 14.7H21" fill="none" stroke="CURRENT" stroke-width="1.2" stroke-opacity="0.30" stroke-linecap="round"/><rect x="8.8" y="3.5" width="6.4" height="17" rx="1.8" fill="CURRENT" fill-opacity="0.26" stroke="CURRENT" stroke-width="1.7" stroke-linejoin="round"/><path d="M8.8 9.3h6.4" fill="none" stroke="CURRENT" stroke-width="1.35" stroke-opacity="0.55" stroke-linecap="round"/>"#,
        Icon::Key => r#"<circle cx="8" cy="15" r="3.5" fill="none" stroke="CURRENT" stroke-width="1.75"/><path d="M10.7 12.3L19 4M15.5 7.5l2.5 2.5M18 5l2.5 2.5" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Link => r#"<path d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1.5 1.5" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/><path d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1.5-1.5" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Folder => r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Plus => r#"<path d="M12 5v14M5 12h14" fill="none" stroke="CURRENT" stroke-width="1.9" stroke-linecap="round"/>"#,
        Icon::Trash => r#"<path d="M4 7h16M9 7V4.5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1V7M6.5 7l.8 12.5a1.5 1.5 0 0 0 1.5 1.4h6.4a1.5 1.5 0 0 0 1.5-1.4L17.5 7M10 11v6M14 11v6" fill="none" stroke="CURRENT" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Refresh => r#"<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Save => r#"<path d="M5 4h11l3 3v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M8 4v5h7V4M8 20v-6h8v6" fill="none" stroke="CURRENT" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Code => r#"<path d="M8 8l-4 4 4 4M16 8l4 4-4 4M13.5 5l-3 14" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Export => r#"<path d="M12 4v11M8 8l4-4 4 4M5 16v3a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-3" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Filter => r#"<path d="M4 5h16l-6 7.5V19l-4-2v-4.5L4 5z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::X => r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11" fill="none" stroke="CURRENT" stroke-width="1.9" stroke-linecap="round"/>"#,
        Icon::Lock => r#"<rect x="5" y="11" width="14" height="9" rx="2.2" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M8 11V8a4 4 0 0 1 8 0v3" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round"/>"#,
        Icon::Unlock => r#"<rect x="5" y="11" width="14" height="9" rx="2.2" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M8 11V8a4 4 0 0 1 7.6-1.7" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round"/>"#,
        Icon::Palette => r#"<path d="M12 3a9 9 0 1 0 0 18h1.2a2 2 0 0 0 1.4-3.4 1.6 1.6 0 0 1 1.1-2.7H18a3 3 0 0 0 3-3c0-5-4-8.9-9-8.9z" fill="none" stroke="CURRENT" stroke-width="1.7" stroke-linejoin="round"/><circle cx="7.5" cy="11" r="1.2" fill="CURRENT"/><circle cx="10.5" cy="7.5" r="1.2" fill="CURRENT"/><circle cx="15" cy="8" r="1.2" fill="CURRENT"/>"#,
        Icon::Console => r#"<rect x="3" y="4" width="18" height="16" rx="2.2" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M7.5 9.5l3 2.5-3 2.5M12.5 14.5h4" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::SqlFile => r#"<path d="M6 3h8l5 5v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M14 3v5h5M8.5 13h7M8.5 16.5h4.5" fill="none" stroke="CURRENT" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Plug => r#"<path d="M9 3v5M15 3v5M6.5 8h11v3a5.5 5.5 0 0 1-11 0V8zM12 16.5V21" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Unplug => r#"<path d="M9 4l6 6M15 4l-6 6M6 14h4v2a2 2 0 0 0 4 0v-2h4M12 18v3" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Info => r#"<circle cx="12" cy="12" r="9" fill="none" stroke="CURRENT" stroke-width="1.75"/><path d="M12 11v5M12 7.8v.2" fill="none" stroke="CURRENT" stroke-width="1.9" stroke-linecap="round"/>"#,
        Icon::Copy => r#"<rect x="9" y="9" width="11" height="11" rx="2" fill="none" stroke="CURRENT" stroke-width="1.7" stroke-linejoin="round"/><path d="M5 15V6a2 2 0 0 1 2-2h9" fill="none" stroke="CURRENT" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
    }
}

pub fn render_svg_rgba(svg: &str, size: u32) -> Option<Vec<u8>> {
    let opt = Options::default();
    let tree = Tree::from_str(svg, &opt, &Resolvers::default()).ok()?;
    let mut pixmap = Pixmap::new(size, size)?;
    let tw = tree.size().width().max(1.0);
    let th = tree.size().height().max(1.0);
    let sx = size as f32 / tw;
    let sy = size as f32 / th;
    resvg::render(&tree, Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    Some(pixmap.take())
}

pub fn app_window_icon() -> Option<egui::IconData> {
    let size = 128u32;
    let rgba = render_svg_rgba(logo_svg(), size)?;
    // Confirm roundtrip with `image` crate for window icon validity
    let img = image::RgbaImage::from_raw(size, size, rgba)?;
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: size,
        height: size,
    })
}

fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn hex_rgb(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

fn themed_logo_svg(p: &crate::theme::Palette) -> String {
    let (
        bg_top, bg_mid, bg_bot,
        glow_a, glow_a_op,
        glow_b, glow_b_op,
        top_wash_op,
        rim_a, rim_a_op,
        rim_mid, rim_mid_op,
        rim_b, rim_b_op,
        bot_a, bot_b, bot_op,
        mid_a, mid_b, mid_op,
        top_a, top_b, top_c,
        top_stroke_op,
        cutout,
        spark_mid, spark_bot,
    ) = if p.is_light {
        (
            mix_color(Color32::WHITE, p.bg_base, 0.25),
            mix_color(p.bg_base, p.accent, 0.08),
            mix_color(p.bg_base, p.mesh_b, 0.16),
            p.mesh_a, 0.30,
            p.mesh_b, 0.28,
            0.35,
            mix_color(p.accent, p.text_primary, 0.08), 0.38,
            p.accent, 0.20,
            mix_color(p.mesh_b, p.text_primary, 0.10), 0.30,
            mix_color(p.mesh_b, p.accent, 0.35),
            mix_color(p.mesh_c, p.accent, 0.45), 0.54,
            mix_color(p.accent, p.mesh_a, 0.30),
            mix_color(p.accent, p.mesh_b, 0.40), 0.76,
            mix_color(p.accent, Color32::WHITE, 0.28),
            p.accent,
            mix_color(p.accent, p.text_primary, 0.16),
            0.55,
            mix_color(Color32::WHITE, p.bg_base, 0.32),
            mix_color(Color32::WHITE, p.accent, 0.14),
            mix_color(p.accent, p.mesh_c, 0.30),
        )
    } else {
        (
            mix_color(mix_color(p.bg_base, p.accent, 0.22), Color32::WHITE, 0.06),
            mix_color(p.bg_base, Color32::BLACK, 0.16),
            mix_color(p.bg_base, Color32::BLACK, 0.36),
            p.mesh_a, 0.42,
            p.mesh_b, 0.44,
            0.18,
            mix_color(p.accent, Color32::WHITE, 0.65), 0.70,
            p.accent, 0.28,
            mix_color(p.mesh_b, Color32::WHITE, 0.40), 0.46,
            mix_color(p.mesh_a, p.accent, 0.45),
            mix_color(p.mesh_b, p.accent, 0.30), 0.62,
            mix_color(p.accent, p.mesh_a, 0.35),
            mix_color(p.mesh_b, p.accent, 0.42), 0.82,
            mix_color(p.accent, Color32::WHITE, 0.68),
            p.accent,
            mix_color(p.accent, p.mesh_b, 0.32),
            0.72,
            mix_color(p.bg_base, Color32::BLACK, 0.20),
            mix_color(p.accent, Color32::WHITE, 0.72),
            mix_color(p.accent, p.mesh_c, 0.32),
        )
    };

    let bg_top = hex_rgb(bg_top);
    let bg_mid = hex_rgb(bg_mid);
    let bg_bot = hex_rgb(bg_bot);
    let glow_a = hex_rgb(glow_a);
    let glow_b = hex_rgb(glow_b);
    let rim_a = hex_rgb(rim_a);
    let rim_mid = hex_rgb(rim_mid);
    let rim_b = hex_rgb(rim_b);
    let bot_a = hex_rgb(bot_a);
    let bot_b = hex_rgb(bot_b);
    let mid_a = hex_rgb(mid_a);
    let mid_b = hex_rgb(mid_b);
    let top_a = hex_rgb(top_a);
    let top_b = hex_rgb(top_b);
    let top_c = hex_rgb(top_c);
    let cutout = hex_rgb(cutout);
    let spark_mid = hex_rgb(spark_mid);
    let spark_bot = hex_rgb(spark_bot);

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128" fill="none">
  <defs>
    <clipPath id="sqClip">
      <path d="M40 6 H88 C108 6 122 20 122 40 V88 C122 108 108 122 88 122 H40 C20 122 6 108 6 88 V40 C6 20 20 6 40 6 Z"/>
    </clipPath>
    <linearGradient id="bgGrad" x1="12" y1="6" x2="116" y2="122" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="{bg_top}"/>
      <stop offset="52%" stop-color="{bg_mid}"/>
      <stop offset="100%" stop-color="{bg_bot}"/>
    </linearGradient>
    <radialGradient id="glowA" cx="22%" cy="18%" r="64%">
      <stop offset="0%" stop-color="{glow_a}" stop-opacity="{glow_a_op}"/>
      <stop offset="100%" stop-color="{glow_a}" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="glowB" cx="82%" cy="84%" r="66%">
      <stop offset="0%" stop-color="{glow_b}" stop-opacity="{glow_b_op}"/>
      <stop offset="100%" stop-color="{glow_b}" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="topWash" x1="64" y1="6" x2="64" y2="54" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="{top_wash_op}"/>
      <stop offset="100%" stop-color="#FFFFFF" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="rimGrad" x1="14" y1="6" x2="114" y2="122" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="{rim_a}" stop-opacity="{rim_a_op}"/>
      <stop offset="48%" stop-color="{rim_mid}" stop-opacity="{rim_mid_op}"/>
      <stop offset="100%" stop-color="{rim_b}" stop-opacity="{rim_b_op}"/>
    </linearGradient>
    <linearGradient id="tierBot" x1="28" y1="74" x2="100" y2="102" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="{bot_a}" stop-opacity="{bot_op}"/>
      <stop offset="100%" stop-color="{bot_b}" stop-opacity="{bot_op}"/>
    </linearGradient>
    <linearGradient id="tierMid" x1="28" y1="53" x2="100" y2="81" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="{mid_a}" stop-opacity="{mid_op}"/>
      <stop offset="100%" stop-color="{mid_b}" stop-opacity="{mid_op}"/>
    </linearGradient>
    <linearGradient id="tierTop" x1="28" y1="30" x2="100" y2="60" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="{top_a}"/>
      <stop offset="50%" stop-color="{top_b}"/>
      <stop offset="100%" stop-color="{top_c}"/>
    </linearGradient>
    <linearGradient id="sparkGrad" x1="72" y1="18" x2="56" y2="108" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#FFFFFF"/>
      <stop offset="55%" stop-color="{spark_mid}"/>
      <stop offset="100%" stop-color="{spark_bot}"/>
    </linearGradient>
  </defs>
  <g clip-path="url(#sqClip)">
    <rect x="6" y="6" width="116" height="116" fill="url(#bgGrad)"/>
    <rect x="6" y="6" width="116" height="116" fill="url(#glowA)"/>
    <rect x="6" y="6" width="116" height="116" fill="url(#glowB)"/>
    <rect x="6" y="6" width="116" height="50" fill="url(#topWash)"/>
  </g>
  <path d="M40 6.75 H88 C107.6 6.75 121.25 20.4 121.25 40 V88 C121.25 107.6 107.6 121.25 88 121.25 H40 C20.4 121.25 6.75 107.6 6.75 88 V40 C6.75 20.4 20.4 6.75 40 6.75 Z" stroke="url(#rimGrad)" stroke-width="1.5"/>
  <path d="M61.6 71.2 C63.1 70.5 64.9 70.5 66.4 71.2 L97.6 84.8 C100.3 86 100.3 89.2 97.6 90.4 L66.4 104 C64.9 104.7 63.1 104.7 61.6 104 L30.4 90.4 C27.7 89.2 27.7 86 30.4 84.8 Z" fill="url(#tierBot)" stroke="#FFFFFF" stroke-opacity="0.24" stroke-width="1"/>
  <path d="M61.6 50.6 C63.1 49.9 64.9 49.9 66.4 50.6 L97.6 64.2 C100.3 65.4 100.3 68.6 97.6 69.8 L66.4 83.4 C64.9 84.1 63.1 84.1 61.6 83.4 L30.4 69.8 C27.7 68.6 27.7 65.4 30.4 64.2 Z" fill="url(#tierMid)" stroke="#FFFFFF" stroke-opacity="0.38" stroke-width="1.1"/>
  <path d="M61.6 29.8 C63.1 29.1 64.9 29.1 66.4 29.8 L97.6 43.4 C100.3 44.6 100.3 47.8 97.6 49 L66.4 62.6 C64.9 63.3 63.1 63.3 61.6 62.6 L30.4 49 C27.7 47.8 27.7 44.6 30.4 43.4 Z" fill="url(#tierTop)" stroke="#FFFFFF" stroke-opacity="{top_stroke_op}" stroke-width="1.2"/>
  <path d="M72.5 22.5 L46.5 62.5 H62.5 L55 104.5 L82 61.5 H66 Z" fill="{cutout}" stroke="{cutout}" stroke-width="4.2" stroke-linejoin="round"/>
  <path d="M72.5 22.5 L46.5 62.5 H62.5 L55 104.5 L82 61.5 H66 Z" fill="url(#sparkGrad)"/>
</svg>"##
    )
}

pub struct IconCache {
    textures: HashMap<(Icon, u32, Color32), TextureHandle>,
    logo_textures: HashMap<(u32, Color32, Color32), TextureHandle>,
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            logo_textures: HashMap::new(),
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, icon: Icon, px: u32, color: Color32) -> Option<&TextureHandle> {
        let key_color = if icon == Icon::Logo { Color32::WHITE } else { color };
        let key = (icon, px, key_color);
        if !self.textures.contains_key(&key) {
            let hex = hex_rgb(key_color);
            let rgba = if icon == Icon::Logo {
                render_svg_rgba(logo_svg(), px)?
            } else {
                let body = svg_body(icon).replace("CURRENT", &hex);
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#
                );
                render_svg_rgba(&svg, px)?
            };
            let img = ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba);
            let handle = ctx.load_texture(
                format!("icon_{icon:?}_{px}_{hex}"),
                img,
                TextureOptions::LINEAR,
            );
            self.textures.insert(key, handle);
        }
        self.textures.get(&key)
    }

    pub fn show(&mut self, ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) {
        let px = ((size * ui.ctx().pixels_per_point()).ceil() as u32).clamp(16, 128);
        if let Some(tex) = self.get(ui.ctx(), icon, px, color) {
            ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(size)));
        }
    }

    pub fn show_logo(&mut self, ui: &mut egui::Ui, size: f32, p: &crate::theme::Palette) {
        let px = ((size * ui.ctx().pixels_per_point()).ceil() as u32).clamp(16, 128);
        let key = (px, p.accent, p.bg_base);
        if !self.logo_textures.contains_key(&key) {
            let svg = themed_logo_svg(p);
            if let Some(rgba) = render_svg_rgba(&svg, px) {
                let img = ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba);
                let name = format!(
                    "icon_logo_{px}_{}_{}",
                    hex_rgb(p.accent),
                    hex_rgb(p.bg_base)
                );
                let handle = ui.ctx().load_texture(name, img, TextureOptions::LINEAR);
                self.logo_textures.insert(key, handle);
            }
        }
        if let Some(tex) = self.logo_textures.get(&key) {
            ui.add(egui::Image::new(tex).fit_to_exact_size(Vec2::splat(size)));
        }
    }

    pub fn button(
        &mut self,
        ui: &mut egui::Ui,
        icon: Icon,
        size: f32,
        color: Color32,
        tooltip: &str,
    ) -> egui::Response {
        let px = ((size * ui.ctx().pixels_per_point()).ceil() as u32).clamp(16, 128);
        let pad = 5.5;
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size + pad * 2.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let t_hover = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.13);
        let t_press = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("prs"), resp.is_pointer_button_down_on(), 0.08);
        let cr = egui::CornerRadius::same(12);
        let bg_a = (t_hover * 26.0 + t_press * 22.0).clamp(0.0, 255.0) as u8;
        let bd_a = (t_hover * 52.0 + t_press * 38.0).clamp(0.0, 255.0) as u8;
        if bg_a > 0 {
            ui.painter().rect_filled(
                rect,
                cr,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), bg_a),
            );
            let inner = rect.shrink(1.0);
            let top_rect = egui::Rect::from_min_max(
                inner.min,
                egui::pos2(inner.max.x, inner.center().y + 0.5),
            );
            let gloss_a = (t_hover * 26.0 * (1.0 - t_press * 0.5)).clamp(0.0, 255.0) as u8;
            if gloss_a > 0 {
                ui.painter().rect_filled(
                    top_rect,
                    egui::CornerRadius { nw: 11, ne: 11, sw: 3, se: 3 },
                    Color32::from_rgba_unmultiplied(255, 255, 255, gloss_a),
                );
            }
            ui.painter().rect_stroke(
                rect,
                cr,
                egui::Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), bd_a),
                ),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(tex) = self.get(ui.ctx(), icon, px, color) {
            let scale = 1.0 + t_hover * 0.07 - t_press * 0.10;
            let img_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(size * scale));
            let tint_a = (224.0 + t_hover * 31.0 - t_press * 16.0).clamp(0.0, 255.0) as u8;
            let tint = Color32::from_rgba_unmultiplied(255, 255, 255, tint_a);
            ui.painter().image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                tint,
            );
        }
        resp.on_hover_text(tooltip)
    }
}
