//! Compose Material 3 外壳专用 JNI 入口。
//! 由 `OnceLock<Mutex<EngineHost>>` 统一托管 `GameState` / `MetaData` / `Settings` / `AudioEngine`，
//! 与 `NativeBridge.kt` 的全部 14 个 `external fun` 一一对应。

#![cfg(target_os = "android")]

use std::sync::{Mutex, OnceLock};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

use crate::core::content::{achievement_pack, campaign_pack, endgame_pack};
use crate::core::game::GameState;
use crate::core::models::{
    eval_achievement_progress, BoardConfig, Difficulty, GameMode, MetaData, Settings,
};
use crate::platform::audio::AudioEngine;
use crate::platform::storage;

struct EngineHost {
    game: GameState,
    meta: MetaData,
    settings: Settings,
    audio: AudioEngine,
}

static ENGINE: OnceLock<Mutex<EngineHost>> = OnceLock::new();

fn with_engine<R>(f: impl FnOnce(&mut EngineHost) -> R) -> Option<R> {
    let lock = ENGINE.get_or_init(|| {
        let settings = storage::load_settings();
        let meta = storage::load_meta();
        let game = storage::load_active_game().unwrap_or_else(|| GameState::new(&settings));
        let mut audio = AudioEngine::new();
        audio.set_haptics_enabled(settings.haptics_enabled);
        audio.set_sfx_pack(&settings.sfx_pack);
        audio.set_bgm(&settings.bgm_track, settings.bgm_volume, settings.sound_enabled);
        Mutex::new(EngineHost {
            game,
            meta,
            settings,
            audio,
        })
    });
    let mut guard = lock.lock().ok()?;
    Some(f(&mut guard))
}

