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

    # 8. Verify achievements.rs uses max_daily_streak for streak achievements
    ach_src = (ROOT / "src/ui/ui_settings/achievements.rs").read_text(encoding="utf-8")
    if "max_daily_streak(&meta.daily)" not in ach_src:
        errors.append("achievements.rs must use max_daily_streak(&meta.daily) for daily_streak_7/30")

    if errors:
        for e in errors:
            print(f"[ERROR] {e}")
        return 1
    print("All static invariants passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
