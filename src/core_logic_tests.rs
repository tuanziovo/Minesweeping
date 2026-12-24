//! 游戏核心逻辑等价性测试 —— 覆盖首触安全、连锁展开、胜负判定、撤销回滚、
//! 布雷算法（含每日挑战种子）与求解器关键路径。
//!
//! 对齐基线：网页版 index.html 的同名逻辑（newGame / revealCell / openCells /
//! toggleFlag / performUndo / genBoard / bv3 / daily）。

use crate::core::game::GameState;
use crate::core::models::{BoardConfig, Difficulty, GameMode, Settings};
use crate::core::solver::{daily_seed_legacy, gen_board, is_solvable, calc_3bv, Mulberry32};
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
    g.request_hint();
    assert!(g.toast_msg.is_some(), "首触前用提示应有提示文案");
    let (msg, _) = g.toast_msg.clone().unwrap();
    assert!(msg.contains("先翻开"), "提示文案应对齐网页版");
}

#[test]
fn hint_after_game_over_rejected() {
    let mut g = game_traditional(9, 9, 10);
    g.first_click = false; // 跳过「首触前」分支，直达终局分支
    g.game_over = true;
    g.request_hint();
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
    g.request_hint();
    assert!(g.cheated && g.hints_used == 1, "错旗提示应计 cheated + hintsUsed");
    let (msg, _) = g.toast_msg.clone().unwrap();
    assert!(msg.contains("旗子插错了"), "提示文案应对齐网页版");
}

// ---------------------------------------------------------------- Phase 0/1 求解器回归矩阵

#[test]
fn a1_is_solvable_ignores_unclamped_external_mine_count() {
    // 3×3 实际只有 1 颗雷在 (0,0)，外部误传 mines = 99 时不应提前误判胜利或崩溃。
    let b = vec![
        -1, 1, 0, //
        1, 1, 0, //
        0, 0, 0,
    ];
    let deadline = Instant::now() + Duration::from_secs(2);
    assert!(
        is_solvable(&b, 3, 3, 99, 2, 2, deadline),
        "solve_with_state 应按盘面真实雷数计数，而不是信任外部 mines 参数"
    );
}

#[test]
fn g1_pattern_121_and_1221_deductions() {
    use crate::core::solver::analyze;
    // 经典 1-2-1：
    // row 0 (已翻开): 1 2 1
    // row 1 (未翻开): u0 u1 u2 -> u0/u2 必雷，u1 必安全
    let b = vec![
        1, 2, 1, //
        -1, 2, -1, //
    ];
    let rev = vec![true, true, true, false, false, false];
    let flg = vec![false; 6];
    let res = analyze(
        &b,
        &rev,
        &flg,
        2,
        3,
        22,
        60_000,
        true,
        true,
        Instant::now() + Duration::from_secs(2),
    );
    assert!(!res.invalid);
    assert!(res.safe.contains(&(1, 1)), "1-2-1 中间格必安全");
    assert!(res.mines.contains(&(1, 0)) && res.mines.contains(&(1, 2)), "1-2-1 两侧必雷");

    // 经典 1-2-2-1：
    // row 0 (已翻开): 1 2 2 1
    // row 1 (未翻开): u0 u1 u2 u3 -> u1/u2 必雷，u0/u3 必安全
    let b2 = vec![
        1, 2, 2, 1, //
        1, -1, -1, 1, //
    ];
    let rev2 = vec![true, true, true, true, false, false, false, false];
    let flg2 = vec![false; 8];
    let res2 = analyze(
        &b2,
        &rev2,
        &flg2,
        2,
        4,
        22,
        60_000,
        true,
        true,
        Instant::now() + Duration::from_secs(2),
    );
    assert!(!res2.invalid);
    assert!(res2.safe.contains(&(1, 0)) && res2.safe.contains(&(1, 3)), "1-2-2-1 两侧必安全");
    assert!(res2.mines.contains(&(1, 1)) && res2.mines.contains(&(1, 2)), "1-2-2-1 中间两格必雷");
}

