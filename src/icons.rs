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

fn svg_body(icon: Icon) -> &'static str {
    match icon {
        Icon::Logo => r##"<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#60A5FA"/><stop offset="55%" stop-color="#818CF8"/><stop offset="100%" stop-color="#C084FC"/></linearGradient><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.34"/><stop offset="100%" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient></defs><rect x="2" y="2" width="20" height="20" rx="6" fill="url(#g)"/><rect x="2.5" y="2.5" width="19" height="9.5" rx="5.5" fill="url(#s)"/><rect x="2.5" y="2.5" width="19" height="19" rx="5.5" fill="none" stroke="#FFFFFF" stroke-opacity="0.42" stroke-width="0.9"/><ellipse cx="12" cy="8.2" rx="5.2" ry="2.0" fill="none" stroke="#FFFFFF" stroke-width="1.75" stroke-linecap="round"/><path d="M6.8 8.2v7.6c0 1.15 2.33 2.0 5.2 2.0s5.2-.85 5.2-2.0V8.2" fill="none" stroke="#FFFFFF" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/><path d="M6.8 12c0 1.15 2.33 2.0 5.2 2.0s5.2-.85 5.2-2.0" fill="none" stroke="#FFFFFF" stroke-width="1.55" stroke-linecap="round"/>"##,
        Icon::Database => r#"<ellipse cx="12" cy="5.5" rx="7" ry="2.7" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round"/><path d="M5 5.5v13c0 1.5 3.13 2.7 7 2.7s7-1.2 7-2.7v-13" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/><path d="M5 12c0 1.5 3.13 2.7 7 2.7s7-1.2 7-2.7" fill="none" stroke="CURRENT" stroke-width="1.55" stroke-linecap="round"/>"#,
        Icon::Table => r#"<rect x="3" y="4" width="18" height="16" rx="2.2" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M3 9h18M9 9v11M15 9v11M3 14.5h18" fill="none" stroke="CURRENT" stroke-width="1.55" stroke-linecap="round"/>"#,
        Icon::View => r#"<path d="M2.5 12s3.5-6 9.5-6 9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><circle cx="12" cy="12" r="2.75" fill="none" stroke="CURRENT" stroke-width="1.75"/>"#,
        Icon::Index => r#"<path d="M13 3L5 13.5h6l-1 7.5 9-10.5h-6l0-7.5z" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"/>"#,
        Icon::Column => r#"<rect x="3.5" y="4" width="17" height="16" rx="2.2" fill="none" stroke="CURRENT" stroke-width="1.75" stroke-linejoin="round"/><path d="M9.2 4v16M14.8 4v16" fill="none" stroke="CURRENT" stroke-width="1.55" stroke-linecap="round"/>"#,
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
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}</svg>"#,
        svg_body(Icon::Logo)
    );
    let size = 64u32;
    let rgba = render_svg_rgba(&svg, size)?;
    // Confirm roundtrip with `image` crate for window icon validity
    let img = image::RgbaImage::from_raw(size, size, rgba)?;
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: size,
        height: size,
    })
}

pub struct IconCache {
    textures: HashMap<(Icon, u32, Color32), TextureHandle>,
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
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, icon: Icon, px: u32, color: Color32) -> Option<&TextureHandle> {
        let key_color = if icon == Icon::Logo { Color32::WHITE } else { color };
        let key = (icon, px, key_color);
        if !self.textures.contains_key(&key) {
            let hex = format!("#{:02X}{:02X}{:02X}", key_color.r(), key_color.g(), key_color.b());
            let body = svg_body(icon).replace("CURRENT", &hex);
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>"#
            );
            let rgba = render_svg_rgba(&svg, px)?;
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
        let cr = egui::CornerRadius::same(8);
        if resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(
                rect,
                cr,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 44),
            );
            ui.painter().rect_stroke(
                rect,
                cr,
                egui::Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 85),
                ),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                cr,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26),
            );
            ui.painter().rect_stroke(
                rect,
                cr,
                egui::Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 52),
                ),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(tex) = self.get(ui.ctx(), icon, px, color) {
            let img_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(size));
            ui.painter().image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        resp.on_hover_text(tooltip)
    }
}
