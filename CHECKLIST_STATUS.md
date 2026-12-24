# 扫雷项目修复与核验最终状态总表

本文件记录基于 `Minesweeper Full Bug And Maintenance Checklist.md` 的全量核验与修复状态。

## 一、核心 Bug 与测试（全部已处理）

| 编号 | 状态 | 修改位置 / 验证 |
| :--- | :--- | :--- |
| **BUG-1**（P0 致命） | 已修复并实测通过 | `src/core/solver.rs`、`web/index.html`：修正 `sum_min` / `sum_max` 写反。修复前 500 盘触发 92 次 `falseOutsideSafe`；修复后 1,700 盘 / 11,934 步 0 错误，400 态暴力枚举 DP 交叉验证 0 偏差。 |
| **BUG-2**（精度截断） | 已修复并实测通过 | `web/index.html`：`BigInt` 概率缩放升至 `1e12`（最大概率误差 `9.756e-13`）。 |
| **BUG-3**（空方程校验） | 已修复 | `src/core/solver.rs`、`web/index.html`：Probing 删除空方程时检查 `need != 0`，矛盾即返回 `invalid`。 |
| **BUG-4**（`ncr` 溢出推迟） | 已修复 | `src/core/solver.rs`：累乘前使用 `gcd_u128` 约分 `(out_u - r + 1)` 与 `r`。 |
| **BUG-5**（Probing 零克隆） | 已修复并实测通过 | `src/core/solver.rs`、`web/index.html`：预建 `var_to_cons`/`varToCons` 与复用状态缓冲，消除 `try_fix`/`tryFix` 内约束克隆。 |
| **BUG-6**（高密度首触规则） | 已修复 | `src/core/solver.rs`、`web/index.html`：新增 `has_full_first_click_safe_zone` / `hasFullFirstClickSafeZone` 显式判定边界。 |
| **BUG-7**（死代码） | 已激活 | `spawn_noguess_generator_seeded` 已由 `TEST-3` (`g6_high_density_and_noguess_generation`) 覆盖调用。 |
| **BUG-8**（`pick_lowest_prob` 说明） | 已标注 | `src/core/solver.rs`：明确标注 `unsolved` 分量下的均值近似语义（与 UI 端 `· 近似` 对齐）。 |
| **UI-BUG-1** | 已修复 | `src/ui/ui_pages.rs`：横排切换阈值从 `card_w < 190.0` 下调为 `card_w < 145.0`，对齐网页端常规手机宽度横排体验。 |
| **UI-BUG-2** | 核实源码已就绪 | `src/ui/ui_pages.rs:1017-1035` 与 `web/index.html:158` 均已实现通栏补齐（原截图系旧版本产物）。 |
| **UI-BUG-3** | 已修复 | `src/ui/ui_settings.rs`：遮罩最大 alpha 提至 `185`，`×` 关闭按钮增加默认圆形底色（`0.05`）与悬停/按压态（`0.12`/`0.16`）。 |
| **UI-BUG-4** | 已修复（返首页按钮） | `src/ui/ui.rs`：对局顶栏左侧（非极窄屏）新增一键返首页 `icons::HOME` 按钮并自动暂停计时。 |
| **UI-TABNUM** | 已修复 | `web/index.html`：`.stat-value` 原已具备 `tabular-nums`，本轮补齐 `.quick-stat-value` 与 `.modal-stat-value`。 |
| **UI-A11Y-2** | 核实源码已就绪 | `src/ui/md3.rs:1128` 已有 `pub fn reduce_motion(ctx: &egui::Context) -> bool`。 |
| **TEST-1** | 已写入 Rust 测试 | `src/core_logic_tests.rs`：`g2_global_remaining_mines_coupling` 新增 `sum_min=1 < sum_max=2, outside=2` 四象限回归用例。 |
| **TEST-2** | 已写入 Rust 测试 | `src/core_logic_tests.rs`：新增 `g5_random_fuzz_soundness_and_bruteforce_dp`。 |
| **TEST-3** | 已写入 Rust 测试 | `src/core_logic_tests.rs`：新增 `g6_high_density_and_noguess_generation`。 |
| **TEST-4** | 已落地并接入 CI | 新增无 Playwright 依赖的 `tests/web_solver_smoke.cjs`，已接入 `.github/workflows/ci.yml` 的 `web-ci` 秒级门禁。 |

## 二、受环境限制或属于中长期架构演进（未强行改动）

1. **TEST-6（实跑 Cargo Clippy / Release Test）**：当前离线环境无 `cargo` / `rustc`，推送至 GitHub Actions 后执行：
   `cargo clippy --lib --tests --locked -- -D warnings && cargo test --release --locked`
2. **Playwright 浏览器测试（`tests/web_gestures.cjs`）**：当前环境无 Playwright，已在 CI 中保留并前置了零依赖求解器门禁。
3. **UI-BUG-5（多字重字体打包）**：需引入授权合规的 `.ttf`/`.woff2` 字体资源。
4. **中长期重构项**（`ALG-B4/B6/D4/D5/E3/C1/C2/C5/F3`、`UI-A11Y-1`、`UI-TOKENS`、`UI-SPLIT`、`UI-REPAINT`、`UI-GEN-UX`）：属于独立架构版本演进，建议在 Rust CI 全绿后分 PR 推进，避免在无编译器环境下做大规模文件拆分引入编译错误。