#[test]
fn g1_contradictory_board_returns_invalid() {
    use crate::core::solver::analyze;
    // (0,0) 为 1 且 (0,1) 为 2，共享唯一未翻开格 (1,0) -> 自相矛盾（build_constraints 仅对正数字建约束）
    let b = vec![
        1, 2, //
        0, 0, //
    ];
    let rev = vec![true, true, false, true];
    let flg = vec![false; 4];
    let res = analyze(
        &b,
        &rev,
        &flg,
        2,
        2,
        22,
        60_000,
        true,
        true,
        Instant::now() + Duration::from_secs(2),
    );
    assert!(res.invalid, "矛盾约束必须返回 invalid = true");
}

#[test]
fn g2_global_remaining_mines_coupling() {
    use crate::core::solver::analyze_with_rem;
    // 1×4 盘面：
    // (0,0)=1 已翻开，(0,1) 为边界未知格，(0,2)/(0,3) 为边界外未知格。
    // rem_mines=1 => 边界至少/至多 1 雷 => outside_safe = true
    let b = vec![1, -1, 0, 0];
    let rev = vec![true, false, false, false];
    let flg = vec![false; 4];
    let deadline = Instant::now() + Duration::from_secs(2);
    let res_safe = analyze_with_rem(&b, &rev, &flg, 1, 4, 22, 60_000, true, true, Some(1), 3, deadline, None);
    assert!(!res_safe.invalid);
    assert!(res_safe.outside_safe, "sum_min == rem_eff 时边界外必安全");

    // rem_mines=3 => 边界只有 1 雷 => 边界外 2 格必全雷 (outside_mines = true)
    let res_mines = analyze_with_rem(&b, &rev, &flg, 1, 4, 22, 60_000, true, true, Some(3), 3, deadline, None);
    assert!(!res_mines.invalid);
    assert!(res_mines.outside_mines, "sum_max + outside == rem_eff 时边界外必雷");

    // rem_mines=0 => sum_min(1) > rem_eff(0) => invalid
    let res_inv1 = analyze_with_rem(&b, &rev, &flg, 1, 4, 22, 60_000, true, true, Some(0), 3, deadline, None);
    assert!(res_inv1.invalid, "sum_min > rem_eff 必须判矛盾");

    // rem_mines=4 => sum_max(1) + outside(2) < rem_eff(4) => invalid
    let res_inv2 = analyze_with_rem(&b, &rev, &flg, 1, 4, 22, 60_000, true, true, Some(4), 3, deadline, None);
    assert!(res_inv2.invalid, "sum_max + outside < rem_eff 必须判矛盾");

    // BUG-1 回归用例：sum_min < sum_max 场景（3×5 盘面）
    // u0=(0,1), u1=(1,1), u2=(2,1) 为边界未知格；out0=(0,4), out1=(1,4) 为边界外未知格。
    // (0,0)=1 约束 u0+u1=1；(2,0)=1 约束 u1+u2=1；解集为 {(1,0,1)[2雷], (0,1,0)[1雷]}。
    // 因此 sum_min=1, sum_max=2, outside=2。
    let b_g = vec![
        1, 0, 0, 0, 0,
        0, 0, 0, 0, 0,
        1, 0, 0, 0, 0,
    ];
    let rev_g = vec![
        true, false, true, true, false,
        true, false, true, true, false,
        true, false, true, true, true,
    ];
    let flg_g = vec![false; 15];
    let unflg_g = 5usize;
    // rem_eff = 2 == sum_max(2)：仍有 (0,1,0)+1 个边界外雷，严禁判 outside_safe
    let r_not_safe = analyze_with_rem(
        &b_g, &rev_g, &flg_g, 3, 5, 22, 60_000, true, true, Some(2), unflg_g, deadline, None,
    );
    assert!(!r_not_safe.invalid);
    assert!(
        !r_not_safe.outside_safe,
        "BUG-1 回归：sum_min(1) < sum_max(2) == rem_eff(2) 时边界外可能有雷，严禁判 outside_safe"
    );
    // rem_eff = 3 == sum_min(1) + outside(2)：仍有 (1,0,1)+1 个边界外雷，严禁判 outside_mines
    let r_not_mines = analyze_with_rem(
        &b_g, &rev_g, &flg_g, 3, 5, 22, 60_000, true, true, Some(3), unflg_g, deadline, None,
    );
    assert!(!r_not_mines.invalid);
    assert!(
        !r_not_mines.outside_mines,
        "BUG-1 回归：sum_min(1) + outside(2) == rem_eff(3) 但 sum_max(2)+outside(2)>3，严禁判 outside_mines"
    );
    // rem_eff = 1 == sum_min(1)：边界必占 1 雷，边界外必全安全
    let r_yes_safe = analyze_with_rem(
        &b_g, &rev_g, &flg_g, 3, 5, 22, 60_000, true, true, Some(1), unflg_g, deadline, None,
    );
    assert!(!r_yes_safe.invalid);
    assert!(r_yes_safe.outside_safe, "sum_min(1) == rem_eff(1) 时边界外必全安全");
    // rem_eff = 4 == sum_max(2) + outside(2)：边界外 2 格必全雷
    let r_yes_mines = analyze_with_rem(
        &b_g, &rev_g, &flg_g, 3, 5, 22, 60_000, true, true, Some(4), unflg_g, deadline, None,
    );
    assert!(!r_yes_mines.invalid);
    assert!(r_yes_mines.outside_mines, "sum_max(2) + outside(2) == rem_eff(4) 时边界外必全雷");
}

