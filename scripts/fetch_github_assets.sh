#!/usr/bin/env bash
set -euo pipefail

# 从已核验的 GitHub 开源/CC0 仓库拉取 3.0 所需二进制资源（需联网 + curl/unzip/ffmpeg/pyftsubset）。
# 用法：bash scripts/fetch_github_assets.sh

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TMP="$ROOT/.asset_cache"
ASSETS="$ROOT/android/app/src/main/assets"
mkdir -p "$TMP" "$ASSETS/fonts" "$ASSETS/audio/mechanical" "$ASSETS/audio/electronic" \
  "$ASSETS/audio/wooden" "$ASSETS/audio/soft" "$ASSETS/audio/bgm"

echo "=== 1. 下载字体（SIL OFL 1.1）==="
if [ ! -f "$TMP/JetBrainsMono-2.304.zip" ]; then
  curl -L -o "$TMP/JetBrainsMono-2.304.zip" \
    "https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip"
fi
unzip -jo "$TMP/JetBrainsMono-2.304.zip" "fonts/ttf/JetBrainsMono-Bold.ttf" -d "$TMP"
cp "$TMP/JetBrainsMono-Bold.ttf" "$ASSETS/fonts/num_mono_bold.ttf"

if [ ! -f "$TMP/08_NotoSansCJKsc.zip" ]; then
  curl -L -o "$TMP/08_NotoSansCJKsc.zip" \
    "https://github.com/notofonts/noto-cjk/releases/download/Sans2.004/08_NotoSansCJKsc.zip"
fi
unzip -jo "$TMP/08_NotoSansCJKsc.zip" "NotoSansCJKsc-Regular.otf" "NotoSansCJKsc-Bold.otf" -d "$TMP"

if command -v pyftsubset >/dev/null 2>&1; then
  echo "Subsetting NotoSansCJKsc to GB2312 + common UI symbols..."
  UNICODES="U+0020-007E,U+00A0-00FF,U+2000-206F,U+2190-21FF,U+2600-26FF,U+3000-303F,U+4E00-9FFF,U+FF00-FFEF"
  pyftsubset "$TMP/NotoSansCJKsc-Regular.otf" --unicodes="$UNICODES" --output-file="$ASSETS/fonts/noto_sc_regular.ttf" --flavor=
  pyftsubset "$TMP/NotoSansCJKsc-Bold.otf" --unicodes="$UNICODES" --output-file="$ASSETS/fonts/noto_sc_bold.ttf" --flavor=
else
  echo "[WARN] pyftsubset 未安装；请先 pip install fonttools 后再裁剪，避免直接打包完整 16 MB CJK 字体。"
  cp "$TMP/NotoSansCJKsc-Regular.otf" "$ASSETS/fonts/noto_sc_regular.ttf"
  cp "$TMP/NotoSansCJKsc-Bold.otf" "$ASSETS/fonts/noto_sc_bold.ttf"
fi

echo "=== 2. 下载 Kenney UI Audio（CC0 1.0）==="
if [ ! -d "$TMP/kenney-ui-audio" ]; then
  git clone --depth 1 "https://github.com/Calinou/kenney-ui-audio.git" "$TMP/kenney-ui-audio"
fi
echo "已克隆 Calinou/kenney-ui-audio (CC0 1.0) 至 $TMP/kenney-ui-audio"

if command -v ffmpeg >/dev/null 2>&1; then
  # 示例：将 Kenney 采样统一转码为 44.1 kHz 单声道 Vorbis、-14 LUFS、去首尾静音
  convert_sfx() {
    local src="$1" dst="$2"
    ffmpeg -y -hide_banner -loglevel error -i "$src" \
      -af "silenceremove=start_periods=1:start_threshold=-50dB,areverse,silenceremove=start_periods=1:start_threshold=-50dB,areverse,loudnorm=I=-14:TP=-1.5:LRA=11" \
      -ac 1 -ar 44100 -c:a libvorbis -q:a 4 "$dst"
  }
  WAV_DIR="$TMP/kenney-ui-audio/addons/kenney_ui_audio"
  if [ -d "$WAV_DIR" ]; then
    MAP=(
      "reveal_single:click1.wav"
      "reveal_chord:click2.wav"
      "flag:switch1.wav"
      "unflag:switch2.wav"
      "undo:click3.wav"
      "question:rollover1.wav"
      "deny:switch10.wav"
      "hint:rollover2.wav"
      "new_game:click4.wav"
      "explode:switch30.wav"
      "win:switch15.wav"
      "tap:click5.wav"
      "select:rollover3.wav"
      "unlock:switch20.wav"
    )
    for pair in "${MAP[@]}"; do
      name="${pair%%:*}"
      file="${pair##*:}"
      if [ -f "$WAV_DIR/$file" ]; then
        convert_sfx "$WAV_DIR/$file" "$ASSETS/audio/mechanical/${name}.ogg"
      fi
    done
    echo "已完成 mechanical 音效包 14 个 OGG 转码；其余 3 套包请按相同规范从 CC0 素材源替换。"
  fi
else
  echo "[WARN] ffmpeg 未安装，跳过 OGG/Opus 标准化转码。"
fi

echo "=== 3. 运行资源审计 ==="
python3 "$ROOT/scripts/audit_assets.py"
