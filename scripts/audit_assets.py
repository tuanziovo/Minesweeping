#!/usr/bin/env python3
"""CI 资源审计脚本：校验 JSON 结构、多语言键一致性、14 音效文件命名及体量预算。

默认模式会严格校验所有结构化 JSON 与 i18n 一致性，并对待填充的二进制媒体输出告警；
发布前可执行 `python3 scripts/audit_assets.py --strict-media` 进行全量强制阻断校验。
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "android" / "app" / "src" / "main" / "assets"

EXPECTED_SFX = [
    "reveal_single.ogg",
    "reveal_chord.ogg",
    "flag.ogg",
    "unflag.ogg",
    "undo.ogg",
    "question.ogg",
    "deny.ogg",
    "hint.ogg",
    "new_game.ogg",
    "explode.ogg",
    "win.ogg",
    "tap.ogg",
    "select.ogg",
    "unlock.ogg",
]
EXPECTED_SFX_PACKS = ["mechanical", "electronic", "wooden", "soft"]
EXPECTED_FONTS = ["noto_sc_regular.ttf", "noto_sc_bold.ttf", "num_mono_bold.ttf"]
EXPECTED_BGM = ["rain_loop.opus", "minimal_piano.opus"]
EXPECTED_LANGS = ["zh-CN", "zh-TW", "en", "ja"]
BUDGET_BYTES = int(26.0 * 1024 * 1024)


def check_i18n(errors: list[str]) -> None:
    keys_by_lang: dict[str, set[str]] = {}
    for lang in EXPECTED_LANGS:
        p = ASSETS / "i18n" / f"{lang}.json"
        if not p.exists():
            errors.append(f"Missing i18n pack: {p}")
            continue
        data = json.loads(p.read_text(encoding="utf-8"))
        if not isinstance(data, dict) or not data:
            errors.append(f"Invalid i18n JSON: {p}")
            continue
        keys_by_lang[lang] = set(data.keys())

    if "zh-CN" in keys_by_lang:
        base = keys_by_lang["zh-CN"]
        for lang, keys in keys_by_lang.items():
            if keys != base:
                missing = sorted(base - keys)
                extra = sorted(keys - base)
                errors.append(f"i18n mismatch in {lang}: missing={missing}, extra={extra}")


def check_puzzles(errors: list[str]) -> None:
    camp_path = ASSETS / "puzzles" / "campaign.json"
    if not camp_path.exists():
        errors.append("Missing puzzles/campaign.json")
    else:
        camp = json.loads(camp_path.read_text(encoding="utf-8"))
        if len(camp.get("chapters", [])) != 5 or len(camp.get("levels", [])) != 50:
            errors.append("campaign.json must contain 5 chapters and 50 levels")

    ach_path = ASSETS / "puzzles" / "achievements.json"
    if not ach_path.exists():
        errors.append("Missing puzzles/achievements.json")
    else:
        ach = json.loads(ach_path.read_text(encoding="utf-8"))
        if len(ach.get("achievements", [])) != 36:
            errors.append("achievements.json must contain 36 achievements")

    tut_path = ASSETS / "puzzles" / "tutorial_15.json"
    if not tut_path.exists():
        errors.append("Missing puzzles/tutorial_15.json")
    else:
        tut = json.loads(tut_path.read_text(encoding="utf-8"))
        if len(tut.get("lessons", [])) != 15:
            errors.append("tutorial_15.json must contain 15 lessons")


def check_media(errors: list[str], warnings: list[str], strict: bool) -> None:
    target = errors if strict else warnings

    for fn in EXPECTED_FONTS:
        p = ASSETS / "fonts" / fn
        if not p.exists():
            target.append(f"Pending font binary: assets/fonts/{fn}")

    for pack in EXPECTED_SFX_PACKS:
        missing = [fn for fn in EXPECTED_SFX if not (ASSETS / "audio" / pack / fn).exists()]
        if missing:
            target.append(f"Pending SFX pack '{pack}': {len(missing)}/14 missing")

    for bgm in EXPECTED_BGM:
        if not (ASSETS / "audio" / "bgm" / bgm).exists():
            target.append(f"Pending BGM binary: assets/audio/bgm/{bgm}")

    total_bytes = sum(f.stat().st_size for f in ASSETS.rglob("*") if f.is_file())
    if total_bytes > BUDGET_BYTES:
        errors.append(f"assets/ size {total_bytes / (1024*1024):.2f} MB exceeds 26 MB safety ceiling")
    print(f"Assets total size: {total_bytes / 1024:.1f} KB (budget target ~24.5 MB)")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--strict-media", action="store_true", help="Fail if binary media assets are not yet populated")
    args = parser.parse_args()

    errors: list[str] = []
    warnings: list[str] = []

    check_i18n(errors)
    check_puzzles(errors)
    check_media(errors, warnings, args.strict_media)

    for w in warnings:
        print(f"[WARN] {w}")
    for e in errors:
        print(f"[ERROR] {e}")

    if errors:
        return 1
    print("Asset audit passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
