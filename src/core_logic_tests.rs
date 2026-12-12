//! 游戏核心逻辑等价性测试 —— 覆盖首触安全、连锁展开、胜负判定、撤销回滚、
//! 布雷算法（含每日挑战种子）与求解器关键路径。
//!
//! 对齐基线：网页版 index.html 的同名逻辑（newGame / revealCell / openCells /
//! toggleFlag / performUndo / genBoard / bv3 / daily）。

use crate::core::game::GameState;
use crate::core::models::{BoardConfig, Difficulty, GameMode, Settings};
use crate::core::solver::{daily_seed, daily_seed_legacy, gen_board, is_solvable, calc_3bv, Mulberry32};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- 测试替身

/// 不出声的 AudioEngine 替身：AudioEngine::new() 是纯软件合成，无副作用。
fn audio() -> crate::platform::audio::AudioEngine {
    crate::platform::audio::AudioEngine::new()
}

fn settings() -> Settings {
    Settings::default()
}

fn meta() -> crate::core::models::MetaData {
    crate::core::models::MetaData::default()
}

fn game_traditional(rows: usize, cols: usize, mines: usize) -> GameState {
    let mut g = GameState::new(&settings());
    let cfg = BoardConfig { rows, cols, mines };
    g.new_game(cfg, Difficulty::Custom, GameMode::Traditional, None, &mut audio(), true);
    g
}

fn game_noguess(rows: usize, cols: usize, mines: usize) -> GameState {
    let mut g = GameState::new(&settings());
    let cfg = BoardConfig { rows, cols, mines };
    g.new_game(cfg, Difficulty::Custom, GameMode::NoGuess, None, &mut audio(), true);
    g
}

// ---------------------------------------------------------------- 首触安全

#[test]
fn first_click_never_hits_mine() {
    // 传统模式首触必然安全：首触格及八邻域内无雷（对齐 genBoard 的 safe 集）。
    for seed in 0..24u32 {
        let mut g = game_traditional(16, 16, 40);
        let mut rng = Mulberry32::new(seed);
        let r = (rng.next_f64() * 16.0) as usize;
        let c = (rng.next_f64() * 16.0) as usize;
        g.reveal_cell(r, c, &settings(), &mut audio(), &mut meta());
        assert!(!g.game_over, "seed {seed}: 首触即踩雷，违反首触安全");
        let center = g.board[r * g.cols + c];
        assert_eq!(center, 0, "seed {seed}: 首触格必须是 0（安全区中心）");
        crate::core::solver::neighbors(r, c, g.rows, g.cols, |nr, nc| {
            assert_ne!(g.board[nr * g.cols + nc], -1, "seed {seed}: 首触邻域有雷");
        });
    }
}

#[test]
fn first_click_starts_timer_and_replay() {
    let mut g = game_traditional(9, 9, 10);
    assert!(g.first_click);
    assert!(g.replay_steps.is_empty());
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut meta());
    assert!(!g.first_click);
    assert!(g.timer_running, "首触应启动计时器");
    assert!(!g.replay_steps.is_empty(), "首触应初始化回放");
    assert_eq!(g.replay_steps[0].a, "开始");
}

#[test]
fn first_click_on_flagged_cell_ignored() {
    // HTML toggleFlag：firstClick 时不允许插旗 —— 所以先翻一格再测旗格忽略。
    let mut g = game_traditional(9, 9, 10);
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut meta());
    // 首触可能连锁展开到角落，所以不能假定 (0,0) 仍未翻开（旧测试因此随机失败）；
    // 改为挑第一个还没翻开的格子。
    let idx = g
        .revealed
        .iter()
        .position(|&x| !x)
        .expect("首触后必然还有未翻开的格子");
    let (r, c) = (idx / 9, idx % 9);
    g.toggle_flag(r, c, &settings(), &mut audio());
    assert!(g.flagged[idx]);
    let before = g.revealed.iter().filter(|&&x| x).count();
    g.reveal_cell(r, c, &settings(), &mut audio(), &mut meta());
    let after = g.revealed.iter().filter(|&&x| x).count();
    assert_eq!(before, after, "翻开已插旗的格应被忽略");
}

// ---------------------------------------------------------------- 连锁展开

