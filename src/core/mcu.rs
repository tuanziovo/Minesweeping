//! Google Material Color Utilities (Material Design 3 / HCT) —— 纯 Rust 零依赖实现。
//!
//! 依据 Google 开源 `material-color-utilities`（Apache-2.0）规范实现：
//! - CIE XYZ / L*a*b* 与 sRGB 线性化互转
//! - CAM16 感知色貌模型（`ViewingConditions::DEFAULT`）
//! - HCT（Hue, Chroma, Tone）色域求解与 `TonalPalette`
//! - `SchemeTonalSpot` 动态色彩角色（Primary / Secondary / Tertiary / Neutral / NeutralVariant / Error）

use egui::Color32;

const D65: [f64; 3] = [95.047, 100.0, 108.883];

const SRGB_TO_XYZ: [[f64; 3]; 3] = [
    [0.41233895, 0.35762064, 0.18051042],
    [0.2126, 0.7152, 0.0722],
    [0.01932141, 0.11916382, 0.95034478],
];

const XYZ_TO_SRGB: [[f64; 3]; 3] = [
    [
        3.2413774792388685,
        -1.5376652402851851,
        -0.49885366846268053,
    ],
    [
        -0.9691452513005321,
        1.8758853451067872,
        0.04156585616912061,
    ],
    [
        0.05562093689691305,
        -0.20395524564742123,
        1.0571799111220335,
    ],
];

const XYZ_TO_CAM16RGB: [[f64; 3]; 3] = [
    [0.401288, 0.650173, -0.051461],
    [-0.250268, 1.204414, 0.045854],
    [-0.002079, 0.048952, 0.953127],
];

const CAM16RGB_TO_XYZ: [[f64; 3]; 3] = [
    [1.86206786, -1.01125463, 0.14918677],
    [0.38752654, 0.62144744, -0.00897398],
    [-0.01584150, -0.03412294, 1.04996444],
];

#[inline]
fn mat_mul(v: [f64; 3], m: [[f64; 3]; 3]) -> [f64; 3] {
    [
        v[0] * m[0][0] + v[1] * m[0][1] + v[2] * m[0][2],
        v[0] * m[1][0] + v[1] * m[1][1] + v[2] * m[1][2],
        v[0] * m[2][0] + v[1] * m[2][1] + v[2] * m[2][2],
    ]
}

#[inline]
pub fn sanitize_degrees(deg: f64) -> f64 {
    let d = deg % 360.0;
    if d < 0.0 {
        d + 360.0
    } else {
        d
    }
}

fn srgb_to_linear(c: u8) -> f64 {
    let n = c as f64 / 255.0;
    if n <= 0.040449936 {
        n / 12.92 * 100.0
    } else {
        ((n + 0.055) / 1.055).powf(2.4) * 100.0
    }
}

fn linear_to_srgb_f64(lin: f64) -> f64 {
    let n = lin / 100.0;
    if n <= 0.0031308 {
        n * 12.92 * 255.0
    } else {
        (1.055 * n.powf(1.0 / 2.4) - 0.055) * 255.0
    }
}

fn linear_to_srgb(lin: f64) -> u8 {
    linear_to_srgb_f64(lin).round().clamp(0.0, 255.0) as u8
}

fn lab_f(t: f64) -> f64 {
    const E: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    if t > E {
        t.cbrt()
    } else {
        (KAPPA * t + 16.0) / 116.0
    }
}

fn lab_invf(ft: f64) -> f64 {
    const E: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    let ft3 = ft * ft * ft;
    if ft3 > E {
        ft3
    } else {
        (116.0 * ft - 16.0) / KAPPA
    }
}

pub fn y_from_lstar(lstar: f64) -> f64 {
    100.0 * lab_invf((lstar + 16.0) / 116.0)
}

pub fn lstar_from_y(y: f64) -> f64 {
    116.0 * lab_f(y / 100.0) - 16.0
}

fn rgb_to_xyz(rgb: [u8; 3]) -> [f64; 3] {
    mat_mul(
        [
            srgb_to_linear(rgb[0]),
            srgb_to_linear(rgb[1]),
            srgb_to_linear(rgb[2]),
        ],
        SRGB_TO_XYZ,
    )
}

struct ViewingConditions {
    n: f64,
    aw: f64,
    nbb: f64,
    ncb: f64,
    c: f64,
    nc: f64,
    rgb_d: [f64; 3],
    fl: f64,
    z: f64,
}

