use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    Dark,
    Light,
    TokyoNight,
    CatppuccinMocha,
    CatppuccinLatte,
    Dracula,
    Nord,
    GruvboxDark,
    OneDark,
    SolarizedDark,
    SolarizedLight,
    RosePine,
    EverforestDark,
    Kanagawa,
    MonokaiPro,
    GitHubDark,
}

impl ThemeId {
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::Dark,
        ThemeId::Light,
        ThemeId::TokyoNight,
        ThemeId::CatppuccinMocha,
        ThemeId::CatppuccinLatte,
        ThemeId::Dracula,
        ThemeId::Nord,
        ThemeId::GruvboxDark,
        ThemeId::OneDark,
        ThemeId::SolarizedDark,
        ThemeId::SolarizedLight,
        ThemeId::RosePine,
        ThemeId::EverforestDark,
        ThemeId::Kanagawa,
        ThemeId::MonokaiPro,
        ThemeId::GitHubDark,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Dark => "Dark",
            ThemeId::Light => "Light",
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::CatppuccinMocha => "Catppuccin Mocha",
            ThemeId::CatppuccinLatte => "Catppuccin Latte",
            ThemeId::Dracula => "Dracula",
            ThemeId::Nord => "Nord",
            ThemeId::GruvboxDark => "Gruvbox Dark",
            ThemeId::OneDark => "One Dark",
            ThemeId::SolarizedDark => "Solarized Dark",
            ThemeId::SolarizedLight => "Solarized Light",
            ThemeId::RosePine => "Rose Pine",
            ThemeId::EverforestDark => "Everforest Dark",
            ThemeId::Kanagawa => "Kanagawa",
            ThemeId::MonokaiPro => "Monokai Pro",
            ThemeId::GitHubDark => "GitHub Dark",
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeId::Dark => dark_palette(
                rgb(0x0B0E14), rgb(0x3B82F6), rgb(0x8B5CF6), rgb(0x06B6D4),
                rgb(0xF3F6FC), rgb(0xB4BECE), rgb(0x738098),
                rgb(0x5B9BFF), rgb(0x34D399), rgb(0xFBBF24), rgb(0xF87171), rgb(0x38BDF8),
                rgb(0xC084FC), rgb(0x86EFAC), rgb(0xFCD34D), rgb(0x64748B), rgb(0x7DD3FC), rgb(0xF472B6),
            ),
            ThemeId::Light => light_palette(
                rgb(0xEAF0F8), rgb(0x60A5FA), rgb(0xC084FC), rgb(0x2DD4BF),
                rgb(0x0F172A), rgb(0x334155), rgb(0x64748B),
                rgb(0x2563EB), rgb(0x059669), rgb(0xD97706), rgb(0xDC2626), rgb(0x0284C7),
                rgb(0x7C3AED), rgb(0x15803D), rgb(0xB45309), rgb(0x64748B), rgb(0x0369A1), rgb(0xBE185D),
            ),
            ThemeId::TokyoNight => dark_palette(
                rgb(0x1A1B26), rgb(0x7AA2F7), rgb(0xBB9AF7), rgb(0x2AC3DE),
                rgb(0xC0CAF5), rgb(0x9AA5CE), rgb(0x565F89),
                rgb(0x7AA2F7), rgb(0x9ECE6A), rgb(0xE0AF68), rgb(0xF7768E), rgb(0x7DCFFF),
                rgb(0xBB9AF7), rgb(0x9ECE6A), rgb(0xFF9E64), rgb(0x565F89), rgb(0x2AC3DE), rgb(0x7AA2F7),
            ),
            ThemeId::CatppuccinMocha => dark_palette(
                rgb(0x1E1E2E), rgb(0x89B4FA), rgb(0xCBA6F7), rgb(0xF5C2E7),
                rgb(0xCDD6F4), rgb(0xBAC2DE), rgb(0x6C7086),
                rgb(0x89B4FA), rgb(0xA6E3A1), rgb(0xF9E2AF), rgb(0xF38BA8), rgb(0x89DCEB),
                rgb(0xCBA6F7), rgb(0xA6E3A1), rgb(0xFAB387), rgb(0x6C7086), rgb(0x94E2D5), rgb(0x89B4FA),
            ),
            ThemeId::CatppuccinLatte => light_palette(
                rgb(0xEFF1F5), rgb(0x1E66F5), rgb(0x8839EF), rgb(0x04A5E5),
                rgb(0x4C4F69), rgb(0x5C5F77), rgb(0x8C8FA1),
                rgb(0x1E66F5), rgb(0x40A02B), rgb(0xDF8E1D), rgb(0xD20F39), rgb(0x04A5E5),
                rgb(0x8839EF), rgb(0x40A02B), rgb(0xFE640B), rgb(0x8C8FA1), rgb(0x179299), rgb(0x1E66F5),
            ),
            ThemeId::Dracula => dark_palette(
                rgb(0x1E1F29), rgb(0xBD93F9), rgb(0xFF79C6), rgb(0x8BE9FD),
                rgb(0xF8F8F2), rgb(0xCDD0E0), rgb(0x6272A4),
                rgb(0xBD93F9), rgb(0x50FA7B), rgb(0xF1FA8C), rgb(0xFF5555), rgb(0x8BE9FD),
                rgb(0xFF79C6), rgb(0xF1FA8C), rgb(0xBD93F9), rgb(0x6272A4), rgb(0x8BE9FD), rgb(0x50FA7B),
            ),
            ThemeId::Nord => dark_palette(
                rgb(0x242933), rgb(0x88C0D0), rgb(0x81A1C1), rgb(0xB48EAD),
                rgb(0xECEFF4), rgb(0xD8DEE9), rgb(0x7B88A1),
                rgb(0x88C0D0), rgb(0xA3BE8C), rgb(0xEBCB8B), rgb(0xBF616A), rgb(0x81A1C1),
                rgb(0x81A1C1), rgb(0xA3BE8C), rgb(0xB48EAD), rgb(0x616E88), rgb(0x8FBCBB), rgb(0x88C0D0),
            ),
            ThemeId::GruvboxDark => dark_palette(
                rgb(0x1D2021), rgb(0xFABD2F), rgb(0xFE8019), rgb(0x8EC07C),
                rgb(0xEBDBB2), rgb(0xD5C4A1), rgb(0x928374),
                rgb(0xFABD2F), rgb(0xB8BB26), rgb(0xFE8019), rgb(0xFB4934), rgb(0x83A598),
                rgb(0xFB4934), rgb(0xB8BB26), rgb(0xD3869B), rgb(0x928374), rgb(0xFABD2F), rgb(0x8EC07C),
            ),
            ThemeId::OneDark => dark_palette(
                rgb(0x1E222A), rgb(0x61AFEF), rgb(0xC678DD), rgb(0x56B6C2),
                rgb(0xABB2BF), rgb(0x9AA2B1), rgb(0x5C6370),
                rgb(0x61AFEF), rgb(0x98C379), rgb(0xE5C07B), rgb(0xE06C75), rgb(0x56B6C2),
                rgb(0xC678DD), rgb(0x98C379), rgb(0xD19A66), rgb(0x5C6370), rgb(0xE5C07B), rgb(0x61AFEF),
            ),
            ThemeId::SolarizedDark => dark_palette(
                rgb(0x00212B), rgb(0x268BD2), rgb(0x2AA198), rgb(0x6C71C4),
                rgb(0xEEE8D5), rgb(0x93A1A1), rgb(0x657B83),
                rgb(0x268BD2), rgb(0x859900), rgb(0xB58900), rgb(0xDC322F), rgb(0x2AA198),
                rgb(0x859900), rgb(0x2AA198), rgb(0xD33682), rgb(0x586E75), rgb(0xB58900), rgb(0x268BD2),
            ),
            ThemeId::SolarizedLight => light_palette(
                rgb(0xFDF6E3), rgb(0x268BD2), rgb(0x2AA198), rgb(0xCB4B16),
                rgb(0x073642), rgb(0x586E75), rgb(0x839496),
                rgb(0x268BD2), rgb(0x859900), rgb(0xB58900), rgb(0xDC322F), rgb(0x2AA198),
                rgb(0x859900), rgb(0x2AA198), rgb(0xD33682), rgb(0x93A1A1), rgb(0xB58900), rgb(0x268BD2),
            ),
            ThemeId::RosePine => dark_palette(
                rgb(0x191724), rgb(0xC4A7E7), rgb(0xEBBCBA), rgb(0x9CCFD8),
                rgb(0xE0DEF4), rgb(0xB4B0D0), rgb(0x6E6A86),
                rgb(0xC4A7E7), rgb(0x9CCFD8), rgb(0xF6C177), rgb(0xEB6F92), rgb(0x31748F),
                rgb(0x31748F), rgb(0xF6C177), rgb(0xEBBCBA), rgb(0x6E6A86), rgb(0x9CCFD8), rgb(0xC4A7E7),
            ),
            ThemeId::EverforestDark => dark_palette(
                rgb(0x232A2E), rgb(0xA7C080), rgb(0x7FBBB3), rgb(0xDBBC7F),
                rgb(0xD3C6AA), rgb(0xB0B8A8), rgb(0x7A8478),
                rgb(0xA7C080), rgb(0xA7C080), rgb(0xDBBC7F), rgb(0xE67E80), rgb(0x7FBBB3),
                rgb(0xE67E80), rgb(0xA7C080), rgb(0xD699B6), rgb(0x859289), rgb(0xDBBC7F), rgb(0x7FBBB3),
            ),
            ThemeId::Kanagawa => dark_palette(
                rgb(0x16161D), rgb(0x7E9CD8), rgb(0x957FB8), rgb(0x7AA89F),
                rgb(0xDCD7BA), rgb(0xB8B49A), rgb(0x727169),
                rgb(0x7E9CD8), rgb(0x98BB6C), rgb(0xE6C384), rgb(0xE82424), rgb(0x7FB4CA),
                rgb(0x957FB8), rgb(0x98BB6C), rgb(0xD27E99), rgb(0x727169), rgb(0x7AA89F), rgb(0x7E9CD8),
            ),
            ThemeId::MonokaiPro => dark_palette(
                rgb(0x1E1C1E), rgb(0xFF6188), rgb(0xAB9DF2), rgb(0x78DCE8),
                rgb(0xFCFCFA), rgb(0xC1C0C0), rgb(0x727072),
                rgb(0xFFD866), rgb(0xA9DC76), rgb(0xFC9867), rgb(0xFF6188), rgb(0x78DCE8),
                rgb(0xFF6188), rgb(0xFFD866), rgb(0xAB9DF2), rgb(0x727072), rgb(0x78DCE8), rgb(0xA9DC76),
            ),
            ThemeId::GitHubDark => dark_palette(
                rgb(0x0D1117), rgb(0x58A6FF), rgb(0xBC8CFF), rgb(0x3FB950),
                rgb(0xE6EDF3), rgb(0x9EA7B3), rgb(0x6E7681),
                rgb(0x58A6FF), rgb(0x3FB950), rgb(0xD29922), rgb(0xF85149), rgb(0x79C0FF),
                rgb(0xFF7B72), rgb(0xA5D6FF), rgb(0x79C0FF), rgb(0x8B949E), rgb(0xFFA657), rgb(0xD2A8FF),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_light: bool,
    pub bg_base: Color32,
    pub mesh_a: Color32,
    pub mesh_b: Color32,
    pub mesh_c: Color32,
    pub glass_fill: Color32,
    pub glass_fill_strong: Color32,
    pub glass_fill_hover: Color32,
    pub glass_border: Color32,
    pub glass_rim_top: Color32,
    pub glass_rim_inner: Color32,
    pub glass_shadow: Color32,
    pub modal_scrim: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
    pub sql_kw: Color32,
    pub sql_str: Color32,
    pub sql_num: Color32,
    pub sql_comment: Color32,
    pub sql_type: Color32,
    pub sql_func: Color32,
    pub row_odd: Color32,
    pub input_bg: Color32,
    pub divider: Color32,
}

#[allow(clippy::too_many_arguments)]
fn dark_palette(
    bg_base: Color32,
    mesh_a: Color32,
    mesh_b: Color32,
    mesh_c: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    accent: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    info: Color32,
    sql_kw: Color32,
    sql_str: Color32,
    sql_num: Color32,
    sql_comment: Color32,
    sql_type: Color32,
    sql_func: Color32,
) -> Palette {
    Palette {
        is_light: false,
        bg_base,
        mesh_a,
        mesh_b,
        mesh_c,
        glass_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        glass_fill_strong: Color32::from_rgba_unmultiplied(18, 22, 32, 226),
        glass_fill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 34),
        glass_border: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
        glass_rim_top: Color32::from_rgba_unmultiplied(255, 255, 255, 114),
        glass_rim_inner: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
        glass_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 108),
        modal_scrim: Color32::from_rgba_unmultiplied(4, 7, 13, 158),
        text_primary,
        text_secondary,
        text_muted,
        accent,
        accent_soft: with_alpha(accent, 52),
        success,
        warning,
        danger,
        info,
        sql_kw,
        sql_str,
        sql_num,
        sql_comment,
        sql_type,
        sql_func,
        row_odd: Color32::from_rgba_unmultiplied(255, 255, 255, 10),
        input_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 74),
        divider: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
    }
}