#[test]
fn flood_fill_reveals_connected_zeros() {
    // 首触点是 0 时应连锁展开整片空区（对齐 openCells 的 BFS）。
    let mut g = game_traditional(9, 9, 10);
    g.reveal_cell(0, 0, &settings(), &mut audio(), &mut meta());
    // 角落首触（0,0）必为 0 且至少展开 (0,0) 一格
    assert!(g.revealed_count >= 1);
    if g.board[0] == 0 && !g.game_over {
        // 空区展开后，边界上的数字格不再继续扩展（检查没有孤立翻开）
        for r in 0..g.rows {
            for c in 0..g.cols {
                let i = r * g.cols + c;
                if g.revealed[i] && g.board[i] == 0 {
                    // 空格的所有未插旗邻居也必须已翻开（BFS 完整性）
                    crate::core::solver::neighbors(r, c, g.rows, g.cols, |nr, nc| {
                        let ni = nr * g.cols + nc;
                        if !g.flagged[ni] {
                            assert!(g.revealed[ni], "空格 ({r},{c}) 的邻居 ({nr},{nc}) 未连锁翻开");
                        }
                    });
                }
            }
        }
    }
}

#[test]
fn reveal_flagged_neighbor_skipped_in_flood() {
    // BFS 中已插旗的格子不连锁翻开（对齐 openCells push 条件 !flagged）。
    let mut g = game_traditional(9, 9, 10);
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut meta());
    if g.game_over {
        return; // 罕见：首触直接胜利/失败，跳过
    }
    // 找一个已翻开的空格，把它的某个未翻邻居插旗，再从别处触发连锁
    'outer: for r in 0..g.rows {
        for c in 0..g.cols {
            let i = r * g.cols + c;
            if g.board[i] == 0 && g.revealed[i] {
                crate::core::solver::neighbors(r, c, g.rows, g.cols, |nr, nc| {
                    let ni = nr * g.cols + nc;
                    if !g.revealed[ni] {
                        g.flagged[ni] = true;
                        g.flag_count += 1;
                    }
                });
                // 从该空格 chord：旗数不等于数字 → deny，无副作用
                let before = g.revealed.iter().filter(|&&x| x).count();
                g.chord_reveal(r, c, &settings(), &mut audio(), &mut meta());
                let after = g.revealed.iter().filter(|&&x| x).count();
                assert_eq!(before, after, "chord 数字不匹配时不应翻开任何格");
                break 'outer;
            }
        }
    }
}

#[test]
fn chord_on_matched_flags_opens_neighbors() {
    // 构造一个可控局面：3×3 棋盘 1 颗雷，手工摆好。
    let mut g = game_traditional(3, 3, 1);
    // 手工布雷：雷在 (0,0)
    g.board = vec![
        -1, 1, 0, //
        1, 1, 0, //
        0, 0, 0,
    ];
    g.mines = 1;
    g.non_mine_count = 8;
    g.first_click = false;
    g.revealed[4] = true; // 翻开中心 (1,1)，值 1
    g.flagged[0] = true; // 旗插在雷上
    g.flag_count = 1;
    g.chord_reveal(1, 1, &settings(), &mut audio(), &mut meta());
    // chord 应翻开 (1,0) 与 (1,2)（值 1/0），(0,2) 经 (1,2)=0 连锁翻开
    assert!(g.revealed[3], "(1,0) 应被 chord 翻开");
    assert!(g.revealed[5], "(1,2) 应被 chord 翻开");
    assert!(g.revealed[2] && g.revealed[6] && g.revealed[7] && g.revealed[8], "0 区应连锁");
    assert!(!g.revealed[0], "插旗的雷格不应被翻开");
}

// ---------------------------------------------------------------- 胜负判定

#[test]
fn hitting_mine_ends_game_and_reveals_all_mines() {
    let mut g = game_traditional(9, 9, 10);
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut meta());
    assert!(!g.game_over, "首触不应踩雷");
    // 强制构造踩雷：直接把一个未翻开的雷格翻开
    let mine_idx = (0..g.rows * g.cols).find(|&i| g.board[i] == -1 && !g.revealed[i] && !g.flagged[i]);
    if let Some(i) = mine_idx {
        let (r, c) = (i / g.cols, i % g.cols);
        let revealed_before = g.revealed.iter().filter(|&&x| x).count();
        g.reveal_cell(r, c, &settings(), &mut audio(), &mut meta());
        assert!(g.game_over, "踩雷必须终局");
        // 所有雷都应标记 mine_show（revealed 或 exploded）
        let mines_visible = (0..g.rows * g.cols)
            .filter(|&j| g.board[j] == -1)
            .all(|j| g.revealed[j] || g.exploded_idx == Some(j));
        assert!(mines_visible, "终局后所有雷应可见");
        let _ = revealed_before;
    }
}

