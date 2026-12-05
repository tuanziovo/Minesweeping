//! 主题引擎 —— 与网页版 `index.html` 的 `buildThemeTokens()` **算法等价**。
//!
//! 网页版用 CSS 自定义属性驱动整站配色：
//!
//! ```js
//! function buildThemeTokens(hex, dark) {
//!   const [h, rawS] = hexToHs(hex), s = clamp(rawS, 25, 85),
//!         bgS = clamp(rawS / 2, 6, 33), pS = dark ? Math.min(s + 15, 90) : s;
//!   const targetRgb = dark ? hslToRgb(h, 60, 20) : [255, 255, 255];
//!   let pL = dark ? 82 : 40;
//!   while (contrastRatio(hslToRgb(h, pS, pL), targetRgb) < 4.5 && pL > 18 && pL < 94)
//!     pL += dark ? 1 : -1;
//!   const rows = dark ? [...] : [...];
//!   ...
//! }
//! ```
//!
//! 本模块逐行翻译该逻辑，保证任意主色下生成的色板完全一致。

use crate::models::{AppearanceMode, NumberPaletteKind, ThemeState};
use egui::Color32;

/// 主题预设 —— 与网页版 `PRESETS` 数组一致。
///
/// `(id, 显示名, 主色 HEX 或 None)`；`None` 表示使用经典紫 `#6750A4`。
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

/// 一套完整的颜色令牌。
#[derive(Debug, Clone)]
pub struct Palette {
    pub dark: bool,

    // 基础表面
    pub bg: Color32,
    pub on_bg: Color32,
    pub surface0: Color32,
    pub surface1: Color32,
    pub surface2: Color32,
    pub surface3: Color32,
    pub surface4: Color32,
    pub surface_dim: Color32,
    pub surface_bright: Color32,
    pub on_variant: Color32,

    // 主色
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub primary_fixed_value: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,

    // 轮廓
    pub outline: Color32,
    pub outline_variant: Color32,

    // 棋盘专用
    pub hidden: Color32,
    pub hover: Color32,
    pub open: Color32,
    pub flagged_bg: Color32,
    pub question_bg: Color32,
    pub mine_bg: Color32,
    pub mine_fg: Color32,
    pub boom: Color32,
    pub wrong: Color32,

    // 语义色
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_ring: Color32,
    pub flag: Color32,
    pub border: Color32,

    /// 数字 1..=8 的颜色，`[0]` 未使用。
    pub numbers: [Color32; 9],
}

// ============================================================================
// 颜色工具
// ============================================================================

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

