# 无猜求解器升级进度

按 Phase 0 ~ Phase 3 记录目前做到哪一步。已经落地的写清楚改了什么，没做的说明卡在哪。

## 已完成

### Phase 0：先补安全网
- `.github/workflows/ci.yml`：PR 和推 `main` 时跑 `cargo check`、`cargo clippy --lib --tests --locked`、`cargo test --release --locked`，另外跑网页求解器和手势测试。
- `src/core_logic_tests.rs`：补了 `1-2-1`、`1-2-2-1`、矛盾盘、全局剩余雷数耦合、`swap_mine` 往返与邻接一致性、`pick_lowest_prob` 未插旗必雷补偿、未钳制 `mines` 参数防护、`PendingHint::cancel` 单元测试。

### Phase 1：声音性、并发兜底、低风险性能
- **A-1**：`solve_with_state`（Rust）和 `solveWithState`（Web）按盘面真实 `-1` 计数。
- **B-1**：`reduce_subsets`（Rust）和 `reduceSubsets`（Web）标记后立刻 `drain()`，顺手修掉二次复查里的死 `eqs[ea]` 重检和陈旧变量代换。
- **C-3**：Web `backtrack` DFS 改用复用的 `Uint32Array(4)` 状态缓冲和按深度复用的 `Uint8Array(64)` 队列池，减少每分支堆分配。
- **E-1**：Rust 新增 `analyze_with_rem` 并接到 `request_hint`；Web `runHintSolver` 计算并传 `remMines` / `unflaggedCnt`；双端提示都接了 `outside_safe` / `outside_mines` 的确定性动作。
- **F-1 / F-2**：Rust `PendingHint` 增加 `cancel: Arc<AtomicBool>`，取消、重开、过期时置位；`poll_pending_gen` 增加 `timeout_secs + 0.5` 的 UI 硬超时回退。

### Phase 2：核心求解能力和修复回滚
- **A-2**：Rust 新增 `SolveStatus { Solved, UnsolvableProven, UnknownLimitReached, InvalidState, Cancelled, TimedOut }`；Web 区分 `"unsolvable"` 和 `"limit"`。
- **B-2 / B-3**：Rust 超限分量上做单步假设试探（分别固定 `x=0/1` 做单位传播），用零假阳性的方式解开一部分高耦合死锁，先不上重型 CDCL。
- **D-1 / D-3**：只在 `UnsolvableProven` / `"unsolvable"` 时做局部修复；交换后如果进度倒退或前沿变大，马上 `swap_mine` 回滚。
- **E-2**：`AnalyzeResult` 加 `exact_probs`（Web 是 `exactProbs`），超限降级时提示文案标「· 近似」。
- **ALG-B5**：跨分量精确 Mine-Count 卷积 DP（Rust 用 `u128` 检查溢出安全回退；Web 用 `BigInt` 零溢出），同时算出精确联合后验雷率、联合必安全/必雷和 `outside_safe` / `outside_mines`。
- **ALG-D2**：`try_repair_board` / `tryRepair` 通过共享已翻开数字格算 `stuck_frontier` 连通分量，优先挑最小死锁分量（冲突核）定向改雷。
- **ALG-E4**：`pick_lowest_prob` / `pickLowestProb` 在最低雷率相同（差值 `<= 1e-9`）时按信息增量和边缘倾向（`rev_n * 4 + unk_n + is_edge * 2`）做次级排序，优先挑容易破局的格子。

## 还没做的（Phase 3）

- **C-1 拆分 `crates/minesweeper-solver`**：需要一并更新 `Cargo.lock`，否则 `--locked` 的 CI 会挂；等本地有 cargo 再做。
- **C-2 Web 接 WASM 单源 / F-3 常驻 Worker 池**：现在 `web/index.html` 是单文件零构建直开，如果以后不要求 `file://` 直接打开，再引入 `wasm-bindgen` 构建链。
- **C-5 Criterion 基准和 G-5 `proptest`**：建议跟 C-1 一起做，避免反复改 `Cargo.toml`。