impl ViewingConditions {
    fn default_vc() -> Self {
        let adapting_lum = (200.0 / std::f64::consts::PI) * y_from_lstar(50.0) / 100.0;
        let bg_lstar = 50.0;
        let r_w = mat_mul(D65, XYZ_TO_CAM16RGB);
        let k = 1.0 / (5.0 * adapting_lum + 1.0);
        let k4 = k * k * k * k;
        let k4f = 1.0 - k4;
        let fl = k4 * adapting_lum + 0.1 * k4f * k4f * (5.0 * adapting_lum).cbrt();
        let n = y_from_lstar(bg_lstar) / D65[1];
        let z = 1.48 + n.sqrt();
        let nbb = 0.725 / n.powf(0.2);
        let ncb = nbb;

        // discounting_illuminant = false, surround = 2.0 (avg), f = 1.0, c = 0.69
        let c = 0.69;
        let nc = 1.0;
        let d = (1.0 - (1.0 / 3.6) * ((-adapting_lum - 42.0) / 92.0).exp()).clamp(0.0, 1.0);
        let rgb_d = [
            d * (100.0 / r_w[0]) + 1.0 - d,
            d * (100.0 / r_w[1]) + 1.0 - d,
            d * (100.0 / r_w[2]) + 1.0 - d,
        ];

        let rgb_af = [
            (fl * rgb_d[0] * r_w[0] / 100.0).powf(0.42),
            (fl * rgb_d[1] * r_w[1] / 100.0).powf(0.42),
            (fl * rgb_d[2] * r_w[2] / 100.0).powf(0.42),
        ];
        let rgb_a = [
            400.0 * rgb_af[0] / (rgb_af[0] + 27.13),
            400.0 * rgb_af[1] / (rgb_af[1] + 27.13),
            400.0 * rgb_af[2] / (rgb_af[2] + 27.13),
        ];
        let aw = (2.0 * rgb_a[0] + rgb_a[1] + 0.05 * rgb_a[2]) * nbb;

        Self {
            n,
            aw,
            nbb,
            ncb,
            c,
            nc,
            rgb_d,
            fl,
            z,
        }
    }
}

/// HCT 色彩空间中的颜色（Hue 0..360, Chroma >= 0, Tone 0..100）。
#[derive(Debug, Clone, Copy)]
pub struct Hct {
    pub hue: f64,
    pub chroma: f64,
    pub tone: f64,
}

impl Hct {
    pub fn from_rgb(rgb: [u8; 3]) -> Self {
        let vc = ViewingConditions::default_vc();
        let xyz = rgb_to_xyz(rgb);
        let tone = lstar_from_y(xyz[1]).clamp(0.0, 100.0);

        let cam_rgb = mat_mul(xyz, XYZ_TO_CAM16RGB);
        let mut rgb_a = [0.0; 3];
        for i in 0..3 {
            let v = (vc.fl * (vc.rgb_d[i] * cam_rgb[i]).abs() / 100.0).powf(0.42);
            let sgn = if vc.rgb_d[i] * cam_rgb[i] < 0.0 {
                -1.0
            } else {
                1.0
            };
            rgb_a[i] = sgn * 400.0 * v / (v + 27.13);
        }

        let a = (11.0 * rgb_a[0] - 12.0 * rgb_a[1] + rgb_a[2]) / 11.0;
        let b = (rgb_a[0] + rgb_a[1] - 2.0 * rgb_a[2]) / 9.0;
        let u = (20.0 * rgb_a[0] + 20.0 * rgb_a[1] + 21.0 * rgb_a[2]) / 20.0;
        let p2 = (40.0 * rgb_a[0] + 20.0 * rgb_a[1] + rgb_a[2]) / 20.0;
        let atan_deg = b.atan2(a).to_degrees();
        let hue = sanitize_degrees(atan_deg);

        let ac = p2 * vc.nbb;
        let j = 100.0 * (ac / vc.aw).powf(vc.c * vc.z);
        let hue_prime = if hue < 20.14 { hue + 360.0 } else { hue };
        let e_hue = 0.25 * ((hue_prime.to_radians() + 2.0).cos() + 3.8);
        let p1 = (50000.0 / 13.0) * e_hue * vc.nc * vc.ncb;
        let t = p1 * a.hypot(b) / (u + 0.305);
        let alpha = (1.64 - 0.29_f64.powf(vc.n)).powf(0.73) * t.powf(0.9);
        let chroma = alpha * (j / 100.0).sqrt();

        Self { hue, chroma, tone }
    }