/// 对应网页版 `hexToHs()`：返回 `[色相 0..360, 饱和度 0..100]`。
fn hex_to_hs(hex: &str) -> (f32, f32) {
    let [r8, g8, b8] = parse_hex(hex).unwrap_or([0x67, 0x50, 0xA4]);
    let (r, g, b) = (r8 as f32 / 255.0, g8 as f32 / 255.0, b8 as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) / 2.0;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d) % 6.0
    } else if max == g {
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

/// 对应网页版 `hslToRgb()`。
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

/// 对应网页版 `contrastRatio()`。
fn contrast_ratio(a: [f32; 3], b: [f32; 3]) -> f32 {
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
    let (la, lb) = (lum(a), lum(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

// ============================================================================
// 数字色板
// ============================================================================

/// 对应网页版 `NUM_PALS`。
///
/// `classic` 直接沿用 CSS `:root` 中定义的 `--n1..--n8`（浅色）与
/// `body.dark` 中的值（深色）。
fn number_colors(kind: NumberPaletteKind, dark: bool) -> [Color32; 9] {
    let hexes: [&str; 8] = match (kind, dark) {
        // 经典 —— 网页版 :root / body.dark 中的 --n1..--n8
        (NumberPaletteKind::Classic, false) => [
            "#1565C0", "#2E7D32", "#C62828", "#6A1B9A", "#AD1457", "#00695C", "#37474F", "#546E7A",
        ],
        (NumberPaletteKind::Classic, true) => [
            "#82B1FF", "#81C784", "#EF9A9A", "#CE93D8", "#F48FB1", "#4DB6AC", "#B0BEC5", "#90A4AE",
        ],
        // 色盲友好 —— 网页版 NUM_PALS.cb
        (NumberPaletteKind::Colorblind, false) => [
            "#0072B2", "#007A5A", "#D55E00", "#8E3B8E", "#B07A00", "#00829B", "#333333", "#6B6B6B",
        ],
        (NumberPaletteKind::Colorblind, true) => [
            "#56B4E9", "#4CD1A0", "#FF9A57", "#E0A3D0", "#F0C24B", "#6FD6E8", "#E0E0E0", "#B0B0B0",
        ],
        // 高对比 —— 网页版 NUM_PALS.hc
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

// ============================================================================
// 主色推导
// ============================================================================

/// 网页版 `activeHex()` 的完整语义，返回要用于生成调色板的 HEX：
/// - `Some(hex)` —— 走动态 `buildThemeTokens(hex, dark)`；
/// - `None` —— default 预设（经典紫），网页版不注入 tokens，用 `:root`/`body.dark`
///   的静态 MD3 色值（见 `build_palette` 中 `static_default_palette`）。
pub fn active_source(state: &ThemeState) -> Option<String> {
    if let Some(ref c) = state.custom_hex {
        if parse_hex(c).is_some() {
            return Some(c.clone());
        }
    }
    for (id, _, hex) in THEME_PRESETS {
        if id == state.preset {
            return if id == "default" { None } else { Some(hex.to_string()) };
        }
    }
    None
}

/// 兼容保留：非 default 主题的主色 HEX；default 返回兜底 `#6750A4`。
pub fn active_hex(state: &ThemeState) -> &'static str {
    for (id, _, hex) in THEME_PRESETS {
        if id == state.preset {
            return hex;
        }
    }
    "#6750A4"
}

/// 一组 HSL 令牌，等价于网页版 `buildThemeTokens()` 返回的对象。
struct Tokens {
    p: Color32,
    onp: Color32,
    pc: Color32,
    pfv: Color32,
    sc: Color32,
    onsc: Color32,
    bg: Color32,
    onbg: Color32,
    sfdim: Color32,
    sfbri: Color32,
    onv: Color32,
    s0: Color32,
    s1: Color32,
    s2: Color32,
    s3: Color32,
    s4: Color32,
    out: Color32,
    outv: Color32,
    tertiary_container: Color32,
    on_tertiary_container: Color32,
    err: Color32,
    errc: Color32,
    onerrc: Color32,
    warn: Color32,
    warn_soft: Color32,
    flag: Color32,
    boom: Color32,
    accent_hover: Color32,
}

/// 逐行翻译网页版 `buildThemeTokens(hex, dark)`。
fn build_tokens(hex: &str, dark: bool) -> Tokens {
    let (h, raw_s) = hex_to_hs(hex);
    let s = raw_s.clamp(25.0, 85.0);
    let bg_s = (raw_s / 2.0).clamp(6.0, 33.0);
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

    // 网页版 rows 表：(键, 饱和度, 亮度)
    let rows: [(&str, f32, f32); 17] = if dark {
        [
            ("p", p_s, p_l),
            ("onp", 60.0, 20.0),
            ("pc", 40.0, 35.0),
            ("pfv", 40.0, 35.0),
            ("sc", 15.0, 29.0),
            ("onsc", 40.0, 91.0),
            ("bg", bg_s / 2.0, 8.0),
            ("onbg", 15.0, 90.0),
            ("sfdim", bg_s / 2.0, 8.0),
            ("sfbri", 6.0, 23.0),
            ("onv", 10.0, 80.0),
            ("s0", bg_s / 2.0, 6.0),
            ("s1", bg_s / 3.0, 12.0),
            ("s2", bg_s / 3.0, 14.0),
            ("s3", bg_s / 3.0, 17.0),
            ("s4", bg_s / 3.0, 22.0),
            ("outv", 8.0, 29.0),
        ]
    } else {
        [
            ("p", p_s, p_l),
            ("pc", s.min(80.0), 90.0),
            ("pfv", s, 30.0_f32.min(p_l - 8.0)),
            ("sc", bg_s + 2.0, 90.0),
            ("onsc", 30.0, 12.0),
            ("bg", bg_s, 93.0),
            ("onbg", 15.0, 19.0),
            ("sfdim", bg_s, 85.0),
            ("sfbri", bg_s + 5.0, 95.0),
            ("onv", 12.0, 35.0),
            ("s0", bg_s + 8.0, 97.0),
            ("s1", bg_s, 91.0),
            ("s2", bg_s, 89.0),
            ("s3", bg_s, 86.0),
            ("s4", bg_s, 82.0),
            ("outv", 10.0, 80.0),
            ("out", 6.0, 47.0),
        ]
    };

    let mut vals: Vec<(&str, Color32)> = Vec::with_capacity(rows.len());
    for (k, ss, ll) in rows {
        vals.push((k, hsl_to_color32(h, ss, ll)));
    }
    let get = |k: &str| -> Color32 {
        vals.iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| *v)
            .unwrap_or(Color32::TRANSPARENT)
    };

    // 深色模式下 `out` 不在 rows 里，取固定值（网页版 body.dark 的 --out:#938F99）
    let outline = if dark {
        Color32::from_rgb(0x93, 0x8F, 0x99)
    } else {
        get("out")
    };

    // 网页版 CSS 变量中固定的语义色（不随主色变化）
    let (err, errc, onerrc) = if dark {
        (
            Color32::from_rgb(0xF2, 0xB8, 0xB5),
            Color32::from_rgb(0x8C, 0x1D, 0x18),
            Color32::from_rgb(0xF9, 0xDE, 0xDC),
        )
    } else {
        (
            Color32::from_rgb(0xB3, 0x26, 0x1E),
            Color32::from_rgb(0xF9, 0xDE, 0xDC),
            Color32::from_rgb(0x41, 0x0E, 0x0B),
        )
    };
    let (warn, warn_soft, flag, boom) = if dark {
        (
            Color32::from_rgb(0xFD, 0xD6, 0x63),
            Color32::from_rgb(0x3E, 0x27, 0x23),
            Color32::from_rgb(0xEF, 0x44, 0x44),
            Color32::from_rgb(0xB3, 0x26, 0x1E),
        )
    } else {
        (
            Color32::from_rgb(0xE6, 0x51, 0x00),
            Color32::from_rgb(0xFF, 0xF3, 0xE0),
            Color32::from_rgb(0xE5, 0x39, 0x35),
            Color32::from_rgb(0xB3, 0x26, 0x1E),
        )
    };

    let accent_hover = if dark {
        hsl_to_color32(h, p_s, (p_l - 8.0).max(18.0))
    } else {
        hsl_to_color32(h, s, 30.0_f32.min(p_l - 8.0))
    };

    Tokens {
        p: get("p"),
        onp: if dark {
            get("onp")
        } else {
            Color32::WHITE
        },
        pc: get("pc"),
        pfv: get("pfv"),
        sc: get("sc"),
        onsc: get("onsc"),
        bg: get("bg"),
        onbg: get("onbg"),
        sfdim: get("sfdim"),
        sfbri: get("sfbri"),
        onv: get("onv"),
        s0: get("s0"),
        s1: get("s1"),
        s2: get("s2"),
        s3: get("s3"),
        s4: get("s4"),
        out: outline,
        outv: get("outv"),
        // 网页版 --tc = hsl(h+50, dark?25%:60%, dark?29%:91%)，
        // 网页版胜利图标/徽章用它（tertiary container 语义）

        tertiary_container: if dark {
            hsl_to_color32(h + 50.0, 25.0, 29.0)
        } else {
            hsl_to_color32(h + 50.0, 60.0, 91.0)
        },
        on_tertiary_container: if dark {
            hsl_to_color32(h + 50.0, 40.0, 91.0)
        } else {
            hsl_to_color32(h + 50.0, 45.0, 22.0)
        },
        err,
        errc,
        onerrc,
        warn,
        warn_soft,
        flag,
        boom,
        accent_hover,
    }
}

/// 网页版静态 default 主题色板（`:root` 浅色 / `body.dark` 深色的固定值）。
///
/// 网页版 default 预设（经典紫）时 `activeHex()` 为 `null`，`applyThemeCss()`
/// 不注入 `buildThemeTokens`，界面直接用这些静态值 —— 必须逐值 1:1 对齐。
fn static_default_tokens(dark: bool) -> Tokens {
    fn c(hex: &str) -> Color32 {
        let [r, g, b] = parse_hex(hex).unwrap_or([0, 0, 0]);
        Color32::from_rgb(r, g, b)
    }
    if dark {
        Tokens {
            p: c("#D0BCFF"),
            onp: c("#381E72"),
            pc: c("#4F378B"),
            pfv: c("#4F378B"),
            sc: c("#4A4458"),
            onsc: c("#E8DEF8"),
            bg: c("#141218"),
            onbg: c("#E6E0E9"),
            sfdim: c("#141218"),
            sfbri: c("#3B383E"),
            onv: c("#CAC4D0"),
            s0: c("#0F0D13"),
            s1: c("#1D1B20"),
            s2: c("#211F26"),
            s3: c("#2B2930"),
            s4: c("#36343B"),
            out: c("#938F99"),
            outv: c("#49454F"),
            err: c("#F2B8B5"),
            errc: c("#8C1D18"),
            onerrc: c("#F9DEDC"),
            warn: c("#FDD663"),
            warn_soft: c("#3E2723"),
            flag: c("#EF4444"),
            boom: c("#B3261E"),
            accent_hover: c("#B69DF8"),
            tertiary_container: c("#633B48"),
            on_tertiary_container: c("#FFD8E4"),
        }
    } else {
        Tokens {
            p: c("#6750A4"),
            onp: c("#FFFFFF"),
            pc: c("#EADDFF"),
            pfv: c("#4F378B"),
            sc: c("#E8DEF8"),
            onsc: c("#1D192B"),
            bg: c("#F2E7F0"),
            onbg: c("#332B38"),
            sfdim: c("#E0CFDD"),
            sfbri: c("#F6ECF4"),
            onv: c("#5C4F61"),
            s0: c("#FBF3F9"),
            s1: c("#F0E2ED"),
            s2: c("#EBDAE8"),
            s3: c("#E4CFE0"),
            s4: c("#DCC4D8"),
            out: c("#79747E"),
            outv: c("#CAC4D0"),
            tertiary_container: c("#FFD8E4"),
            on_tertiary_container: c("#332B38"),
            err: c("#B3261E"),
            errc: c("#F9DEDC"),
            onerrc: c("#410E0B"),
            warn: c("#E65100"),
            warn_soft: c("#FFF3E0"),
            flag: c("#E53935"),
            boom: c("#B3261E"),
            // `--accent-hover:var(--pfv)`
            accent_hover: c("#4F378B"),
        }
    }
}

/// 构建完整调色板。
pub fn build_palette(state: &ThemeState, system_dark: bool) -> Palette {
    let dark = match state.appearance {
        AppearanceMode::Auto => system_dark,
        AppearanceMode::Light => false,
        AppearanceMode::Dark => true,
    };

    let t = match active_source(state) {
        // 网页版注入 tokens：out.tc = hsl(h+50, 25/60%, 29/91%)（build_tokens 内已算）
        Some(hex) => build_tokens(&hex, dark),
        // 网页版不注入 tokens：用 :root / body.dark 静态值
        None => static_default_tokens(dark),
    };

    // 网页版 `AMOLED_CSS` 覆盖：body.dark{--bg:#000;--sfdim:#000;--s0:#000;
    //   --s1:#0c0c0c;--s2:#111;--s3:#171717;--s4:#1e1e1e;--sfbri:#2a2a2a}
    let (bg, sfdim, s0, s1, s2, s3, s4, sfbri) = if dark && state.amoled {
        (
            Color32::BLACK,
            Color32::BLACK,
            Color32::BLACK,
            Color32::from_rgb(0x0c, 0x0c, 0x0c),
            Color32::from_rgb(0x11, 0x11, 0x11),
            Color32::from_rgb(0x17, 0x17, 0x17),
            Color32::from_rgb(0x1e, 0x1e, 0x1e),
            Color32::from_rgb(0x2a, 0x2a, 0x2a),
        )
    } else {
        (t.bg, t.sfdim, t.s0, t.s1, t.s2, t.s3, t.s4, t.sfbri)
    };

    // 网页版 `body{--mine-bg:var(--errc);--mine-fg:var(--onerrc)}`
    // 以及 `--wrong: color-mix(in srgb, var(--err) 22%, var(--s3))`
    let wrong = mix_color(t.err, t.s3, 0.22);

    Palette {
        dark,
        bg,
        on_bg: t.onbg,
        surface0: s0,
        surface1: s1,
        surface2: s2,
        surface3: s3,
        surface4: s4,
        surface_dim: sfdim,
        surface_bright: sfbri,
        on_variant: t.onv,
        primary: t.p,
        on_primary: t.onp,
        primary_container: t.pc,
        primary_fixed_value: t.pfv,
        secondary_container: t.sc,
        on_secondary_container: t.onsc,
        // 网页版没有 --tertiary-*；胜利图标与徽章直接用 --tc，
        // 网页版胜利图标/徽章用 --tc；tertiary_container 语义与其一致，
        // 取 t.tertiary_container（build_tokens 内已按主色推导）。
        tertiary_container: t.tertiary_container,
        on_tertiary_container: t.on_tertiary_container,
        outline: t.out,
        outline_variant: t.outv,
        hidden: t.s3,
        hover: t.sfbri,
        open: s0,
        flagged_bg: t.pc,
        question_bg: t.sc,
        mine_bg: t.errc,
        mine_fg: t.onerrc,
        boom: t.boom,
        wrong,
        error: t.err,
        error_container: t.errc,
        on_error_container: t.onerrc,
        warn: t.warn,
        warn_soft: t.warn_soft,
        accent: t.p,
        accent_hover: t.accent_hover,
        accent_ring: mix_color(t.p, Color32::TRANSPARENT, 0.60),
        flag: t.flag,
        border: if dark {
            Color32::from_rgba_unmultiplied(230, 224, 233, 23)
        } else {
            Color32::from_rgba_unmultiplied(51, 43, 56, 23)
        },
        numbers: number_colors(state.nums, dark),
    }
}

/// `color-mix(in srgb, a P%, b)` —— 网页版多处使用。
///
/// 语义为：`P%` 来自 `a`，其余来自 `b`，按 sRGB 线性混合。
/// `p` 为 `a` 的占比（0.0 ~ 1.0）。
pub fn mix_color(a: Color32, b: Color32, p: f32) -> Color32 {
    let p = p.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 * p + y as f32 * (1.0 - p)).round() as u8
    };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// `color-mix(in srgb, var(--err) 45%, var(--fg))` 之类，按比例混合不透明色。
pub fn mix_opaque(a: Color32, b: Color32, p: f32) -> Color32 {
    mix_color(a, b, p)
}