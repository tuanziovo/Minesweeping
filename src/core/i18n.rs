//! 最小多语言引擎（`t("key")` 统一调用）。
//!
//! 优先从 `assets/i18n/<lang>.json` 按需加载（Android 走 AssetManager，桌面端走本地目录），
//! 未命中时回退至编译期内嵌的 `zh-CN.json`，最后回退到 key 本身。

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    ZhCN,
    ZhTW,
    En,
    Ja,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhCN => "zh-CN",
            Lang::ZhTW => "zh-TW",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "zh-TW" | "zh_TW" | "zh-Hant" => Lang::ZhTW,
            "en" | "en-US" | "en-GB" => Lang::En,
            "ja" | "ja-JP" => Lang::Ja,
            _ => Lang::ZhCN,
        }
    }

    pub const ALL: [Lang; 4] = [Lang::ZhCN, Lang::ZhTW, Lang::En, Lang::Ja];
}

struct I18nState {
    lang: Lang,
    table: HashMap<String, String>,
    fallback: HashMap<String, String>,
}

const FALLBACK_ZH_CN: &str = include_str!("../../android/app/src/main/assets/i18n/zh-CN.json");

static STATE: OnceLock<RwLock<I18nState>> = OnceLock::new();

fn parse_map(json: &str) -> HashMap<String, String> {
    serde_json::from_str::<HashMap<String, String>>(json).unwrap_or_default()
}

fn state() -> &'static RwLock<I18nState> {
    STATE.get_or_init(|| {
        let fallback = parse_map(FALLBACK_ZH_CN);
        RwLock::new(I18nState {
            lang: Lang::ZhCN,
            table: fallback.clone(),
            fallback,
        })
    })
}

/// 切换语言并从 `assets/i18n/<lang>.json` 读取文案表。
pub fn set_lang(lang: Lang) {
    let loaded = crate::platform::jni_bridge::read_asset_string(&format!(
        "i18n/{}.json",
        lang.code()
    ))
    .map(|s| parse_map(&s));

    if let Ok(mut guard) = state().write() {
        guard.lang = lang;
        guard.table = match loaded {
            Some(map) if !map.is_empty() => map,
            _ => guard.fallback.clone(),
        };
    }
}

pub fn current_lang() -> Lang {
    state().read().map(|g| g.lang).unwrap_or(Lang::ZhCN)
}

/// 查询翻译文本，缺失时依次回退 `zh-CN` 与 `key`。
pub fn t(key: &str) -> String {
    if let Ok(guard) = state().read() {
        if let Some(v) = guard.table.get(key) {
            return v.clone();
        }
        if let Some(v) = guard.fallback.get(key) {
            return v.clone();
        }
    }
    key.to_string()
}

/// 查询并替换 `{name}` 占位符。
pub fn t_fmt(key: &str, vars: &[(&str, String)]) -> String {
    let mut out = t(key);
    for (name, val) in vars {
        out = out.replace(&format!("{{{name}}}"), val);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_keys_resolve_and_format() {
        assert!(!t("mode.puzzles.title").is_empty());
        assert_eq!(
            t_fmt("mode.campaign.sub", &[("done", "8".into()), ("total", "50".into()), ("stars", "8".into())]),
            "8 / 50 关 · 8 星"
        );
    }
}
