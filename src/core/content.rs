//! 3.0 扩展内容加载器：战役 50 关、成就 36 项、定式学堂 15 关与残局 1,000 道（含 Base64 位解压）。

use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
pub struct CampaignChapterDef {
    pub id: u8,
    pub title_key: String,
    pub name: String,
    pub range: [usize; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct CampaignLevelDef {
    pub id: usize,
    pub chapter: u8,
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub no_guess: bool,
    pub no_hint: bool,
    pub no_undo: bool,
    pub par_ms: u64,
    #[serde(default)]
    pub time_limit_sec: Option<u64>,
    #[serde(default)]
    pub fog: bool,
    #[serde(default)]
    pub no_mistake: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CampaignPack {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub chapters: Vec<CampaignChapterDef>,
    #[serde(default)]
    pub levels: Vec<CampaignLevelDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AchievementItemDef {
    pub id: String,
    pub category: String,
    pub category_name: String,
    pub title: String,
    pub desc: String,
    pub tier: String,
    pub condition: String,
    pub target: u32,
    #[serde(default)]
    pub badge_asset: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct AchievementPack {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub achievements: Vec<AchievementItemDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TutorialLessonDef {
    pub id: usize,
    pub slug: String,
    pub title: String,
    pub tip: String,
    #[serde(default)]
    pub highlight_links: Vec<[usize; 2]>,
    #[serde(default)]
    pub diagram_asset: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TutorialPack {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub lessons: Vec<TutorialLessonDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EndgameEntryDef {
    pub id: usize,
    pub stars: u8,
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub sr: usize,
    pub sc: usize,
    pub bv3: usize,
    pub mines_b64: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct EndgamePack {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub distribution: [usize; 5],
    #[serde(default)]
    pub puzzles: Vec<EndgameEntryDef>,
}

const FALLBACK_CAMPAIGN: &str =
    include_str!("../../android/app/src/main/assets/puzzles/campaign.json");
const FALLBACK_ACHIEVEMENTS: &str =
    include_str!("../../android/app/src/main/assets/puzzles/achievements.json");
const FALLBACK_TUTORIAL: &str =
    include_str!("../../android/app/src/main/assets/puzzles/tutorial_15.json");
const FALLBACK_ENDGAMES: &str =
    include_str!("../../android/app/src/main/assets/puzzles/endgames_1000.json");

static CAMPAIGN: OnceLock<CampaignPack> = OnceLock::new();
static ACHIEVEMENTS: OnceLock<AchievementPack> = OnceLock::new();
static TUTORIAL: OnceLock<TutorialPack> = OnceLock::new();
static ENDGAMES: OnceLock<EndgamePack> = OnceLock::new();

pub fn campaign_pack() -> &'static CampaignPack {
    CAMPAIGN.get_or_init(|| {
        let json = crate::platform::jni_bridge::read_asset_string("puzzles/campaign.json");
        json.as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .or_else(|| serde_json::from_str(FALLBACK_CAMPAIGN).ok())
            .unwrap_or_default()
    })
}

pub fn achievement_pack() -> &'static AchievementPack {
    ACHIEVEMENTS.get_or_init(|| {
        let json = crate::platform::jni_bridge::read_asset_string("puzzles/achievements.json");
        json.as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .or_else(|| serde_json::from_str(FALLBACK_ACHIEVEMENTS).ok())
            .unwrap_or_default()
    })
}

pub fn tutorial_pack() -> &'static TutorialPack {
    TUTORIAL.get_or_init(|| {
        let json = crate::platform::jni_bridge::read_asset_string("puzzles/tutorial_15.json");
        json.as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .or_else(|| serde_json::from_str(FALLBACK_TUTORIAL).ok())
            .unwrap_or_default()
    })
}

pub fn endgame_pack() -> &'static EndgamePack {
    ENDGAMES.get_or_init(|| {
        let json = crate::platform::jni_bridge::read_asset_string("puzzles/endgames_1000.json");
        json.as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .or_else(|| serde_json::from_str(FALLBACK_ENDGAMES).ok())
            .unwrap_or_default()
    })
}

/// 解码 RFC 4648 Base64（零额外依赖）。
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    let last_idx = clean.len().saturating_sub(4);
    for (offset, chunk) in clean.chunks(4).enumerate() {
        let is_last = offset * 4 == last_idx;
        if !is_last && chunk.contains(&b'=') {
            return None;
        }
        if chunk[2] == b'=' && chunk[3] != b'=' {
            return None;
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let c = if chunk[2] == b'=' { 0 } else { val(chunk[2])? };
        let d = if chunk[3] == b'=' { 0 } else { val(chunk[3])? };
        let n = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

/// 解包残局位压缩雷盘（返回 `rows * cols` 布尔数组，`true` = 地雷）。
pub fn unpack_mines(entry: &EndgameEntryDef) -> Option<Vec<bool>> {
    let bytes = decode_base64(&entry.mines_b64)?;
    let total = entry.rows.checked_mul(entry.cols)?;
    if bytes.len() * 8 < total {
        return None;
    }
    let mut mines = Vec::with_capacity(total);
    for idx in 0..total {
        mines.push(((bytes[idx / 8] >> (idx % 8)) & 1) == 1);
    }
    Some(mines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_content_packs_load_expected_counts() {
        assert_eq!(campaign_pack().chapters.len(), 5);
        assert_eq!(campaign_pack().levels.len(), 50);
        assert_eq!(achievement_pack().achievements.len(), 36);
        assert_eq!(tutorial_pack().lessons.len(), 15);
    }

    #[test]
    fn base64_mine_unpack_roundtrip() {
        let entry = EndgameEntryDef {
            id: 1,
            stars: 1,
            rows: 2,
            cols: 4,
            mines: 2,
            sr: 0,
            sc: 0,
            bv3: 1,
            // bits: 0b0001_0010 = 0x12 -> "Eg=="
            mines_b64: "Eg==".to_string(),
        };
        let mines = unpack_mines(&entry).unwrap();
        assert_eq!(mines, vec![false, true, false, false, true, false, false, false]);
    }
}
