#!/usr/bin/env python3
"""静态一致性校验脚本（无需 rustc/cargo 即可拦截常见拆分/重构与包名/资源回归）。"""

from __future__ import annotations

import base64
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    errors: list[str] = []

    # 1. Verify no leftover legacy package id in active code/build configs
    for rel in [
        "android/app/build.gradle",
        "android/app/src/main/java/io/github/logicmine/sweep/MainActivity.java",
        "src/platform/android_input.rs",
    ]:
        p = ROOT / rel
        if not p.exists():
            errors.append(f"Missing required file: {rel}")
            continue
        txt = p.read_text(encoding="utf-8")
        if "com.minesweeper.game" in txt or "com_minesweeper_game" in txt:
            errors.append(f"Legacy package identifier still present in {rel}")

    # 2. Verify Cargo.toml / build.gradle version alignment
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    gradle = (ROOT / "android/app/build.gradle").read_text(encoding="utf-8")
    m_c = re.search(r'^version\s*=\s*"([^"]+)"', cargo, re.M)
    m_g = re.search(r'versionName\s+"([^"]+)"', gradle)
    if not m_c or not m_g or m_c.group(1) != m_g.group(1):
        errors.append(f"Version mismatch: Cargo.toml={m_c.group(1) if m_c else None} vs build.gradle={m_g.group(1) if m_g else None}")
    if "useLegacyPackaging = false" not in gradle:
        errors.append("build.gradle must set packaging.jniLibs.useLegacyPackaging = false for 16 KB alignment")

    # 3. Verify Palette fields referenced in UI modules exist
    theme_src = (ROOT / "src/ui/theme.rs").read_text(encoding="utf-8")
    mp = re.search(r"pub struct Palette \{([^}]+)\}", theme_src, re.S)
    pal_fields = set(re.findall(r"pub ([a-z_0-9]+):", mp.group(1))) if mp else set()
    for p in list((ROOT / "src/ui/ui_settings").glob("*.rs")) + [ROOT / "src/ui/ui.rs"]:
        used = set(re.findall(r"\bpal\.([a-z_0-9]+)", p.read_text(encoding="utf-8")))
        missing = sorted(used - pal_fields)
        if missing:
            errors.append(f"Missing Palette field(s) in {p.relative_to(ROOT)}: {missing}")

    # 4. Verify MetaData fields referenced in key modules exist
    models_src = (ROOT / "src/core/models.rs").read_text(encoding="utf-8")
    mm = re.search(r"pub struct MetaData \{([^}]+)\}", models_src, re.S)
    meta_fields = set(re.findall(r"pub ([a-z_0-9]+):", mm.group(1))) if mm else set()
    allowed_methods = {"migrate_legacy_campaign", "total_campaign_stars", "default"}
    for rel in ["src/ui/ui_settings/campaign.rs", "src/ui/ui_settings/achievements.rs", "src/ui/ui.rs"]:
        p = ROOT / rel
        used = set(re.findall(r"\bmeta\.([a-z_0-9]+)", p.read_text(encoding="utf-8"))) - allowed_methods
        missing = sorted(used - meta_fields)
        if missing:
            errors.append(f"Missing MetaData field(s) in {rel}: {missing}")

    # 5. Verify endgames_1000.json bit-unpacking & mine counts
    eg_path = ROOT / "android/app/src/main/assets/puzzles/endgames_1000.json"
    if eg_path.exists():
        eg = json.loads(eg_path.read_text(encoding="utf-8"))
        if eg.get("total") != 1000 or len(eg.get("puzzles", [])) != 1000:
            errors.append("endgames_1000.json must contain 1000 puzzles")
        else:
            for item in eg["puzzles"]:
                raw = base64.b64decode(item["mines_b64"])
                total = item["rows"] * item["cols"]
                mines = sum(((raw[i // 8] >> (i % 8)) & 1) for i in range(total))
                if mines != item["mines"]:
                    errors.append(f"Puzzle #{item['id']} mine count mismatch: got {mines}, expected {item['mines']}")
                    break
    else:
        errors.append("Missing endgames_1000.json")


    # 6. Verify no unchecked CAMPAIGN_LEVELS[...] indexing in game.rs
    game_src = (ROOT / "src/core/game.rs").read_text(encoding="utf-8")
    if "CAMPAIGN_LEVELS[" in game_src:
        errors.append("game.rs still contains unchecked CAMPAIGN_LEVELS[...] indexing")

    # 7. Verify campaign.json timed levels satisfy par_ms <= time_limit_sec * 1000
    camp_path = ROOT / "android/app/src/main/assets/puzzles/campaign.json"
    if camp_path.exists():
        camp = json.loads(camp_path.read_text(encoding="utf-8"))
        for lv in camp.get("levels", []):
            tl = lv.get("time_limit_sec")
            if tl is not None and lv.get("par_ms", 0) > tl * 1000:
                errors.append(f"campaign.json level {lv['id']}: par_ms ({lv['par_ms']}) > time_limit_sec*1000 ({tl*1000})")

    # 8. Verify streak achievements use max_daily_streak(&meta.daily) (directly or via eval_achievement_progress)
    ach_src = (ROOT / "src/ui/ui_settings/achievements.rs").read_text(encoding="utf-8")
    if "max_daily_streak(&meta.daily)" not in ach_src and "max_daily_streak(&meta.daily)" not in models_src:
        errors.append("achievements.rs/models.rs must use max_daily_streak(&meta.daily) for daily_streak_7/30")

    # 9. Verify merge_meta covers all 3.0 MetaData fields
    storage_src = (ROOT / "src/platform/storage.rs").read_text(encoding="utf-8")
    m_mm = re.search(r"pub fn merge_meta\([^)]*\) -> MetaData \{(.*?)\n\}", storage_src, re.S)
    if not m_mm:
        errors.append("Could not locate merge_meta in storage.rs")
    else:
        mm_body = m_mm.group(1)
        for req in [
            "camp_stars",
            "endgames_done",
            "tutorials_done",
            "themes_used",
            "sfx_used",
            "replays_watched",
            "best_3bvs",
            "best_ioe",
        ]:
            if f"out.{req}" not in mm_body:
                errors.append(f"merge_meta missing field merge for: {req}")

    # 10. Verify game.rs uses 36-item achievement_pack & eval_achievement_progress
    if "achievement_pack()" not in game_src or "eval_achievement_progress" not in game_src:
        errors.append("game.rs must use achievement_pack() and eval_achievement_progress")

    # 11. Verify build.gradle disables compression for opus/ogg audio assets
    if "noCompress 'opus', 'ogg'" not in gradle:
        errors.append("build.gradle must configure androidResources.noCompress for opus/ogg")

    # 12. Verify cross-file version consistency against Cargo.toml
    ver = m_c.group(1) if m_c else ""
    if ver:
        for ip in sorted((ROOT / "android/app/src/main/assets/i18n").glob("*.json")):
            av = json.loads(ip.read_text(encoding="utf-8")).get("about.version", "")
            if ver not in av:
                errors.append(f"{ip.relative_to(ROOT)} about.version '{av}' missing '{ver}'")
        cl = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
        if f"## v{ver}" not in cl:
            errors.append(f"CHANGELOG.md missing section '## v{ver}'")

    # 13. Verify game.rs consumes campaign modifiers
    for mod_field in ["no_hint", "no_undo", "time_limit_sec", "no_mistake"]:
        if mod_field not in game_src:
            errors.append(f"game.rs does not enforce campaign modifier: {mod_field}")

    # 14. Verify every external fun in NativeBridge.kt has a matching export in compose_jni.rs
    nb_path = ROOT / "android/app/src/main/java/io/github/logicmine/sweep/NativeBridge.kt"
    cj_path = ROOT / "src/platform/compose_jni.rs"
    if nb_path.exists() and cj_path.exists():
        nb_src = nb_path.read_text(encoding="utf-8")
        cj_src = cj_path.read_text(encoding="utf-8")
        for fn_name in re.findall(r"external\s+fun\s+([A-Za-z0-9_]+)\s*\(", nb_src):
            sym = f"Java_io_github_logicmine_sweep_NativeBridge_{fn_name}"
            if sym not in cj_src:
                errors.append(f"NativeBridge.{fn_name} missing JNI export {sym} in compose_jni.rs")

    # 15. Verify proguard-rules.pro exists and keeps NativeBridge
    pg_path = ROOT / "android/app/proguard-rules.pro"
    if not pg_path.exists():
        errors.append("Missing android/app/proguard-rules.pro")
    elif "io.github.logicmine.sweep.NativeBridge" not in pg_path.read_text(encoding="utf-8"):
        errors.append("proguard-rules.pro must keep io.github.logicmine.sweep.NativeBridge")

    if errors:
        for e in errors:
            print(f"[ERROR] {e}")
        return 1
    print("All static invariants passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
