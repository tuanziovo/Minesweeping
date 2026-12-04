use crate::models::{AppearanceMode, NumberPaletteKind, ThemeState};
use egui::Color32;

pub const THEME_PRESETS: [(&str, &str, &str); 12] = [
    ("default", "经典紫", "#6750A4"),
    ("ocean", "海洋蓝", "#1E88E5"),
    ("forest", "森林绿", "#2E7D32"),
    ("sakura", "樱花粉", "#D81B60"),
    ("sunset", "日落橙", "#EF6C00"),
    ("mint", "薄荷青", "#00897B"),
    ("indigo", "靛蓝", "#3949AB"),
    ("coffee", "咖啡棕", "#6D4C41"),
    ("ruby", "宝石红", "#C62828"),
    ("slate", "石墨灰", "#607D8B"),
    ("lime", "青柠", "#689F38"),
    ("sky", "天空", "#039BE5"),
];

#[derive(Debug, Clone)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub on_bg: Color32,
    pub surface0: Color32,
    pub surface1: Color32,
    pub surface2: Color32,
    pub surface3: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub hidden: Color32,
    pub hover: Color32,
    pub open: Color32,
    pub flagged_bg: Color32,
    pub question_bg: Color32,
    pub mine_bg: Color32,
    pub mine_fg: Color32,
    pub boom: Color32,
    pub wrong: Color32,
    pub error: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub accent: Color32,
    pub accent_ring: Color32,
    pub flag: Color32,
    pub border: Color32,
    pub numbers: [Color32; 9],
}

pub fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

fn hex_to_hs(hex: &str) -> (f32, f32) {
    let [r8, g8, b8] = parse_hex(hex).unwrap_or([0x67, 0x50, 0xA4]);
    let (r, g, b) = (r8 as f32 / 255.0, g8 as f32 / 255.0, b8 as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) * 0.5;
    let h = if d == 0.0 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        ((g - b) / d) % 6.0
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let hue = (60.0 * h + 360.0) % 360.0;
    let sat = if d == 0.0 {
        0.0
    } else {
        (d / (1.0 - (2.0 * l - 1.0).abs())) * 100.0
    };
    (hue, sat)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let l = l / 100.0;
    let a = (s / 100.0) * l.min(1.0 - l);
    let f = |n: f32| -> f32 {
        let k = (n + h / 30.0) % 12.0;
        255.0 * (l - a * (-1.0_f32).max((k - 3.0).min(9.0 - k).min(1.0)))
    };
    [f(0.0), f(8.0), f(4.0)]
}

pub fn hsl_to_color32(h: f32, s: f32, l: f32) -> Color32 {
    let [r, g, b] = hsl_to_rgb(h, s, l);
    Color32::from_rgb(r.round() as u8, g.round() as u8, b.round() as u8)
}