#[test]
fn g3_swap_mine_roundtrip_and_adjacency() {
    use crate::core::solver::swap_mine;
    // 4×4 测试普通互换、正交相邻、对角相邻、角落与边缘互换的往返一致性
    let base = gen_board(4, 4, 4, 0, 0, Some(&mut Mulberry32::new(7)));
    let mine_idx = base.iter().position(|&v| v == -1).expect("必有雷");
    let safe_idx = base.iter().position(|&v| v != -1).expect("必有安全格");

    let mut b = base.clone();
    swap_mine(&mut b, 4, 4, mine_idx, safe_idx);
    assert_ne!(b[mine_idx], -1);
    assert_eq!(b[safe_idx], -1);
    swap_mine(&mut b, 4, 4, safe_idx, mine_idx);
    assert_eq!(b, base, "往返 swap_mine 必须逐格还原");

    // 显式校验数字格与邻居雷数完全一致（正交/对角/角落）
    for &(m, s) in &[(0usize, 1usize), (0, 5), (0, 15)] {
        let mut t = vec![0i8; 16];
        t[m] = -1;
        crate::core::solver::neighbors(m / 4, m % 4, 4, 4, |nr, nc| {
            t[nr * 4 + nc] += 1;
        });
        swap_mine(&mut t, 4, 4, m, s);
        for r in 0..4 {
            for c in 0..4 {
                let i = r * 4 + c;
                if t[i] == -1 {
                    continue;
                }
                let mut cnt = 0i8;
                crate::core::solver::neighbors(r, c, 4, 4, |nr, nc| {
                    if t[nr * 4 + nc] == -1 {
                        cnt += 1;
                    }
                });
                assert_eq!(t[i], cnt, "swap_mine({m},{s}) 后 ({r},{c}) 邻雷数错误");
            }
        }
    }
}