fn return_json(env: &mut JNIEnv, json: &str) -> jstring {
    env.new_string(json)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn snapshot_json(host: &EngineHost) -> String {
    let g = &host.game;
    let total = g.rows.saturating_mul(g.cols);
    let mut cells = Vec::with_capacity(total);
    for i in 0..total {
        // 0=未翻开, 1=旗, 2=问号, 3=雷(仅结束), 4..=12 表示数字 0..=8
        let code: i8 = if g.revealed.get(i).copied().unwrap_or(false) {
            let v = g.board.get(i).copied().unwrap_or(0);
            if v < 0 { 3 } else { 4 + v }
        } else if g.flagged.get(i).copied().unwrap_or(false) {
            1
        } else if g.questioned.get(i).copied().unwrap_or(false) {
            2
        } else {
            0
        };
        cells.push(code);
    }
    let cdef = g.active_campaign_def();
    let won = g.game_over && g.exploded_idx.is_none();
    serde_json::json!({
        "rows": g.rows,
        "cols": g.cols,
        "mines": g.mines,
        "flagCount": g.flag_count,
        "timeMs": g.time_ms,
        "gameOver": g.game_over,
        "win": won,
        "firstClick": g.first_click,
        "canUndo": g.can_undo(),
        "fog": cdef.map_or(false, |d| d.fog),
        "noHint": cdef.map_or(false, |d| d.no_hint),
        "noUndo": cdef.map_or(false, |d| d.no_undo),
        "noMistake": cdef.map_or(false, |d| d.no_mistake),
        "timeLimitSec": cdef.and_then(|d| d.time_limit_sec),
        "toast": g.toast_msg.as_ref().map(|(m, _)| m.clone()),
        "cells": cells,
    })
    .to_string()
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_initEngine(
    mut env: JNIEnv,
    _class: JClass,
    files_dir: JString,
) -> jboolean {
    let Ok(dir) = env.get_string(&files_dir) else {
        return JNI_FALSE;
    };
    let path: String = dir.into();
    storage::init_storage_dir(std::path::PathBuf::from(path));
    // 幂等预热 EngineHost
    let _ = with_engine(|_| ());
    JNI_TRUE
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_getMetaJson(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| serde_json::to_string(&h.meta).unwrap_or_else(|_| "{}".to_string()))
        .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_getSettingsJson(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| serde_json::to_string(&h.settings).unwrap_or_else(|_| "{}".to_string()))
        .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_saveSettingsJson(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jboolean {
    let Ok(raw) = env.get_string(&json) else {
        return JNI_FALSE;
    };
    let text: String = raw.into();
    let Ok(mut s) = serde_json::from_str::<Settings>(&text) else {
        return JNI_FALSE;
    };
    s.sanitize();
    let saved = with_engine(|h| {
        h.settings = s.clone();
        h.audio.set_haptics_enabled(h.settings.haptics_enabled);
        h.audio.set_sfx_pack(&h.settings.sfx_pack);
        h.audio
            .set_bgm(&h.settings.bgm_track, h.settings.bgm_volume, h.settings.sound_enabled);
        if h.meta.sfx_seen.insert(h.settings.sfx_pack.clone()) {
            h.meta.sfx_used = h.meta.sfx_used.max(h.meta.sfx_seen.len() as u32);
            storage::save_meta(&h.meta);
        }
        storage::save_settings(&h.settings)
    })
    .unwrap_or(false);
    if saved { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_markTutorialDone(
    _env: JNIEnv,
    _class: JClass,
    lesson_id: jint,
) -> jboolean {
    if lesson_id <= 0 {
        return JNI_FALSE;
    }
    let ok = with_engine(|h| {
        if h.meta.tutorials_cleared.insert(lesson_id as usize) {
            h.meta.tutorials_done = h.meta.tutorials_done.max(h.meta.tutorials_cleared.len() as u32);
            return storage::save_meta(&h.meta);
        }
        true
    })
    .unwrap_or(false);
    if ok { JNI_TRUE } else { JNI_FALSE }
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_getCampaignSummaryJson(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| {
        let total = campaign_pack().levels.len();
        let passed = h
            .meta
            .camp_stars
            .values()
            .filter(|&&s| s > 0)
            .count()
            .max(h.meta.camp);
        let stars = h.meta.total_campaign_stars();
        serde_json::json!({
            "passed": passed,
            "total": total,
            "stars": stars,
        })
        .to_string()
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_getAchievementsJson(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| {
        let pack = achievement_pack();
        let items: Vec<serde_json::Value> = pack
            .achievements
            .iter()
            .map(|a| {
                let cur = eval_achievement_progress(&a.condition, &h.meta);
                let unlocked = h.meta.ach.contains_key(&a.id)
                    || h.meta.ach.contains_key(&a.title)
                    || cur >= a.target;
                serde_json::json!({
                    "id": a.id,
                    "category": a.category,
                    "title": a.title,
                    "desc": a.desc,
                    "tier": a.tier,
                    "target": a.target,
                    "progress": cur.min(a.target),
                    "unlocked": unlocked,
                    "badge_asset": a.badge_asset,
                })
            })
            .collect();
        serde_json::Value::Array(items).to_string()
    })
    .unwrap_or_else(|| "[]".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_newGame(
    mut env: JNIEnv,
    _class: JClass,
    rows: jint,
    cols: jint,
    mines: jint,
    mode: JString,
) -> jstring {
    let mode_str: String = env.get_string(&mode).map(|s| s.into()).unwrap_or_default();
    let game_mode = if mode_str == "noguess" {
        GameMode::NoGuess
    } else {
        GameMode::Traditional
    };
    let r = (rows.max(5) as usize).min(100);
    let c = (cols.max(5) as usize).min(100);
    let max_m = (r * c).saturating_sub(9).max(1);
    let m = (mines.max(1) as usize).min(max_m);
    let json = with_engine(|h| {
        h.game.new_game(
            BoardConfig { rows: r, cols: c, mines: m },
            Difficulty::Custom,
            game_mode,
            None,
            &mut h.audio,
            h.settings.sound_enabled,
        );
        snapshot_json(h)
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_startCampaign(
    mut env: JNIEnv,
    _class: JClass,
    level_index: jint,
) -> jstring {
    let json = with_engine(|h| {
        if level_index >= 0 {
            h.game
                .start_campaign_level(level_index as usize, &h.settings, &mut h.audio);
        }
        snapshot_json(h)
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_startEndgame(
    mut env: JNIEnv,
    _class: JClass,
    puzzle_id: jint,
) -> jstring {
    let json = with_engine(|h| {
        if let Some(entry) = endgame_pack()
            .puzzles
            .iter()
            .find(|p| p.id == puzzle_id.max(0) as usize)
        {
            h.game
                .start_endgame(entry, &h.settings, &mut h.audio, &mut h.meta);
        }
        snapshot_json(h)
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_cellAction(
    mut env: JNIEnv,
    _class: JClass,
    row: jint,
    col: jint,
    action: jint,
) -> jstring {
    let json = with_engine(|h| {
        if row >= 0 && col >= 0 {
            let r = row as usize;
            let c = col as usize;
            if r < h.game.rows && c < h.game.cols {
                match action {
                    0 => h.game.reveal_cell(r, c, &h.settings, &mut h.audio, &mut h.meta),
                    1 => h.game.toggle_flag(r, c, &h.settings, &mut h.audio),
                    2 => h.game.chord_reveal(r, c, &h.settings, &mut h.audio, &mut h.meta),
                    _ => {}
                }
            }
        }
        snapshot_json(h)
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_undo(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| {
        h.game.perform_undo(&mut h.audio, h.settings.sound_enabled);
        snapshot_json(h)
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_requestHint(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| {
        h.game.request_hint(&h.settings, &mut h.audio, &mut h.meta);
        snapshot_json(h)
    })
    .unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}

#[no_mangle]
pub extern "system" fn Java_io_github_logicmine_sweep_NativeBridge_getBoardSnapshotJson(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let json = with_engine(|h| snapshot_json(h)).unwrap_or_else(|| "{}".to_string());
    return_json(&mut env, &json)
}