    pub fn to_rgb(hue: f64, chroma: f64, tone: f64) -> [u8; 3] {
        let tone = tone.clamp(0.0, 100.0);
        if tone < 0.0001 {
            return [0, 0, 0];
        }
        if tone > 99.9999 {
            return [255, 255, 255];
        }
        let hue = sanitize_degrees(hue);
        let vc = ViewingConditions::default_vc();

        // 在当前色相与亮度下二分搜索最大不越界的 Chroma
        let mut lo_c = 0.0;
        let mut hi_c = chroma.max(0.0);
        let mut best_rgb = solve_tone_at_chroma(hue, 0.0, tone, &vc).unwrap_or_else(|| {
            let y = y_from_lstar(tone);
            let lin = y.clamp(0.0, 100.0);
            let s = linear_to_srgb(lin);
            [s, s, s]
        });

        if hi_c > 0.001 {
            if let Some(full) = solve_tone_at_chroma(hue, hi_c, tone, &vc) {
                return full;
            }
            for _ in 0..18 {
                let mid = (lo_c + hi_c) * 0.5;
                if let Some(rgb) = solve_tone_at_chroma(hue, mid, tone, &vc) {
                    best_rgb = rgb;
                    lo_c = mid;
                } else {
                    hi_c = mid;
                }
            }
        }
        best_rgb
    }

    pub fn to_color32(hue: f64, chroma: f64, tone: f64) -> Color32 {
        let [r, g, b] = Self::to_rgb(hue, chroma, tone);
        Color32::from_rgb(r, g, b)
    }
}

fn cam16_jch_to_linear_srgb(j: f64, c: f64, h: f64, vc: &ViewingConditions) -> [f64; 3] {
    if j <= 0.0 {
        return [0.0, 0.0, 0.0];
    }
    let alpha = c / (j / 100.0).sqrt();
    let t = (alpha / (1.64 - 0.29_f64.powf(vc.n)).powf(0.73)).powf(1.0 / 0.9);
    let h_rad = h.to_radians();
    let e_hue = 0.25 * ((h_rad + 2.0).cos() + 3.8);
    let ac = vc.aw * (j / 100.0).powf(1.0 / vc.c / vc.z);
    let p1 = e_hue * (50000.0 / 13.0) * vc.nc * vc.ncb;
    let p2 = ac / vc.nbb;

    let h_sin = h_rad.sin();
    let h_cos = h_rad.cos();
    let gamma = 23.0 * (p2 + 0.305) * t / (23.0 * p1 + 11.0 * t * h_cos + 108.0 * t * h_sin);
    let a = gamma * h_cos;
    let b = gamma * h_sin;

    let r_a = (460.0 * p2 + 451.0 * a + 288.0 * b) / 1403.0;
    let g_a = (460.0 * p2 - 891.0 * a - 261.0 * b) / 1403.0;
    let b_a = (460.0 * p2 - 220.0 * a - 6300.0 * b) / 1403.0;

    let inv_comp = |v_a: f64, d: f64| -> f64 {
        let base = (27.13 * v_a.abs()) / (400.0 - v_a.abs()).max(1e-6);
        let sgn = if v_a < 0.0 { -1.0 } else { 1.0 };
        sgn * (100.0 / vc.fl) * base.powf(1.0 / 0.42) / d
    };
    let cam_rgb = [
        inv_comp(r_a, vc.rgb_d[0]),
        inv_comp(g_a, vc.rgb_d[1]),
        inv_comp(b_a, vc.rgb_d[2]),
    ];
    let xyz = mat_mul(cam_rgb, CAM16RGB_TO_XYZ);
    mat_mul(xyz, XYZ_TO_SRGB)
}

fn solve_tone_at_chroma(
    hue: f64,
    chroma: f64,
    target_tone: f64,
    vc: &ViewingConditions,
) -> Option<[u8; 3]> {
    let mut lo_j = 0.0;
    let mut hi_j = 100.0;
    let mut best_lin = [0.0; 3];
    for _ in 0..22 {
        let mid_j = (lo_j + hi_j) * 0.5;
        let lin = cam16_jch_to_linear_srgb(mid_j, chroma, hue, vc);
        let y = lin[0] * SRGB_TO_XYZ[1][0] + lin[1] * SRGB_TO_XYZ[1][1] + lin[2] * SRGB_TO_XYZ[1][2];
        let t = lstar_from_y(y);
        best_lin = lin;
        if (t - target_tone).abs() < 0.02 {
            break;
        }
        if t < target_tone {
            lo_j = mid_j;
        } else {
            hi_j = mid_j;
        }
    }
    if best_lin[0] >= -0.05
        && best_lin[1] >= -0.05
        && best_lin[2] >= -0.05
        && best_lin[0] <= 100.05
        && best_lin[1] <= 100.05
        && best_lin[2] <= 100.05
    {
        Some([
            linear_to_srgb(best_lin[0]),
            linear_to_srgb(best_lin[1]),
            linear_to_srgb(best_lin[2]),
        ])
    } else {
        None
    }
}