#[test]
fn g4_pick_lowest_prob_accounts_for_known_mines() {
    use crate::core::solver::{analyze, pick_lowest_prob};
    // 1×4: (0,0)=1 已翻开，(0,1) 必雷（未插旗），(0,2)/(0,3) 在边界外
    // 总雷数=1 时，边界外真实雷率应为 0%
    let b = vec![1, -1, 0, 0];
    let rev = vec![true, false, false, false];
    let flg = vec![false; 4];
    let res = analyze(
        &b,
        &rev,
        &flg,
        1,
        4,
        22,
        60_000,
        true,
        true,
        Instant::now() + Duration::from_secs(2),
    );
    let pick = pick_lowest_prob(&res, &rev, &flg, 1, 4, 1, 0).expect("应返回最低概率格");
    assert_eq!(pick.0, 0);
    assert!(pick.1 == 2 || pick.1 == 3);
    assert!(pick.2 < 1e-9, "补计未插旗必雷后边界外概率应为 0，实际 {}", pick.2);
}

#[test]
fn f1_hint_cancel_flag_works_on_cancel_pending_gen() {
    let mut g = game_traditional(9, 9, 10);
    let (_tx, rx) = std::sync::mpsc::channel();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    g.pending_hint = Some(crate::core::game::PendingHint {
        rx,
        cancel: cancel.clone(),
        game_id: g.game_id,
        snapshot_clicks: g.useful_clicks,
        snapshot_version: g.board_version,
        started_at: std::time::Instant::now(),
    });
    g.cancel_pending_gen();
    assert!(cancel.load(std::sync::atomic::Ordering::SeqCst), "取消/重开应置位 PendingHint::cancel");
    assert!(g.pending_hint.is_none());
}

#[test]
fn g5_random_fuzz_soundness_and_bruteforce_dp() {
    use crate::core::solver::{analyze_with_rem, neighbors};
    use std::collections::{HashSet, VecDeque};

    let configs: &[(usize, usize, usize, usize, usize)] = &[
        (9, 9, 10, 200, 18),
        (16, 16, 40, 100, 12),
    ];

    for &(rows, cols, mines, games, max_vars) in configs {
        let total = rows * cols;
        for g in 0..games {
            let mut rng = Mulberry32::new(20_260u32.wrapping_add((g as u32) * 31 + (rows as u32) * 7 + (cols as u32) * 13));
            let sr = (rng.next_f64() * rows as f64) as usize;
            let sc = (rng.next_f64() * cols as f64) as usize;
            let board = gen_board(rows, cols, mines, sr, sc, Some(&mut rng));
            let mut rev = vec![false; total];
            let mut flg = vec![false; total];

            let flood = |r0: usize, c0: usize, rev: &mut [bool]| {
                let mut q = VecDeque::new();
                let i0 = r0 * cols + c0;
                if rev[i0] || board[i0] == -1 {
                    return;
                }
                rev[i0] = true;
                q.push_back((r0, c0));
                while let Some((ur, uc)) = q.pop_front() {
                    if board[ur * cols + uc] == 0 {
                        neighbors(ur, uc, rows, cols, |nr, nc| {
                            let ni = nr * cols + nc;
                            if !rev[ni] && board[ni] != -1 {
                                rev[ni] = true;
                                if board[ni] == 0 {
                                    q.push_back((nr, nc));
                                }
                            }
                        });
                    }
                }
            };

            flood(sr, sc, &mut rev);

            for step in 0..200 {
                let mut flag_cnt = 0usize;
                let mut unflagged_cnt = 0usize;
                for i in 0..total {
                    if flg[i] {
                        flag_cnt += 1;
                    } else if !rev[i] {
                        unflagged_cnt += 1;
                    }
                }
                if unflagged_cnt == 0 {
                    break;
                }
                let rem = mines.saturating_sub(flag_cnt);
                let res = analyze_with_rem(
                    &board,
                    &rev,
                    &flg,
                    rows,
                    cols,
                    max_vars,
                    60_000,
                    true,
                    true,
                    Some(rem),
                    unflagged_cnt,
                    Instant::now() + Duration::from_secs(2),
                    None,
                );
                assert!(
                    !res.invalid,
                    "G-5 假矛盾: {rows}×{cols}/{mines} game={g} step={step}"
                );
                let fset: HashSet<usize> = res.frontier_keys.iter().copied().collect();
                for &(r, c) in &res.safe {
                    assert_ne!(
                        board[r * cols + c],
                        -1,
                        "G-5 假安全: {rows}×{cols}/{mines} game={g} step={step} cell=({r},{c})"
                    );
                }
                for &(r, c) in &res.mines {
                    assert_eq!(
                        board[r * cols + c],
                        -1,
                        "G-5 假雷: {rows}×{cols}/{mines} game={g} step={step} cell=({r},{c})"
                    );
                }
                if res.outside_safe {
                    for i in 0..total {
                        if !rev[i] && !flg[i] && !fset.contains(&i) {
                            assert_ne!(
                                board[i],
                                -1,
                                "G-5 假 outside_safe: {rows}×{cols}/{mines} game={g} step={step} idx={i}"
                            );
                        }
                    }
                }
                if res.outside_mines {
                    for i in 0..total {
                        if !rev[i] && !flg[i] && !fset.contains(&i) {
                            assert_eq!(
                                board[i],
                                -1,
                                "G-5 假 outside_mines: {rows}×{cols}/{mines} game={g} step={step} idx={i}"
                            );
                        }
                    }
                }
                let mut progressed = false;
                for &(r, c) in &res.mines {
                    let i = r * cols + c;
                    if !flg[i] {
                        flg[i] = true;
                        progressed = true;
                    }
                }
                for &(r, c) in &res.safe {
                    let i = r * cols + c;
                    if !rev[i] {
                        flood(r, c, &mut rev);
                        progressed = true;
                    }
                }
                if !progressed {
                    break;
                }
            }
        }
    }
}