fn lum(rgb: [f32; 3]) -> f32 {
    let ch = |v: f32| -> f32 {
        let v = v / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(rgb[0]) + 0.7152 * ch(rgb[1]) + 0.0722 * ch(rgb[2])
}

fn contrast_ratio(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (la, lb) = (lum(a), lum(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn active_hex(state: &ThemeState) -> &str {
    if let Some(ref c) = state.custom_hex {
        if parse_hex(c).is_some() {
            return c.as_str();
        }
    }
    for (id, _, hex) in THEME_PRESETS {
        if id == state.preset {
            return hex;
        }
    }
    "#6750A4"
}

fn number_colors(kind: NumberPaletteKind, dark: bool) -> [Color32; 9] {
    let hexes: [&str; 8] = match (kind, dark) {
        (NumberPaletteKind::Classic, false) => [
            "#1E64D8", "#228B22", "#D93025", "#6B21A8", "#B45309", "#0D9488", "#374151", "#6B7280",
        ],
        (NumberPaletteKind::Classic, true) => [
            "#7BB3FF", "#6EE787", "#FF7B72", "#D2A8FF", "#F2CC60", "#56D4DD", "#D1D5DB", "#9CA3AF",
        ],
        (NumberPaletteKind::Colorblind, false) => [
            "#0072B2", "#007A5A", "#D55E00", "#8E3B8E", "#B07A00", "#00829B", "#333333", "#6B6B6B",
        ],
        (NumberPaletteKind::Colorblind, true) => [
            "#56B4E9", "#4CD1A0", "#FF9A57", "#E0A3D0", "#F0C24B", "#6FD6E8", "#E0E0E0", "#B0B0B0",
        ],
        (NumberPaletteKind::HighContrast, false) => [
            "#0000FF", "#007000", "#E00000", "#800080", "#800000", "#007070", "#000000", "#404040",
        ],
        (NumberPaletteKind::HighContrast, true) => [
            "#8AB4FF", "#66FF66", "#FF8080", "#E080FF", "#FFB366", "#66FFFF", "#FFFFFF", "#C0C0C0",
        ],
    };
    let mut out = [Color32::TRANSPARENT; 9];
    for (i, h) in hexes.iter().enumerate() {
        let [r, g, b] = parse_hex(h).unwrap();
        out[i + 1] = Color32::from_rgb(r, g, b);
    }
    out
}

pub fn build_palette(state: &ThemeState, system_dark: bool) -> Palette {
    let dark = match state.appearance {
        AppearanceMode::Auto => system_dark,
        AppearanceMode::Light => false,
        AppearanceMode::Dark => true,
    };

    let hex = active_hex(state);
    let (h, raw_s) = hex_to_hs(hex);
    let s = raw_s.clamp(25.0, 85.0);
    let bg_s = (raw_s * 0.5).clamp(6.0, 33.0);
    let p_s = if dark { (s + 15.0).min(90.0) } else { s };
    let target_rgb = if dark {
        hsl_to_rgb(h, 60.0, 20.0)
    } else {
        [255.0, 255.0, 255.0]
    };
    let mut p_l = if dark { 82.0 } else { 40.0 };
    while contrast_ratio(hsl_to_rgb(h, p_s, p_l), target_rgb) < 4.5 && p_l > 18.0 && p_l < 94.0 {
        p_l += if dark { 1.0 } else { -1.0 };
    }

    let primary = hsl_to_color32(h, p_s, p_l);
    let on_primary = if dark {
        hsl_to_color32(h, 60.0, 20.0)
    } else {
        Color32::WHITE
    };
    let primary_container = if dark {
        hsl_to_color32(h, 40.0, 35.0)
    } else {
        hsl_to_color32(h, s.min(80.0), 90.0)
    };
    let secondary_container = if dark {
        hsl_to_color32(h, 15.0, 29.0)
    } else {
        hsl_to_color32(h, bg_s + 2.0, 90.0)
    };
    let on_secondary_container = if dark {
        hsl_to_color32(h, 40.0, 91.0)
    } else {
        hsl_to_color32(h, 30.0, 12.0)
    };

    let (mut bg, mut surface0, mut surface1, mut surface2, mut surface3) = if dark {
        (
            hsl_to_color32(h, bg_s * 0.5, 8.0),
            hsl_to_color32(h, bg_s * 0.5, 6.0),
            hsl_to_color32(h, bg_s / 3.0, 12.0),
            hsl_to_color32(h, bg_s / 3.0, 14.0),
            hsl_to_color32(h, bg_s / 3.0, 17.0),
        )
    } else {
        (
            hsl_to_color32(h, bg_s, 93.0),
            hsl_to_color32(h, bg_s + 8.0, 97.0),
            hsl_to_color32(h, bg_s, 91.0),
            hsl_to_color32(h, bg_s, 89.0),
            hsl_to_color32(h, bg_s, 86.0),
        )
    };

    if dark && state.amoled {
        bg = Color32::BLACK;
        surface0 = Color32::BLACK;
        surface1 = Color32::from_rgb(12, 12, 12);
        surface2 = Color32::from_rgb(17, 17, 17);
        surface3 = Color32::from_rgb(23, 23, 23);
    }

    let on_bg = if dark {
        hsl_to_color32(h, 15.0, 90.0)
    } else {
        hsl_to_color32(h, 15.0, 19.0)
    };
    let outline = if dark {
        hsl_to_color32(h, 6.0, 58.0)
    } else {
        hsl_to_color32(h, 6.0, 47.0)
    };
    let outline_variant = if dark {
        hsl_to_color32(h, 8.0, 29.0)
    } else {
        hsl_to_color32(h, 10.0, 80.0)
    };

    let hidden = if dark {
        hsl_to_color32(h, bg_s / 3.0, 23.0)
    } else {
        hsl_to_color32(h, bg_s, 84.0)
    };
    let hover = if dark {
        hsl_to_color32(h, bg_s / 3.0, 28.0)
    } else {
        hsl_to_color32(h, bg_s, 78.0)
    };
    let open = if dark {
        hsl_to_color32(h, bg_s / 3.0, 14.0)
    } else {
        hsl_to_color32(h, bg_s + 6.0, 96.0)
    };

    let accent_ring = Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 153);

    Palette {
        dark,
        bg,
        on_bg,
        surface0,
        surface1,
        surface2,
        surface3,
        primary,
        on_primary,
        primary_container,
        secondary_container,
        on_secondary_container,
        outline,
        outline_variant,
        hidden,
        hover,
        open,
        flagged_bg: primary_container,
        question_bg: secondary_container,
        mine_bg: if dark { Color32::from_rgb(56, 30, 32) } else { Color32::from_rgb(252, 228, 228) },
        mine_fg: if dark { Color32::from_rgb(245, 200, 200) } else { Color32::from_rgb(65, 25, 25) },
        boom: Color32::from_rgb(217, 48, 37),
        wrong: if dark { Color32::from_rgb(78, 30, 32) } else { Color32::from_rgb(253, 218, 218) },
        error: Color32::from_rgb(217, 48, 37),
        warn: Color32::from_rgb(245, 158, 11),
        warn_soft: if dark { Color32::from_rgb(74, 56, 24) } else { Color32::from_rgb(254, 243, 199) },
        accent: primary,
        accent_ring,
        flag: Color32::from_rgb(245, 158, 11),
        border: outline_variant,
        numbers: number_colors(state.nums, dark),
    }
}