/// Google MD3 色阶调色板（固定 Hue 与 Chroma，按 Tone 0..100 取色）。
#[derive(Debug, Clone, Copy)]
pub struct TonalPalette {
    pub hue: f64,
    pub chroma: f64,
}

impl TonalPalette {
    pub fn of(hue: f64, chroma: f64) -> Self {
        Self {
            hue: sanitize_degrees(hue),
            chroma: chroma.max(0.0),
        }
    }

    pub fn tone(&self, tone: u8) -> Color32 {
        Hct::to_color32(self.hue, self.chroma, tone as f64)
    }
}

/// Google Material 3 `SchemeTonalSpot`（默认动态取色方案）生成的标准颜色角色。
#[derive(Debug, Clone)]
pub struct SchemeTonalSpot {
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub surface: Color32,
    pub on_surface: Color32,
    pub surface_dim: Color32,
    pub surface_bright: Color32,
    pub surface_container_lowest: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
}

impl SchemeTonalSpot {
    pub fn from_rgb(seed_rgb: [u8; 3], dark: bool) -> Self {
        let seed = Hct::from_rgb(seed_rgb);
        let p = TonalPalette::of(seed.hue, seed.chroma.max(36.0));
        let s = TonalPalette::of(seed.hue, 16.0);
        let t = TonalPalette::of(seed.hue + 60.0, 24.0);
        let n = TonalPalette::of(seed.hue, 6.0);
        let nv = TonalPalette::of(seed.hue, 8.0);
        let err = TonalPalette::of(25.0, 84.0);

        if dark {
            Self {
                primary: p.tone(80),
                on_primary: p.tone(20),
                primary_container: p.tone(30),
                on_primary_container: p.tone(90),
                secondary_container: s.tone(30),
                on_secondary_container: s.tone(90),
                tertiary_container: t.tone(30),
                on_tertiary_container: t.tone(90),
                surface: n.tone(6),
                on_surface: n.tone(90),
                surface_dim: n.tone(6),
                surface_bright: n.tone(24),
                surface_container_lowest: n.tone(4),
                surface_container_low: n.tone(10),
                surface_container: n.tone(12),
                surface_container_high: n.tone(17),
                surface_container_highest: n.tone(22),
                on_surface_variant: nv.tone(80),
                outline: nv.tone(60),
                outline_variant: nv.tone(30),
                error: err.tone(80),
                error_container: err.tone(30),
                on_error_container: err.tone(90),
            }
        } else {
            Self {
                primary: p.tone(40),
                on_primary: p.tone(100),
                primary_container: p.tone(90),
                on_primary_container: p.tone(10),
                secondary_container: s.tone(90),
                on_secondary_container: s.tone(10),
                tertiary_container: t.tone(90),
                on_tertiary_container: t.tone(10),
                surface: n.tone(98),
                on_surface: n.tone(10),
                surface_dim: n.tone(87),
                surface_bright: n.tone(98),
                surface_container_lowest: n.tone(100),
                surface_container_low: n.tone(96),
                surface_container: n.tone(94),
                surface_container_high: n.tone(92),
                surface_container_highest: n.tone(90),
                on_surface_variant: nv.tone(30),
                outline: nv.tone(50),
                outline_variant: nv.tone(80),
                error: err.tone(40),
                error_container: err.tone(90),
                on_error_container: err.tone(10),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hct_roundtrip_baseline_purple() {
        let hct = Hct::from_rgb([0x67, 0x50, 0xA4]);
        // CIE L* of sRGB #6750A4 (D65): Y = 0.1130122219.
        assert!((hct.tone - 40.083244).abs() < 0.001);
        let back = Hct::to_rgb(hct.hue, hct.chroma, hct.tone);
        assert!((back[0] as i32 - 0x67).abs() <= 2);
        assert!((back[1] as i32 - 0x50).abs() <= 2);
        assert!((back[2] as i32 - 0xA4).abs() <= 2);
    }

    #[test]
    fn tonal_spot_light_and_dark_produce_distinct_surfaces() {
        let light = SchemeTonalSpot::from_rgb([0x1E, 0x88, 0xE5], false);
        let dark = SchemeTonalSpot::from_rgb([0x1E, 0x88, 0xE5], true);
        assert!(light.surface.r() > 220 && dark.surface.r() < 30);
        assert_eq!(light.on_primary, Color32::WHITE);
    }
}