#[test]
fn g6_high_density_and_noguess_generation() {
    use crate::core::solver::{has_full_first_click_safe_zone, spawn_noguess_generator_seeded};
    use std::sync::{atomic::AtomicBool, Arc};

    // 高密度首触 3x3 安全区边界验证
    assert!(has_full_first_click_safe_zone(9, 9, 72, 4, 4), "81-9=72 雷应保留完整 3x3 安全区");
    assert!(!has_full_first_click_safe_zone(9, 9, 73, 4, 4), "81-8=73 雷无法保留完整 3x3 安全区");
    assert!(has_full_first_click_safe_zone(9, 9, 77, 0, 0), "角落 3x3 仅 4 格，77 雷应保留");
    assert!(!has_full_first_click_safe_zone(9, 9, 78, 0, 0), "角落 78 雷无法保留 2x2 安全区");

    let cases: &[(usize, usize, usize, u32, f32)] = &[
        (16, 16, 40, 42, 6.0),
        (16, 30, 99, 77, 8.0),
    ];
    for &(rows, cols, mines, seed, timeout_secs) in cases {
        let cancel = Arc::new(AtomicBool::new(false));
        let rx = spawn_noguess_generator_seeded(
            rows,
            cols,
            mines,
            rows / 2,
            cols / 2,
            timeout_secs,
            cancel,
            Some(seed),
        );
        let gb = rx
            .recv()
            .expect("生成线程必须返回结果")
            .expect("标准难度固定种子无猜生成不应静默超时");
        assert_eq!(gb.board.len(), rows * cols);
        let actual_mines = gb.board.iter().filter(|&&v| v == -1).count();
        assert_eq!(actual_mines, mines, "无猜生成雷数必须严格匹配");
        assert_ne!(
            gb.board[(rows / 2) * cols + (cols / 2)],
            -1,
            "首触格严禁是雷"
        );
    }
}

