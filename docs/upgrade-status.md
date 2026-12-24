# 扫雷无猜算法升级进度（Phase 0 ~ Phase 3）

## 已完成并落地

### Phase 0（CI 与测试安全网）
- `.github/workflows/ci.yml`（**H-1**）：新增 PR/Push 独立 CI（`cargo check`、`cargo clippy --lib --tests --locked -- -D warnings`、`cargo test --release --locked`、Playwright `web_gestures.cjs`）。
- `src/core_logic_tests.rs`（**G-1~G-4 / A-1 / F-1**）：补齐 `1-2-1`、`1-2-2-1`、矛盾盘、全局剩余雷数耦合、`swap_mine` 往返与邻接一致性、`pick_lowest_prob` 未插旗必雷补偿、未钳制 `mines` 参数防护、`PendingHint::cancel` 单元测试。

### Phase 1（声音性、并发兜底与零风险性能）
- **A-1**：`solve_with_state`（Rust）与 `solveWithState`（Web）按盘面真实 `-1` 计数。
- **B-1**：`reduce_subsets`（Rust）与 `reduceSubsets`（Web）标记后即时 `drain()`，并修复二次复查抓出的死 `eqs[ea]` 重检与 `new_eqs` 陈旧变量代换问题。
- **C-3**：Web `backtrack` DFS 改用复用 `Uint32Array(4)` 状态缓冲区与按深度复用的 `Uint8Array(64)` 队列池，消除每分支堆分配。
- **E-1**：Rust 新增 `analyze_with_rem` 并接入 `request_hint`；Web `runHintSolver` 计算并传递 `remMines` / `unflaggedCnt`；双端提示 UI 均接入 `outside_safe` / `outside_mines` 确定性动作。
- **F-1 / F-2**：Rust `PendingHint` 增加 `cancel: Arc<AtomicBool>` 并在取消/重开/过期时置位；`poll_pending_gen` 增加 `timeout_secs + 0.5` UI 硬超时回退。

### Phase 2（核心求解能力与修复回滚）
- **A-2**：Rust 新增 `SolveStatus { Solved, UnsolvableProven, UnknownLimitReached, InvalidState, Cancelled, TimedOut }`；Web 端区分 `"unsolvable"` 与 `"limit"`。
- **B-2 / B-3 实用化替代**：在 Rust 超限分量上新增单步假设试探（Assumption Probing：分别固定 `x=0/1` 做单位传播），零假阳性消除部分高耦合死锁，避免过早引入重型 CDCL。
- **D-1 / D-3**：仅在 `UnsolvableProven` / `"unsolvable"` 时触发局部修复；交换后若进度倒退或卡住前沿变大立即反向 `swap_mine` 回滚。
- **E-2**：`AnalyzeResult` 新增 `exact_probs`（Web 为 `exactProbs`），超限降级时在提示文案中显式标注 `· 近似`。

- **ALG-B5（已双端落地）**：跨分量精确 Mine-Count 卷积 DP（Rust `u128` 检查溢出安全回退；Web `BigInt` 零溢出零误差），同时算出精确联合后验雷率、联合必安全/必雷与 `outside_safe`/`outside_mines`。

- **ALG-D2（已双端落地）**：`try_repair_board` / `tryRepair` 通过共享已翻开数字格计算 `stuck_frontier` 连通分量，优先定位最小死锁分量（冲突核）进行定向改雷。

- **ALG-E4（已双端落地）**：`pick_lowest_prob` / `pickLowestProb` 在相同最低雷率（差值 `<= 1e-9`）时按信息增量与边缘倾向（`rev_n * 4 + unk_n + is_edge * 2`）做次级排序，优先挑更容易破局的格子。

## 待在含 Rust 工具链环境推进（Phase 3）
- **C-1 拆分 `crates/minesweeper-solver`**：需在本地/CI 有 `cargo` 时执行并同步更新 `Cargo.lock`（避免离线改写 `Cargo.toml` 导致 `--locked` CI 失败）。
- **C-2 Web 接入 WASM 单源 / F-3 常驻 Worker 池**：当前保留 `web/index.html` 单文件零构建直开特性；如确认放弃 `file://` 直开，再引入 `wasm-bindgen` 构建链路。
- **C-5 Criterion 基准与 G-5 `proptest`**：建议在拆分纯求解器 crate 后随 `Cargo.lock` 一并引入。