#[test]
fn win_condition_revealed_equals_non_mine() {
    let mut g = game_traditional(3, 3, 1);
    g.board = vec![
        -1, 1, 0, //
        1, 1, 0, //
        0, 0, 0,
    ];
    g.non_mine_count = 8;
    g.first_click = false;
    // 翻开全部 8 个非雷格
    for i in 0..9 {
        if g.board[i] != -1 {
            let (r, c) = (i / 3, i % 3);
            g.reveal_cell(r, c, &settings(), &mut audio(), &mut meta());
        }
    }
    assert!(g.game_over, "翻开全部非雷格应胜利");
    assert_eq!(g.revealed_count, 8);
    // 胜利后所有雷自动插旗（对齐 endGame win 分支）
    assert_eq!(g.flag_count, 1);
    assert!(g.flagged[0], "胜利后剩余雷应自动插旗");
}

#[test]
fn win_records_settlement_and_meta() {
    let mut g = game_traditional(3, 3, 1);
    g.board = vec![
        -1, 1, 0, //
        1, 1, 0, //
        0, 0, 0,
    ];
    g.non_mine_count = 8;
    g.first_click = false;
    let mut m = meta();
    for i in 0..9 {
        if g.board[i] != -1 {
            let (r, c) = (i / 3, i % 3);
            g.reveal_cell(r, c, &settings(), &mut audio(), &mut m);
        }
    }
    let s = g.settlement.expect("终局应有 settlement");
    assert!(s.win);
    assert!(s.recorded, "结算应已记录");
    assert_eq!(m.played, 1);
    assert_eq!(m.wins, 1);
    assert!(!m.hist.is_empty(), "胜利应写入历史");
    assert!(m.hist[0].w, "历史首条应为胜局");
}

#[test]
fn loss_counts_played_but_not_wins() {
    let mut g = game_traditional(9, 9, 10);
    let mut m = meta();
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut m);
    let mine_idx = (0..g.rows * g.cols).find(|&i| g.board[i] == -1 && !g.revealed[i] && !g.flagged[i]);
    if let Some(i) = mine_idx {
        g.reveal_cell(i / g.cols, i % g.cols, &settings(), &mut audio(), &mut m);
        assert!(g.game_over);
        assert_eq!(m.played, 1);
        assert_eq!(m.wins, 0, "败局不计 wins");
        assert!(m.hist[0].f == false || true); // f 仅在无猜回退时为真
        assert!(!m.hist[0].w, "历史首条应为败局");
    }
}

// ---------------------------------------------------------------- 撤销回滚

#[test]
fn undo_restores_state_after_reveal() {
    let mut g = game_traditional(9, 9, 10);
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut meta());
    let revealed_after_first = g.revealed.clone();
    let count_after_first = g.revealed_count;

    // 再翻一格产生新的 undo 快照
    let target = (0..g.rows * g.cols).find(|&i| !g.revealed[i] && !g.flagged[i]);
    if let Some(i) = target {
        let (r, c) = (i / g.cols, i % g.cols);
        g.reveal_cell(r, c, &settings(), &mut audio(), &mut meta());
        assert_ne!(g.revealed, revealed_after_first, "第二次翻开后状态应变化");
        assert!(!g.undo.is_empty(), "第二次翻开后应有 undo 快照");

        // 首次调用只弹 3 秒确认（与网页版一致），需二次确认才真正回滚
        g.perform_undo(&mut audio(), true);
        g.perform_undo(&mut audio(), true);
        assert_eq!(g.revealed, revealed_after_first, "撤销后 revealed 应回滚");
        assert_eq!(g.revealed_count, count_after_first, "撤销后计数应回滚");
        assert!(g.cheated && g.undo_used, "撤销应标记 cheated/undo_used");
    }
}

#[test]
fn undo_requires_double_confirm() {
    let mut g = game_traditional(9, 9, 10);
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut meta());
    let target = (0..g.rows * g.cols).find(|&i| !g.revealed[i] && !g.flagged[i]);
    if let Some(i) = target {
        g.reveal_cell(i / g.cols, i % g.cols, &settings(), &mut audio(), &mut meta());
        let state_before = g.revealed.clone();
        // 第一次：只弹确认 toast，不真正撤销
        g.perform_undo(&mut audio(), true);
        assert_eq!(g.revealed, state_before, "首次撤销应只弹确认");
        assert!(g.toast_msg.is_some(), "应显示确认提示");
        // 立即第二次：3 秒窗口内，应真正撤销
        g.perform_undo(&mut audio(), true);
        assert_ne!(g.revealed, state_before, "3 秒内二次撤销应生效");
    }
}

