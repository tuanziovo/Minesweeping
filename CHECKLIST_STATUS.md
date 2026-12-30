# 修复清单与当前状态

这份表记录修复清单里每一项修到哪了、怎么验的。编号沿用原清单 `Minesweeper Full Bug And Maintenance Checklist.md`（该文件不在仓库里），方便对照当时的讨论。

## 一、核心问题和测试

| 编号 | 状态 | 改了哪里 / 怎么验证 |
|---|---|---|
| BUG-1（P0） | 已修，实测通过 | `src/core/solver.rs`、`web/index.html`：`sum_min` / `sum_max` 写反。修之前 500 盘出现 92 次 `falseOutsideSafe`；修之后 1,700 盘 / 11,934 步 0 错误，400 态暴力枚举 DP 交叉验证 0 偏差。 |
| BUG-2 | 已修，实测通过 | `web/index.html`：`BigInt` 概率缩放提到 `1e12`，最大概率误差 `9.756e-13`。 |
| BUG-3 | 已修 | `src/core/solver.rs`、`web/index.html`：Probing 删空方程前检查 `need != 0`，矛盾直接返回 `invalid`。 |
| BUG-4 | 已修 | `src/core/solver.rs`：累乘前用 `gcd_u128` 约分 `(out_u - r + 1)` 和 `r`，推迟 `ncr` 溢出。 |
| BUG-5 | 已修，实测通过 | `src/core/solver.rs`、`web/index.html`：预建 `var_to_cons` / `varToCons`，复用状态缓冲，`try_fix` / `tryFix` 不再克隆约束。 |
| BUG-6 | 已修 | `src/core/solver.rs`、`web/index.html`：新增 `has_full_first_click_safe_zone` / `hasFullFirstClickSafeZone`，显式处理高密度首触安全区降级。 |
| BUG-7 | 已启用 | `spawn_noguess_generator_seeded` 由 `TEST-3`（`g6_high_density_and_noguess_generation`）覆盖。 |
| BUG-8 | 已说明 | `src/core/solver.rs`：注明 `unsolved` 分量下是均值近似，和界面上的「· 近似」一致。 |
| UI-BUG-1 | 已修 | `src/ui/ui_pages.rs`：横排切换阈值 `card_w < 190.0` 改为 `< 145.0`，普通手机宽度也能横排。 |
| UI-BUG-2 | 已核对 | `src/ui/ui_pages.rs:1017-1035` 和 `web/index.html:158` 都做了通栏补齐，之前截图是旧版本。 |
| UI-BUG-3 | 已修 | `src/ui/ui_settings.rs`：遮罩最大 alpha 提到 `185`，`×` 关闭按钮补了默认圆形底色（0.05）及悬停/按压态（0.12 / 0.16）。 |
| UI-BUG-4 | 已修 | `src/ui/ui.rs`：对局顶栏左侧（非极窄屏）加了一键返首页 `icons::HOME`，点击自动暂停计时。 |
| UI-TABNUM | 已修 | `web/index.html`：`.stat-value` 本来就有 `tabular-nums`，补上 `.quick-stat-value` 和 `.modal-stat-value`。 |
| UI-A11Y-2 | 已核对 | `src/ui/md3.rs:1128` 已有 `pub fn reduce_motion(ctx: &egui::Context) -> bool`。 |
| TEST-1 | 已加 Rust 测试 | `src/core_logic_tests.rs`：`g2_global_remaining_mines_coupling` 增加 `sum_min=1 < sum_max=2, outside=2` 四象限用例。 |
| TEST-2 | 已加 Rust 测试 | `src/core_logic_tests.rs`：新增 `g5_random_fuzz_soundness_and_bruteforce_dp`。 |
| TEST-3 | 已加 Rust 测试 | `src/core_logic_tests.rs`：新增 `g6_high_density_and_noguess_generation`。 |
| TEST-4 | 已接入 CI | 新增零 Playwright 依赖的 `tests/web_solver_smoke.cjs`，接进 `.github/workflows/ci.yml` 的 `web-ci`。 |
| TEST-6 | 已接入 CI | `cargo clippy --lib --tests --locked` 和 `cargo test --release --locked` 在 `ci.yml` 里跑，之前离线环境没有 cargo。 |

## 二、暂未动的部分

1. **Playwright 手势测试**：`tests/web_gestures.cjs` 在 `web-ci` 里跑，本机装了 Playwright 也能跑；浏览器本身不会打包进项目。
2. **UI-BUG-5（多字重字体打包）**：需要引入授权合规的 `.ttf` / `.woff2` 字体文件，暂时没加。
3. **中长期重构**（`ALG-B4/B6/D4/D5/E3/C1/C2/C5/F3`、`UI-A11Y-1`、`UI-TOKENS`、`UI-SPLIT`、`UI-REPAINT`、`UI-GEN-UX`）：这些是独立的架构调整，等 CI 稳定后分 PR 做，避免一次改太多引入编译问题。具体拆分思路见 [docs/upgrade-status.md](docs/upgrade-status.md)。