#[allow(clippy::too_many_arguments)]
fn light_palette(
    bg_base: Color32,
    mesh_a: Color32,
    mesh_b: Color32,
    mesh_c: Color32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    accent: Color32,
    success: Color32,
    warning: Color32,
    danger: Color32,
    info: Color32,
    sql_kw: Color32,
    sql_str: Color32,
    sql_num: Color32,
    sql_comment: Color32,
    sql_type: Color32,
    sql_func: Color32,
) -> Palette {
    Palette {
        is_light: true,
        bg_base,
        mesh_a,
        mesh_b,
        mesh_c,
        glass_fill: Color32::from_rgba_unmultiplied(255, 255, 255, 152),
        glass_fill_strong: Color32::from_rgba_unmultiplied(250, 252, 255, 240),
        glass_fill_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 208),
        glass_border: Color32::from_rgba_unmultiplied(15, 23, 42, 26),
        glass_rim_top: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
        glass_rim_inner: Color32::from_rgba_unmultiplied(255, 255, 255, 150),
        glass_shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 30),
        modal_scrim: Color32::from_rgba_unmultiplied(15, 23, 42, 88),
        text_primary,
        text_secondary,
        text_muted,
        accent,
        accent_soft: with_alpha(accent, 38),
        success,
        warning,
        danger,
        info,
        sql_kw,
        sql_str,
        sql_num,
        sql_comment,
        sql_type,
        sql_func,
        row_odd: Color32::from_rgba_unmultiplied(15, 23, 42, 8),
        input_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 190),
        divider: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
    }
}

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn apply_egui_theme(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = p.glass_fill_strong;
    visuals.window_stroke = Stroke::new(1.0, p.glass_border);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 22,
        spread: 0,
        color: with_alpha(p.glass_shadow, if p.is_light { 36 } else { 115 }),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: with_alpha(p.glass_shadow, if p.is_light { 32 } else { 105 }),
    };
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.row_odd;
    visuals.override_text_color = Some(p.text_primary);
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    visuals.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.divider);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = p.glass_fill;
    visuals.widgets.inactive.weak_bg_fill = p.glass_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.glass_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(9);

    visuals.widgets.hovered.bg_fill = p.glass_fill_hover;
    visuals.widgets.hovered.weak_bg_fill = p.glass_fill_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.glass_rim_top);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(9);

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(9);

    visuals.widgets.open.bg_fill = p.glass_fill_hover;
    visuals.widgets.open.weak_bg_fill = p.glass_fill_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(9);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.5);
    style.spacing.window_margin = egui::Margin::same(14);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.combo_height = 280.0;
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    ctx.set_global_style(style);
}
