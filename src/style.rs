//! Material and interaction tokens. Themes remain the only source of hues.
use eframe::egui::{self, Color32, Stroke, StrokeKind, epaint::Shadow};
use serde::{Deserialize, Serialize};

use crate::theme::{Palette, ThemeId, with_alpha};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StyleId {
    LiquidGlass,
    #[default]
    #[serde(other)]
    Standard,
}

#[derive(Clone, Copy, Debug)]
pub struct StyleTokens {
    pub id: StyleId,
    pub panel_radius: u8,
    pub menu_radius: u8,
    pub inset_radius: u8,
    pub control_radius: u8,
    pub note_radius: u8,
    pub tab_radius: u8,
    pub row_radius: u8,
    pub badge_radius: u8,
    pub hover_time: f32,
}

impl StyleTokens {
    pub const PRESS_TIME: f32 = 0.09;

    pub const STANDARD: Self = Self {
        id: StyleId::Standard,
        panel_radius: 20,
        menu_radius: 16,
        inset_radius: 14,
        control_radius: 12,
        note_radius: 10,
        tab_radius: 8,
        row_radius: 6,
        badge_radius: 4,
        hover_time: 0.16,
    };

    const LIQUID: Self = Self {
        id: StyleId::LiquidGlass,
        panel_radius: 26,
        menu_radius: 18,
        inset_radius: 18,
        control_radius: 16,
        note_radius: 13,
        tab_radius: 12,
        row_radius: 9,
        badge_radius: 7,
        hover_time: 0.18,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct Optics {
    pub liquid: bool,
    pub tint: Color32,
    pub opacity: f32,
    pub blur: f32,
    pub elevation: f32,
    pub shadow: f32,
    pub specular: f32,
}

impl StyleId {
    pub fn resolve(self, theme: ThemeId) -> Palette {
        let mut p = theme.palette();
        if self == Self::Standard {
            return p;
        }

        p.style = StyleTokens::LIQUID;
        let light = p.is_light;
        let paper = if light {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let ink = if light {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        let tint = p
            .bg_base
            .lerp_to_gamma(paper, 0.36)
            .lerp_to_gamma(p.accent, 0.055);
        p.glass_fill_strong = with_alpha(tint, 245);
        p.glass_fill = with_alpha(Color32::WHITE, if light { 134 } else { 22 });
        p.glass_fill_hover = with_alpha(tint.lerp_to_gamma(p.accent, 0.15), 188);
        p.input_bg = with_alpha(p.bg_base.lerp_to_gamma(paper, 0.42), 158);
        p.glass_border = with_alpha(ink, if light { 51 } else { 65 });
        p.glass_rim_top = Color32::from_white_alpha(if light { 246 } else { 132 });
        p.glass_rim_inner = Color32::from_white_alpha(if light { 102 } else { 28 });
        p.glass_shadow = Color32::from_black_alpha(if light { 48 } else { 116 });
        p.modal_scrim = Color32::from_black_alpha(if light { 74 } else { 150 });
        p.divider = with_alpha(ink, if light { 36 } else { 43 });
        p.row_odd = with_alpha(p.accent, 11);
        p.accent_soft = with_alpha(p.accent, 25);

        // Reserve headroom for the wave, cursor sheen and tinted controls.
        let backdrop = tint.lerp_to_gamma(ink, 0.24);
        for color in [
            &mut p.text_primary,
            &mut p.text_secondary,
            &mut p.text_muted,
            &mut p.accent,
            &mut p.success,
            &mut p.warning,
            &mut p.danger,
            &mut p.info,
            &mut p.sql_kw,
            &mut p.sql_str,
            &mut p.sql_num,
            &mut p.sql_comment,
            &mut p.sql_type,
            &mut p.sql_func,
        ] {
            let original = *color;
            for step in 1..=20 {
                if contrast(*color, backdrop) >= 4.5 {
                    break;
                }
                *color = original.lerp_to_gamma(ink, step as f32 / 20.0);
            }
        }
        p
    }
}

impl Palette {
    pub fn liquid(&self) -> bool {
        self.style.id == StyleId::LiquidGlass
    }

    pub fn optics(&self, modal: bool) -> Optics {
        let light = self.is_light;
        let liquid = self.liquid();
        let tint = if liquid {
            self.glass_fill_strong.to_opaque()
        } else if light {
            Color32::from_rgb(249, 252, 255).lerp_to_gamma(self.bg_base, 0.28)
        } else {
            self.bg_base.lerp_to_gamma(self.mesh_a, 0.12)
        };
        let (opacity, blur, elevation, shadow) = match (self.style.id, modal) {
            (StyleId::Standard, false) => (
                if light { 0.38 } else { 0.42 },
                0.0072,
                5.5,
                if light { 0.13 } else { 0.32 },
            ),
            (StyleId::Standard, true) => (
                if light { 0.64 } else { 0.68 },
                0.0135,
                10.0,
                if light { 0.24 } else { 0.50 },
            ),
            (StyleId::LiquidGlass, false) => (0.56, 0.032, 6.5, if light { 0.21 } else { 0.44 }),
            (StyleId::LiquidGlass, true) => (0.84, 0.048, 12.0, if light { 0.32 } else { 0.60 }),
        };
        Optics {
            liquid,
            tint,
            opacity,
            blur,
            elevation,
            shadow,
            specular: self.glass_rim_top.a() as f32 / 255.0,
        }
    }

    pub fn shadow(&self, elevation: i8, blur: u8) -> Shadow {
        Shadow {
            offset: [0, elevation],
            blur,
            spread: 0,
            color: self.glass_shadow,
        }
    }

    pub fn focus_ring(&self, ctx: &egui::Context) {
        let Some(id) = ctx.memory(|m| m.focused()) else {
            return;
        };
        let Some(r) = ctx.read_response(id) else {
            return;
        };
        if !r.has_focus() || !r.enabled() || !r.interact_rect.is_positive() {
            return;
        }
        let rect = r.interact_rect.expand(2.0);
        let painter = ctx.layer_painter(r.layer_id);
        let radius = self.style.tab_radius.min((rect.height() * 0.5) as u8);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(4.0, self.bg_base),
            StrokeKind::Middle,
        );
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(2.0, self.accent),
            StrokeKind::Middle,
        );
    }
}

fn luminance(color: Color32) -> f32 {
    let c = egui::Rgba::from(color);
    0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
}

pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::SessionState, theme::contrast_text};

