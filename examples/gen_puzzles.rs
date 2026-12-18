//! 离线生成 1,000 道唯一可解无猜残局库（1–5 星：150 / 150 / 350 / 250 / 100）。
//!
//! 运行方式：
//! ```bash
//! cargo run --release --example gen_puzzles
//! ```
//! 产物：`android/app/src/main/assets/puzzles/endgames_1000.json`（位压缩 Base64）。

use minesweeper_apk::core::solver::{calc_3bv, gen_board, is_solvable, Mulberry32};
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Serialize)]
struct EndgameEntry {
    id: usize,
    stars: u8,
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    bv3: usize,
    /// 位压缩雷盘（1 = 雷，0 = 安全），按行主序打包后经 Base64 编码。
    mines_b64: String,
}

#[derive(Serialize)]
struct EndgamePack {
    version: u32,
    total: usize,
    distribution: [usize; 5],
    puzzles: Vec<EndgameEntry>,
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn pack_mines(board: &[i8]) -> String {
    let mut bytes = vec![0u8; (board.len() + 7) / 8];
    for (idx, &v) in board.iter().enumerate() {
        if v == -1 {
            bytes[idx / 8] |= 1u8 << (idx % 8);
        }
    }
    encode_base64(&bytes)
}

fn main() {
    // 1–5 星配比：150 / 150 / 350 / 250 / 100
    let tiers: [(u8, usize, usize, usize, usize); 5] = [
        (1, 150, 7, 7, 8),
        (2, 150, 9, 9, 13),
        (3, 350, 12, 12, 24),
        (4, 250, 14, 14, 34),
        (5, 100, 16, 16, 46),
    ];

    let mut rng = Mulberry32::new(0x2026_0300);
    let mut puzzles = Vec::with_capacity(1000);
    let mut next_id = 1usize;

    for (stars, quota, rows, cols, mines) in tiers {
        let sr = rows / 2;
        let sc = cols / 2;
        let mut produced = 0usize;
        let mut attempts = 0usize;

        while produced < quota {
            attempts += 1;
            let board = gen_board(rows, cols, mines, sr, sc, Some(&mut rng));
            // 两次独立超时校验，确保唯一可解无猜
            let d1 = Instant::now() + Duration::from_millis(80);
            if !is_solvable(&board, rows, cols, mines, sr, sc, d1) {
                continue;
            }
            let d2 = Instant::now() + Duration::from_millis(120);
            if !is_solvable(&board, rows, cols, mines, sr, sc, d2) {
                continue;
            }
            let bv3 = calc_3bv(&board, rows, cols);
            puzzles.push(EndgameEntry {
                id: next_id,
                stars,
                rows,
                cols,
                mines,
                sr,
                sc,
                bv3,
                mines_b64: pack_mines(&board),
            });
            next_id += 1;
            produced += 1;
        }
        eprintln!(
            "Star {stars}: generated {produced}/{quota} verified puzzles ({attempts} attempts)"
        );
    }

    let pack = EndgamePack {
        version: 1,
        total: puzzles.len(),
        distribution: [150, 150, 350, 250, 100],
        puzzles,
    };

    let out_path = Path::new("android/app/src/main/assets/puzzles/endgames_1000.json");
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).expect("create puzzles dir");
    }
    let json = serde_json::to_string(&pack).expect("serialize endgames");
    fs::write(out_path, json).expect("write endgames_1000.json");
    println!("Wrote {} puzzles to {}", pack.total, out_path.display());
}