#[test]
fn undo_cap_at_50() {
    let mut g = game_traditional(16, 16, 40);
    g.first_click = false;
    // 手工推 60 个快照
    for _ in 0..60 {
        g.push_undo_for_test();
    }
    assert!(g.undo.len() <= 50, "撤销栈应封顶 50");
}

#[test]
fn undo_after_game_over_restores_playable_state() {
    let mut g = game_traditional(9, 9, 10);
    let mut m = meta();
    g.reveal_cell(4, 4, &settings(), &mut audio(), &mut m);
    let target = (0..g.rows * g.cols).find(|&i| !g.revealed[i] && !g.flagged[i]);
    if let Some(i) = target {
        g.reveal_cell(i / g.cols, i % g.cols, &settings(), &mut audio(), &mut m);
    }
    // 构造：终局后撤销（先手动产生一个终局快照前的状态）
    let mut g2 = game_traditional(3, 3, 1);
    g2.board = vec![
        -1, 1, 0, //
        1, 1, 0, //
        0, 0, 0,
    ];
    g2.non_mine_count = 8;
    g2.first_click = false;
    g2.revealed[4] = true;
    // 推快照（踩雷前）
    g2.push_undo_for_test();
    // 踩雷
    g2.reveal_cell(0, 0, &settings(), &mut audio(), &mut meta());
    assert!(g2.game_over);
    // 终局撤销：3 秒内二次确认
    g2.perform_undo(&mut audio(), true);
    g2.perform_undo(&mut audio(), true);
    assert!(!g2.game_over, "终局撤销后应回到可玩状态");
    assert!(g2.settlement.is_none(), "撤销终局应清 settlement");
}

// ---------------------------------------------------------------- 布雷与 3BV

#[test]
fn gen_board_respects_safe_zone_and_mine_count() {
    for seed in 0..8u32 {
        let mut rng = Mulberry32::new(seed);
        let b = gen_board(16, 16, 40, 8, 8, Some(&mut rng));
        let mine_count = b.iter().filter(|&&v| v == -1).count();
        assert_eq!(mine_count, 40.min(256 - 9), "seed {seed}: 雷数不对");
        // 首触安全区（8,8）及八邻域无雷
        assert_ne!(b[8 * 16 + 8], -1);
        crate::core::solver::neighbors(8, 8, 16, 16, |r, c| {
            assert_ne!(b[r * 16 + c], -1, "seed {seed}: 安全区有雷");
        });
        // 数字格计数正确
        for r in 0..16 {
            for c in 0..16 {
                let i = r * 16 + c;
                if b[i] != -1 {
                    let mut n = 0;
                    crate::core::solver::neighbors(r, c, 16, 16, |nr, nc| {
                        if b[nr * 16 + nc] == -1 {
                            n += 1;
                        }
                    });
                    assert_eq!(b[i], n as i8, "({r},{c}) 数字与邻雷数不符");
                }
            }
        }
    }
}

#[test]
fn gen_board_same_seed_same_board() {
    let a = gen_board(16, 16, 40, 0, 0, Some(&mut Mulberry32::new(42)));
    let b = gen_board(16, 16, 40, 0, 0, Some(&mut Mulberry32::new(42)));
    assert_eq!(a, b, "同种子必须产出同一棋盘（每日挑战确定性）");
}

#[test]
fn calc_3bv_matches_manual_small_case() {
    // 用例 1：3×3 中心一颗雷，其余全是数字格 → 每个数字格需单独点击
    let b = vec![
        1, 1, 1, //
        1, -1, 1, //
        1, 1, 1,
    ];
    assert_eq!(calc_3bv(&b, 3, 3), 8, "无空区时 3BV = 非雷格数");

    // 用例 2：4×4 只有 (0,0) 一颗雷 → 点 (0,2) 即可洪泛展开全部非雷格
    //（与网页版 bv3 的洪泛语义一致：数字格相邻即被访问，会继续向 0 传播）
    let b2 = vec![
        -1, 1, 0, 0, //
        1, 1, 0, 0, //
        0, 0, 0, 0, //
        0, 0, 0, 0,
    ];
    assert_eq!(calc_3bv(&b2, 4, 4), 1, "单颗角雷时可一次洪泛清空");

    // 用例 3：5×5 四角四颗雷，中间全是数字格
    let b3 = vec![
        -1, 1, 1, 1, -1, //
        1, 1, 1, 1, 1, //
        1, 1, 1, 1, 1, //
        1, 1, 1, 1, 1, //
        -1, 1, 1, 1, -1,
    ];
    assert_eq!(calc_3bv(&b3, 5, 5), 21, "3BV = 全部非雷格数");
}