    #[test]
    fn style_round_trips_independently_and_old_sessions_still_load() {
        let session = SessionState {
            theme: ThemeId::NordLight,
            style: StyleId::LiquidGlass,
            ..Default::default()
        };
        let mut json = serde_json::to_value(&session).unwrap();
        let restored: SessionState = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(restored.style, StyleId::LiquidGlass);
        assert_eq!(restored.theme, session.theme);
        json.as_object_mut().unwrap().remove("style");
        let mut future = json.clone();
        future["style"] = "FutureStyle".into();
        for value in [json, future] {
            let old: SessionState = serde_json::from_value(value).unwrap();
            assert_eq!(old.style, StyleId::Standard);
            assert_eq!(old.theme, session.theme);
            assert_eq!(old.tabs[0].sql, session.tabs[0].sql);
        }
    }

    #[test]
    fn contrast_on_composited_glass_across_themes() {
        for &theme in ThemeId::ALL {
            let p = StyleId::LiquidGlass.resolve(theme);
            for color in [p.accent, p.success, theme.palette().accent] {
                assert!(contrast(contrast_text(color), color) >= 4.5, "{theme:?}");
            }
            for modal in [false, true] {
                let optics = p.optics(modal);
                for mesh in [p.mesh_a, p.mesh_b, p.mesh_c] {
                    let wave = p.bg_base.lerp_to_gamma(mesh, 0.35);
                    let panel = wave.lerp_to_gamma(optics.tint, optics.opacity);
                    let input = panel.blend(p.input_bg);
                    for bg in [
                        panel,
                        input,
                        input.blend(p.row_odd),
                        panel.blend(p.glass_fill_hover),
                        panel.blend(p.accent_soft),
                    ] {
                        for fg in [
                            p.text_primary,
                            p.text_secondary,
                            p.text_muted,
                            p.accent,
                            p.success,
                            p.warning,
                            p.info,
                            p.danger,
                        ] {
                            assert!(
                                contrast(fg, bg) >= 4.5,
                                "{theme:?}: {fg:?} on {bg:?} = {}",
                                contrast(fg, bg)
                            );
                        }
                    }
                    for token in [
                        p.sql_kw,
                        p.sql_comment,
                        p.sql_num,
                        p.sql_func,
                        p.sql_str,
                        p.sql_type,
                    ] {
                        assert!(contrast(token, input) >= 4.5, "{theme:?}");
                    }
                }
            }
        }
    }
}