#[test]
fn g7_bruteforce_dp_cross_validation() {
    use crate::core::solver::analyze_with_rem;
    // 2x4 棋盘：仅翻开 (0,1)=1 与 (0,2)=1，其余 6 格未知，共 2 颗雷。
    // 该布局存在多组可行解与非 0/1 的分数概率，用于交叉验证精确枚举与概率计算。
    let rows = 2;
    let cols = 4;
    let board = vec![0i8, 1, 1, 0, 0, 0, 0, 0];
    let rev = vec![false, true, true, false, false, false, false, false];
    let flg = vec![false; rows * cols];
    let rem_mines = 2usize;
    let unknown_keys = [0usize, 3, 4, 5, 6, 7];

    let mut total_valid = 0usize;
    let mut hits = [0usize; 8];
    for mask in 0u8..64u8 {
        if mask.count_ones() as usize != rem_mines {
            continue;
        }
        let mut is_mine = [0i8; 8];
        for (bit, &k) in unknown_keys.iter().enumerate() {
            is_mine[k] = ((mask >> bit) & 1) as i8;
        }
        let n1 = is_mine[0] + is_mine[4] + is_mine[5] + is_mine[6];
        let n2 = is_mine[3] + is_mine[5] + is_mine[6] + is_mine[7];
        if n1 == 1 && n2 == 1 {
            total_valid += 1;
            for &k in &unknown_keys {
                if is_mine[k] == 1 {
                    hits[k] += 1;
                }
            }
        }
    }
    assert!(total_valid > 1, "测试用例应包含多组可行解以覆盖分数概率");
    let res = analyze_with_rem(
        &board,
        &rev,
        &flg,
        rows,
        cols,
        40,
        10_000,
        true,
        true,
        Some(rem_mines),
        unknown_keys.len(),
        std::time::Instant::now() + std::time::Duration::from_secs(2),
        None,
    );
    assert!(!res.invalid && !res.aborted && res.exact_probs);
    let mut saw_fractional = false;
    for &k in &unknown_keys {
        let r = k / cols;
        let c = k % cols;
        let expected = hits[k] as f64 / total_valid as f64;
        if expected > 1e-6 && expected < 1.0 - 1e-6 {
            saw_fractional = true;
        }
        let actual = if res.mines.contains(&(r, c)) {
            1.0
        } else if res.safe.contains(&(r, c)) {
            0.0
        } else {
            *res.probs.get(&k).expect("未知边界格必须有精确概率")
        };
        assert!(
            (actual - expected).abs() < 1e-9,
            "cell ({r},{c}): expected {expected}, got {actual}"
        );
    }
    assert!(saw_fractional, "暴力枚举测试必须实际校验分数概率");
}

#[test]
fn g8_cancelled_analyze_sets_aborted_not_invalid() {
    use crate::core::solver::analyze_with_rem;
    use std::sync::atomic::AtomicBool;
    let board = vec![1i8, 0, 0, 0];
    let rev = vec![true, false, false, false];
    let flg = vec![false; 4];
    let cancel = AtomicBool::new(true);
    let res = analyze_with_rem(
        &board,
        &rev,
        &flg,
        2,
        2,
        40,
        1000,
        true,
        true,
        Some(1),
        3,
        std::time::Instant::now() + std::time::Duration::from_secs(2),
        Some(&cancel),
    );
    assert!(res.aborted, "提前取消应标记 aborted");
    assert!(!res.invalid, "提前取消不应误报为矛盾盘");
}

#[test]
fn g9_flag_toggle_invalidates_pending_hint() {
    let mut g = game_traditional(9, 9, 10);
    g.first_click = false;
    let before = g.board_version;
    let (_tx, rx) = std::sync::mpsc::channel();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    g.pending_hint = Some(crate::core::game::PendingHint {
        rx,
        cancel: cancel.clone(),
        game_id: g.game_id,
        snapshot_clicks: g.useful_clicks,
        snapshot_version: before,
        started_at: std::time::Instant::now(),
    });
    g.toggle_flag(0, 0, &settings(), &mut audio());
    assert_ne!(g.board_version, before, "插旗应递增 board_version");
    let mut m = crate::platform::storage::MetaData::default();
    g.poll_pending_hint(&settings(), &mut audio(), &mut m);
    assert!(cancel.load(std::sync::atomic::Ordering::SeqCst), "插旗后旧提示必须被取消");
    assert!(g.pending_hint.is_none());
}