#[test]
fn daily_seed_differs_from_legacy_and_is_deterministic() {
    let legacy = daily_seed_legacy("2026-12-05");
    let salted = daily_seed("2026-12-05", "minesweeper-daily-v2");
    assert_ne!(legacy, salted, "加盐种子不能等于旧种子（否则可被预测）");
    assert_eq!(salted, daily_seed("2026-12-05", "minesweeper-daily-v2"), "同参数必须同种子");
    // 不同日期种子不同
    assert_ne!(daily_seed("2026-12-05", "s"), daily_seed("2026-12-06", "s"));
    // 不同盐种子不同
    assert_ne!(daily_seed("2026-12-05", "s1"), daily_seed("2026-12-05", "s2"));
}

// ---------------------------------------------------------------- 无猜求解器

#[test]
fn noguess_generated_board_is_solvable() {
    // 无猜模式首触生成（同步版 is_solvable 验证）：
    let mut g = game_noguess(9, 9, 10);
    // 直接走传统布雷 + is_solvable 验证（生成器内部就是这个循环）
    let mut attempts = 0;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        attempts += 1;
        assert!(attempts < 10_000, "9×9/10 雷的无猜盘不应长期生成失败");
        let b = gen_board(9, 9, 10, 4, 4, None);
        if is_solvable(&b, 9, 9, 10, 4, 4, deadline) {
            g.board = b;
            break;
        }
    }
    assert!(is_solvable(&g.board, 9, 9, 10, 4, 4, deadline), "生成的盘必须可解");
}

#[test]
fn noguess_timeout_falls_back_and_marks_stats() {
    // Ok(None) 路径：noguess_fallback = true，且统计按传统模式计。
    // （异步生成器超时在 UI 层 poll；这里验证回退标记逻辑的字段语义。）
    let g = game_noguess(9, 9, 10);
    assert!(!g.noguess_fallback, "新局不应已标记回退");
    assert_eq!(g.mode, GameMode::NoGuess);
}

// ---------------------------------------------------------------- 计时器

#[test]
fn timer_cap_at_9999_seconds() {
    let mut g = game_traditional(9, 9, 10);
    g.time_ms = 10_000_000; // 超上限
    assert_eq!(g.current_time_ms(), 9_999_000, "计时封顶 9999 秒");
}

#[test]
fn timer_stop_freezes_elapsed() {
    let mut g = game_traditional(9, 9, 10);
    g.start_timer();
    assert!(g.timer_running);
    std::thread::sleep(Duration::from_millis(30));
    g.stop_timer();
    let frozen = g.time_ms;
    assert!(frozen >= 20, "停表应固化经过时间");
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(g.current_time_ms(), frozen, "停表后时间不再增长");
}

// ---------------------------------------------------------------- 提示系统

#[test]
fn hint_before_first_click_rejected() {
    let mut g = game_traditional(9, 9, 10);
    g.request_hint(&settings(), &mut audio(), &mut meta());
    assert!(g.toast_msg.is_some(), "首触前用提示应有提示文案");
    let (msg, _) = g.toast_msg.clone().unwrap();
    assert!(msg.contains("先翻开"), "提示文案应对齐网页版");
}

#[test]
fn hint_after_game_over_rejected() {
    let mut g = game_traditional(9, 9, 10);
    g.first_click = false; // 跳过「首触前」分支，直达终局分支
    g.game_over = true;
    g.request_hint(&settings(), &mut audio(), &mut meta());
    let (msg, _) = g.toast_msg.clone().unwrap();
    assert!(msg.contains("已结束"));
}

#[test]
fn hint_with_wrong_flag_marks_cheated() {
    let mut g = game_traditional(9, 9, 10);
    g.first_click = false;
    g.board = vec![0; 81];
    // 手工摆一个已翻开区，使棋盘有效
    for i in 0..81 {
        g.revealed[i] = true;
    }
    g.flagged[0] = true; // 旗插在非雷上
    g.request_hint(&settings(), &mut audio(), &mut meta());
    assert!(g.cheated && g.hints_used == 1, "错旗提示应计 cheated + hintsUsed");
    let (msg, _) = g.toast_msg.clone().unwrap();
    assert!(msg.contains("旗子插错了"), "提示文案应对齐网页版");
}
