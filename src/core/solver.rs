use rand::Rng;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub const SOLVER_MAX_VARS: usize = 22;
pub const SOLVER_MAX_SOLUTIONS: usize = 60_000;

#[inline]
fn should_abort(deadline: Instant, cancel: Option<&AtomicBool>, found: Option<&AtomicBool>) -> bool {
    if let Some(c) = cancel {
        if c.load(Ordering::Relaxed) {
            return true;
        }
    }
    if let Some(f) = found {
        if f.load(Ordering::Relaxed) {
            return true;
        }
    }
    Instant::now() > deadline
}

/// 网页版 `daily()` 的种子算法（FNV-1a 32 位）—— 用于与网页版对齐/校验。
pub fn daily_seed_legacy(date_str: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in date_str.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_add(1831565813);
        let mut t = (self.state ^ (self.state >> 15)).wrapping_mul(1 | self.state);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

#[inline]
pub fn neighbors(r: usize, c: usize, rows: usize, cols: usize, mut f: impl FnMut(usize, usize)) {
    let r0 = r.saturating_sub(1);
    let r1 = (r + 1).min(rows - 1);
    let c0 = c.saturating_sub(1);
    let c1 = (c + 1).min(cols - 1);
    for nr in r0..=r1 {
        for nc in c0..=c1 {
            if nr != r || nc != c {
                f(nr, nc);
            }
        }
    }
}

/// 判断指定首触位置是否能够保证完整的 3×3（边界处 2×3/2×2）安全区。
/// 当 `mines > rows * cols - safe_cells` 时返回 `false`（极端高密度下规则自动降级）。
pub fn has_full_first_click_safe_zone(
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
) -> bool {
    if rows == 0 || cols == 0 || sr >= rows || sc >= cols {
        return false;
    }
    let safe_r = (sr + 1).min(rows - 1) - sr.saturating_sub(1) + 1;
    let safe_c = (sc + 1).min(cols - 1) - sc.saturating_sub(1) + 1;
    mines <= (rows * cols).saturating_sub(safe_r * safe_c)
}

pub fn gen_board(
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    mut seeded: Option<&mut Mulberry32>,
) -> Vec<i8> {
    let total = rows * cols;
    let mut b = vec![0i8; total];
    let is_safe = |k: usize| {
        let r = k / cols;
        let c = k % cols;
        r.abs_diff(sr) <= 1 && c.abs_diff(sc) <= 1
    };
    let safe_r = (sr + 1).min(rows - 1) - sr.saturating_sub(1) + 1;
    let safe_c = (sc + 1).min(cols - 1) - sc.saturating_sub(1) + 1;
    // BUG-6: 极端高密度（mines > total - safe_r * safe_c）时会显式截断至可放雷上限
    let need = mines.min(total.saturating_sub(safe_r * safe_c));

    thread_local! {
        static POOL: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let mut placed = Vec::with_capacity(need);
    POOL.with(|cell| {
        let mut pool = cell.borrow_mut();
        pool.clear();
        if let Some(ref mut rng) = seeded {
            pool.extend(0..total);
            for i in (1..total).rev() {
                let j = (rng.next_f64() * ((i + 1) as f64)).floor() as usize;
                pool.swap(i, j);
            }
            for &k in pool.iter() {
                if !is_safe(k) {
                    placed.push(k);
                    if placed.len() == need {
                        break;
                    }
                }
            }
        } else {
            pool.extend((0..total).filter(|&k| !is_safe(k)));
            let mut rng = rand::thread_rng();
            for i in 0..need {
                let j = i + rng.gen_range(0..(pool.len() - i));
                pool.swap(i, j);
                placed.push(pool[i]);
            }
        }
    });

    for k in placed {
        b[k] = -1;
        let r = k / cols;
        let c = k % cols;
        neighbors(r, c, rows, cols, |nr, nc| {
            let idx = nr * cols + nc;
            if b[idx] != -1 {
                b[idx] += 1;
            }
        });
    }
    b
}

pub fn calc_3bv(board: &[i8], rows: usize, cols: usize) -> usize {
    let total = rows * cols;
    let mut vis = vec![false; total];
    let mut count = 0usize;
    let mut q = VecDeque::new();
    for r in 0..rows {
        for c in 0..cols {
            let idx = r * cols + c;
            if board[idx] != 0 || vis[idx] {
                continue;
            }
            count += 1;
            vis[idx] = true;
            q.clear();
            q.push_back((r, c));
            while let Some((cr, cc)) = q.pop_front() {
                neighbors(cr, cc, rows, cols, |nr, nc| {
                    let ni = nr * cols + nc;
                    if !vis[ni] && board[ni] != -1 {
                        vis[ni] = true;
                        if board[ni] == 0 {
                            q.push_back((nr, nc));
                        }
                    }
                });
            }
        }
    }
    for i in 0..total {
        if !vis[i] && board[i] != -1 {
            count += 1;
        }
    }
    count
}

#[derive(Clone)]
struct Constraint {
    need: i32,
    variables: Vec<u32>, // sorted ascending, unique
}

struct BacktrackResult {
    invalid: bool,
    incomplete: bool,
    solutions: usize,
    mine_counts: Vec<usize>,
    sol_by_k: Vec<usize>,
    mine_by_k: Vec<usize>,
    min_mines: i32,
    max_mines: i32,
}

#[derive(Clone, Copy)]
struct BitEq {
    mask: u64,
    need: i32,
}

/// 在已部分赋值的 u64 位掩码状态上执行单位传播（Unit Propagation）。
/// 支持最多 64 变量连通分量（覆盖提示路径 max_vars = 40）。
#[inline]
fn propagate(
    eqs: &[BitEq],
    v_to_eq: &[Vec<usize>],
    assigned: &mut u64,
    mines: &mut u64,
    q: &mut [u8; 64],
    qlen: &mut usize,
) -> bool {
    let mut head = 0usize;
    while head < *qlen {
        let u = q[head] as usize;
        head += 1;
        for &ei in &v_to_eq[u] {
            let eq = eqs[ei];
            let rem_mask = eq.mask & !*assigned;
            let assigned_mines = (eq.mask & *mines).count_ones() as i32;
            let need_left = eq.need - assigned_mines;
            let rem_cnt = rem_mask.count_ones() as i32;
            if need_left < 0 || need_left > rem_cnt {
                return false;
            }
            if rem_mask != 0 {
                if need_left == 0 {
                    *assigned |= rem_mask;
                    let mut bits = rem_mask;
                    while bits != 0 {
                        let bit = bits.trailing_zeros() as u8;
                        bits &= bits - 1;
                        q[*qlen] = bit;
                        *qlen += 1;
                    }
                } else if need_left == rem_cnt {
                    *assigned |= rem_mask;
                    *mines |= rem_mask;
                    let mut bits = rem_mask;
                    while bits != 0 {
                        let bit = bits.trailing_zeros() as u8;
                        bits &= bits - 1;
                        q[*qlen] = bit;
                        *qlen += 1;
                    }
                }
            }
        }
    }
    true
}

/// 动态 MRV 选点：优先选择残余未赋值变量最少的活跃等式中的最高度变量。
#[inline]
fn pick_branch_var(assigned: u64, eqs: &[BitEq], deg: &[usize], order: &[usize]) -> usize {
    let mut best_rem = u32::MAX;
    let mut best_v = usize::MAX;
    let mut best_deg = 0usize;
    for eq in eqs {
        let rem_mask = eq.mask & !assigned;
        let rem_cnt = rem_mask.count_ones();
        if rem_cnt == 0 {
            continue;
        }
        if rem_cnt < best_rem {
            best_rem = rem_cnt;
            best_v = usize::MAX;
            best_deg = 0;
            let mut bits = rem_mask;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if best_v == usize::MAX || deg[bit] > best_deg {
                    best_v = bit;
                    best_deg = deg[bit];
                }
            }
            if best_rem <= 2 {
                return best_v;
            }
        } else if rem_cnt == best_rem {
            let mut bits = rem_mask;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if deg[bit] > best_deg {
                    best_v = bit;
                    best_deg = deg[bit];
                }
            }
        }
    }
    if best_v != usize::MAX {
        return best_v;
    }
    for &cand in order {
        if (assigned & (1u64 << cand)) == 0 {
            return cand;
        }
    }
    0
}

#[allow(clippy::too_many_arguments)]
fn backtrack(
    n_total_vars: usize,
    vars: &[usize],
    c_ids: &[usize],
    cons: &[Constraint],
    max_sol: usize,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
) -> BacktrackResult {
    let n = vars.len();
    if n == 0 {
        return BacktrackResult {
            invalid: false,
            incomplete: false,
            solutions: 0,
            mine_counts: Vec::new(),
            sol_by_k: Vec::new(),
            mine_by_k: Vec::new(),
            min_mines: 0,
            max_mines: 0,
        };
    }
    // u64 位掩码支持最多 64 变量（完全覆盖 SOLVER_MAX_VARS=22 与提示路径 max_vars=40）
    if n > 64 {
        return BacktrackResult {
            invalid: false,
            incomplete: true,
            solutions: 0,
            mine_counts: vec![0; n],
            sol_by_k: Vec::new(),
            mine_by_k: Vec::new(),
            min_mines: 0,
            max_mines: n as i32,
        };
    }

    let mut idx_map = vec![usize::MAX; n_total_vars];
    for (i, &v) in vars.iter().enumerate() {
        idx_map[v] = i;
    }

    let mut eqs = Vec::with_capacity(c_ids.len());
    for &id in c_ids {
        let mut mask = 0u64;
        for &v in &cons[id].variables {
            let local = idx_map[v as usize];
            if local != usize::MAX {
                mask |= 1u64 << local;
            }
        }
        if mask != 0 {
            eqs.push(BitEq {
                mask,
                need: cons[id].need,
            });
        } else if cons[id].need != 0 {
            return BacktrackResult {
                invalid: true,
                incomplete: false,
                solutions: 0,
                mine_counts: vec![0; n],
                sol_by_k: Vec::new(),
            mine_by_k: Vec::new(),
            min_mines: 0,
                max_mines: 0,
            };
        }
    }

    let mut v_to_eq = vec![Vec::new(); n];
    for (ei, eq) in eqs.iter().enumerate() {
        let mut bits = eq.mask;
        while bits != 0 {
            let bit = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            v_to_eq[bit].push(ei);
        }
    }
    let deg: Vec<usize> = v_to_eq.iter().map(|v| v.len()).collect();

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| deg[b].cmp(&deg[a]));

    // 初始单位传播
    let mut init_assigned = 0u64;
    let mut init_mines = 0u64;
    let mut init_q = [0u8; 64];
    let mut init_qlen = 0usize;
    for eq in &eqs {
        let rem_mask = eq.mask & !init_assigned;
        let assigned_mines = (eq.mask & init_mines).count_ones() as i32;
        let need_left = eq.need - assigned_mines;
        let rem_cnt = rem_mask.count_ones() as i32;
        if need_left < 0 || need_left > rem_cnt {
            return BacktrackResult {
                invalid: true,
                incomplete: false,
                solutions: 0,
                mine_counts: vec![0; n],
                sol_by_k: Vec::new(),
            mine_by_k: Vec::new(),
            min_mines: 0,
                max_mines: 0,
            };
        }
        if rem_mask != 0 {
            if need_left == 0 {
                init_assigned |= rem_mask;
                let mut bits = rem_mask;
                while bits != 0 {
                    let bit = bits.trailing_zeros() as u8;
                    bits &= bits - 1;
                    init_q[init_qlen] = bit;
                    init_qlen += 1;
                }
            } else if need_left == rem_cnt {
                init_assigned |= rem_mask;
                init_mines |= rem_mask;
                let mut bits = rem_mask;
                while bits != 0 {
                    let bit = bits.trailing_zeros() as u8;
                    bits &= bits - 1;
                    init_q[init_qlen] = bit;
                    init_qlen += 1;
                }
            }
        }
    }
    if init_qlen > 0
        && !propagate(
            &eqs,
            &v_to_eq,
            &mut init_assigned,
            &mut init_mines,
            &mut init_q,
            &mut init_qlen,
        )
    {
        return BacktrackResult {
            invalid: true,
            incomplete: false,
            solutions: 0,
            mine_counts: vec![0; n],
            sol_by_k: Vec::new(),
            mine_by_k: Vec::new(),
            min_mines: 0,
            max_mines: 0,
        };
    }

    let full_mask = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
    let mut mine_counts = vec![0usize; n];
    let mut sol_by_k = vec![0usize; n + 1];
    let mut mine_by_k = vec![0usize; (n + 1) * n];
    let mut solutions = 0usize;
    let mut incomplete = false;
    let mut steps = 0usize;
    let mut min_mines = i32::MAX;
    let mut max_mines = i32::MIN;

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        assigned: u64,
        mines: u64,
        full_mask: u64,
        order: &[usize],
        deg: &[usize],
        v_to_eq: &[Vec<usize>],
        eqs: &[BitEq],
        mine_counts: &mut [usize],
        sol_by_k: &mut [usize],
        mine_by_k: &mut [usize],
        n_vars: usize,
        solutions: &mut usize,
        incomplete: &mut bool,
        steps: &mut usize,
        min_mines: &mut i32,
        max_mines: &mut i32,
        max_sol: usize,
        deadline: Instant,
        cancel: Option<&AtomicBool>,
        found: Option<&AtomicBool>,
    ) {
        if *incomplete {
            return;
        }
        *steps += 1;
        if (*steps & 4095) == 0 && should_abort(deadline, cancel, found) {
            *incomplete = true;
            return;
        }
        if assigned == full_mask {
            *solutions += 1;
            let mc = mines.count_ones() as i32;
            let mc_u = mc as usize;
            if mc < *min_mines {
                *min_mines = mc;
            }
            if mc > *max_mines {
                *max_mines = mc;
            }
            sol_by_k[mc_u] += 1;
            let row_off = mc_u * n_vars;
            let mut bits = mines;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                mine_counts[bit] += 1;
                mine_by_k[row_off + bit] += 1;
            }
            if *solutions >= max_sol {
                *incomplete = true;
            }
            return;
        }

        let v = pick_branch_var(assigned, eqs, deg, order);
        let bit_v = 1u64 << v;

        for b in 0..=1u64 {
            let mut a = assigned | bit_v;
            let mut m = if b == 1 { mines | bit_v } else { mines };
            let mut q = [0u8; 64];
            q[0] = v as u8;
            let mut qlen = 1usize;
            if propagate(eqs, v_to_eq, &mut a, &mut m, &mut q, &mut qlen) {
                dfs(
                    a,
                    m,
                    full_mask,
                    order,
                    deg,
                    v_to_eq,
                    eqs,
                    mine_counts,
                    sol_by_k,
                    mine_by_k,
                    n_vars,
                    solutions,
                    incomplete,
                    steps,
                    min_mines,
                    max_mines,
                    max_sol,
                    deadline,
                    cancel,
                    found,
                );
            }
            if *incomplete {
                return;
            }
        }
    }

    dfs(
        init_assigned,
        init_mines,
        full_mask,
        &order,
        &deg,
        &v_to_eq,
        &eqs,
        &mut mine_counts,
        &mut sol_by_k,
        &mut mine_by_k,
        n,
        &mut solutions,
        &mut incomplete,
        &mut steps,
        &mut min_mines,
        &mut max_mines,
        max_sol,
        deadline,
        cancel,
        found,
    );

    if solutions == 0 {
        min_mines = 0;
        max_mines = 0;
    }

    BacktrackResult {
        invalid: solutions == 0 && !incomplete,
        incomplete,
        solutions,
        mine_counts,
        sol_by_k,
        mine_by_k,
        min_mines,
        max_mines,
    }
}

enum BuildConstraintsError {
    Invalid,
    Aborted,
}

#[allow(clippy::too_many_arguments)]
fn build_constraints(
    board: &[i8],
    rev: &[bool],
    flg: &[bool],
    rows: usize,
    cols: usize,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
) -> Result<(Vec<usize>, Vec<Constraint>), BuildConstraintsError> {
    let total = rows * cols;
    let mut k2i = vec![usize::MAX; total];
    let mut keys = Vec::new();
    let mut constraints = Vec::new();

    for r in 0..rows {
        if (r & 7) == 0 && should_abort(deadline, cancel, found) {
            return Err(BuildConstraintsError::Aborted);
        }
        for c in 0..cols {
            let idx = r * cols + c;
            if !rev[idx] || board[idx] <= 0 {
                continue;
            }
            let mut f = 0i32;
            let mut unk = Vec::with_capacity(8);
            neighbors(r, c, rows, cols, |nr, nc| {
                let ni = nr * cols + nc;
                if flg[ni] {
                    f += 1;
                } else if !rev[ni] {
                    unk.push(ni);
                }
            });
            let need = (board[idx] as i32) - f;
            if need < 0 || need > unk.len() as i32 {
                return Err(BuildConstraintsError::Invalid);
            }
            if !unk.is_empty() {
                let mut vars: Vec<u32> = unk
                    .into_iter()
                    .map(|k| {
                        if k2i[k] == usize::MAX {
                            let id = keys.len();
                            keys.push(k);
                            k2i[k] = id;
                        }
                        k2i[k] as u32
                    })
                    .collect();
                vars.sort_unstable();
                constraints.push(Constraint {
                    need,
                    variables: vars,
                });
            }
        }
    }
    Ok((keys, constraints))
}

struct Component {
    variables: Vec<usize>,
    constraint_ids: Vec<usize>,
}

fn components(n_vars: usize, cons: &[Constraint], fixed: &[u8]) -> Vec<Component> {
    let mut v2c = vec![Vec::new(); n_vars];
    for (ci, c) in cons.iter().enumerate() {
        for &v in &c.variables {
            v2c[v as usize].push(ci);
        }
    }
    let mut vis_v = vec![false; n_vars];
    let mut vis_c = vec![false; cons.len()];
    let mut out = Vec::new();
    for i in 0..n_vars {
        if vis_v[i] || fixed[i] != 0 {
            continue;
        }
        let mut vars = Vec::new();
        let mut c_ids = Vec::new();
        let mut qv = vec![i];
        let mut qc = Vec::new();
        vis_v[i] = true;
        while !qv.is_empty() || !qc.is_empty() {
            while let Some(v) = qv.pop() {
                vars.push(v);
                for &ci in &v2c[v] {
                    if !vis_c[ci] {
                        vis_c[ci] = true;
                        qc.push(ci);
                    }
                }
            }
            while let Some(ci) = qc.pop() {
                c_ids.push(ci);
                for &v in &cons[ci].variables {
                    let vu = v as usize;
                    if !vis_v[vu] && fixed[vu] == 0 {
                        vis_v[vu] = true;
                        qv.push(vu);
                    }
                }
            }
        }
        out.push(Component {
            variables: vars,
            constraint_ids: c_ids,
        });
    }
    out
}

#[inline]
fn hash_eq(need: i32, vars: &[u32]) -> u64 {
    let mut h = DefaultHasher::new();
    need.hash(&mut h);
    vars.hash(&mut h);
    h.finish()
}

/// 零重复分配判重表：按 (need, &[u32]) 哈希分桶，命中重复时无需克隆 Vec<u32>。
struct EqSeen {
    buckets: HashMap<u64, Vec<(i32, Vec<u32>)>>,
}

impl EqSeen {
    fn with_capacity(cap: usize) -> Self {
        Self {
            buckets: HashMap::with_capacity(cap),
        }
    }

    /// 如果已存在返回 false（零克隆）；否则克隆存入并返回 true。
    fn insert_slice(&mut self, need: i32, vars: &[u32]) -> bool {
        let h = hash_eq(need, vars);
        let entry = self.buckets.entry(h).or_default();
        if entry.iter().any(|(n, v)| *n == need && v.as_slice() == vars) {
            return false;
        }
        entry.push((need, vars.to_vec()));
        true
    }
}

/// 紧凑有序数组版约束化简：
/// 1) 去除 HashSet<usize> 与 String 签名，EqSeen 按切片判重避免重复克隆；
/// 2) 仅以活跃等式计数 alive_eqs 对比 max_eqs 配额，避免死等式挤占衍生等式上限；
/// 3) 单次双指针同时支持一般交集差值边界推导 (n_A - n_B = |A \ B|) 与严格子集相减 (A ⊂ B)。
#[allow(clippy::too_many_arguments)]
fn reduce_subsets(
    n_vars: usize,
    cons: &[Constraint],
    fixed: &mut [u8],
    safe_set: &mut HashSet<usize>,
    mine_set: &mut HashSet<usize>,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
) -> (Vec<Constraint>, bool) {
    struct Eq {
        need: i32,
        vars: Vec<u32>, // sorted ascending, unique
        alive: bool,
    }

    let mut eqs: Vec<Eq> = Vec::with_capacity(cons.len());
    let mut seen = EqSeen::with_capacity(cons.len() * 2);
    for c in cons {
        let mut vars = c.variables.clone();
        vars.sort_unstable();
        vars.dedup();
        if c.need < 0 || c.need > vars.len() as i32 {
            return (Vec::new(), true);
        }
        if vars.is_empty() {
            continue;
        }
        if seen.insert_slice(c.need, &vars) {
            eqs.push(Eq {
                need: c.need,
                vars,
                alive: true,
            });
        }
    }

    let mut alive_eqs = eqs.len();
    let mut v2e: Vec<Vec<usize>> = vec![Vec::new(); n_vars];
    for (ei, e) in eqs.iter().enumerate() {
        for &v in &e.vars {
            v2e[v as usize].push(ei);
        }
    }

    let mut q = Vec::new();
    let mut invalid = false;

    let mark_s = |v: usize,
                  fixed: &mut [u8],
                  safe_set: &mut HashSet<usize>,
                  q: &mut Vec<usize>,
                  invalid: &mut bool| {
        if fixed[v] == 2 {
            *invalid = true;
            return;
        }
        if fixed[v] == 0 {
            fixed[v] = 1;
            safe_set.insert(v);
            q.push(v);
        }
    };
    let mark_m = |v: usize,
                  fixed: &mut [u8],
                  mine_set: &mut HashSet<usize>,
                  q: &mut Vec<usize>,
                  invalid: &mut bool| {
        if fixed[v] == 1 {
            *invalid = true;
            return;
        }
        if fixed[v] == 0 {
            fixed[v] = 2;
            mine_set.insert(v);
            q.push(v);
        }
    };

    for ei in 0..eqs.len() {
        if eqs[ei].need == 0 {
            let vs = std::mem::take(&mut eqs[ei].vars);
            eqs[ei].alive = false;
            alive_eqs = alive_eqs.saturating_sub(1);
            for v in vs {
                mark_s(v as usize, fixed, safe_set, &mut q, &mut invalid);
            }
        } else if eqs[ei].need == eqs[ei].vars.len() as i32 {
            let vs = std::mem::take(&mut eqs[ei].vars);
            eqs[ei].alive = false;
            alive_eqs = alive_eqs.saturating_sub(1);
            for v in vs {
                mark_m(v as usize, fixed, mine_set, &mut q, &mut invalid);
            }
        }
        if invalid {
            return (Vec::new(), true);
        }
    }

    let drain = |q: &mut Vec<usize>,
                 eqs: &mut [Eq],
                 alive_eqs: &mut usize,
                 v2e: &mut [Vec<usize>],
                 fixed: &mut [u8],
                 safe_set: &mut HashSet<usize>,
                 mine_set: &mut HashSet<usize>,
                 invalid: &mut bool| {
        while let Some(v) = q.pop() {
            if *invalid {
                return;
            }
            let is_m = fixed[v] == 2;
            let vu = v as u32;
            let list = std::mem::take(&mut v2e[v]);
            for ei in list {
                if !eqs[ei].alive {
                    continue;
                }
                if let Ok(pos) = eqs[ei].vars.binary_search(&vu) {
                    eqs[ei].vars.remove(pos);
                    if is_m {
                        eqs[ei].need -= 1;
                    }
                    if eqs[ei].need < 0 || eqs[ei].need > eqs[ei].vars.len() as i32 {
                        *invalid = true;
                        return;
                    }
                    if eqs[ei].vars.is_empty() {
                        eqs[ei].alive = false;
                        *alive_eqs = alive_eqs.saturating_sub(1);
                    } else if eqs[ei].need == 0 {
                        let vs = std::mem::take(&mut eqs[ei].vars);
                        eqs[ei].alive = false;
                        *alive_eqs = alive_eqs.saturating_sub(1);
                        for vv in vs {
                            mark_s(vv as usize, fixed, safe_set, q, invalid);
                        }
                    } else if eqs[ei].need == eqs[ei].vars.len() as i32 {
                        let vs = std::mem::take(&mut eqs[ei].vars);
                        eqs[ei].alive = false;
                        *alive_eqs = alive_eqs.saturating_sub(1);
                        for vv in vs {
                            mark_m(vv as usize, fixed, mine_set, q, invalid);
                        }
                    }
                }
            }
        }
    };

    drain(
        &mut q,
        &mut eqs,
        &mut alive_eqs,
        &mut v2e,
        fixed,
        safe_set,
        mine_set,
        &mut invalid,
    );
    if invalid {
        return (Vec::new(), true);
    }

    let max_eqs = (cons.len() * 4).clamp(512, 4096);
    let mut ops: usize = 0;
    let mut timed_out = false;
    let mut diff_ab: Vec<u32> = Vec::with_capacity(16);
    let mut diff_ba: Vec<u32> = Vec::with_capacity(16);

    for _pass in 0..6 {
        if should_abort(deadline, cancel, found) {
            break;
        }
        let mut changed = false;
        let mut pairs: HashSet<u64> = HashSet::new();
        let mut new_eqs: Vec<(i32, Vec<u32>)> = Vec::new();

        let mut by_var: Vec<Vec<usize>> = vec![Vec::new(); n_vars];
        for (ei, e) in eqs.iter().enumerate() {
            if e.alive && !e.vars.is_empty() {
                for &v in &e.vars {
                    by_var[v as usize].push(ei);
                }
            }
        }

        'outer: for list in &by_var {
            if list.len() < 2 {
                continue;
            }
            for i in 0..list.len() {
                let ea = list[i];
                if !eqs[ea].alive {
                    continue;
                }
                for j in (i + 1)..list.len() {
                    let eb = list[j];
                    ops = ops.wrapping_add(1);
                    if (ops & 511) == 0 && should_abort(deadline, cancel, found) {
                        timed_out = true;
                        break 'outer;
                    }
                    if !eqs[ea].alive {
                        break;
                    }
                    if !eqs[eb].alive {
                        continue;
                    }
                    let (a, b) = if ea < eb { (ea, eb) } else { (eb, ea) };
                    let pair_key = ((a as u64) << 32) | (b as u64);
                    if !pairs.insert(pair_key) {
                        continue;
                    }

                    diff_ab.clear();
                    diff_ba.clear();
                    let va = &eqs[a].vars;
                    let vb = &eqs[b].vars;
                    let mut ia = 0usize;
                    let mut ib = 0usize;
                    while ia < va.len() && ib < vb.len() {
                        match va[ia].cmp(&vb[ib]) {
                            std::cmp::Ordering::Less => {
                                diff_ab.push(va[ia]);
                                ia += 1;
                            }
                            std::cmp::Ordering::Greater => {
                                diff_ba.push(vb[ib]);
                                ib += 1;
                            }
                            std::cmp::Ordering::Equal => {
                                ia += 1;
                                ib += 1;
                            }
                        }
                    }
                    if ia < va.len() {
                        diff_ab.extend_from_slice(&va[ia..]);
                    }
                    if ib < vb.len() {
                        diff_ba.extend_from_slice(&vb[ib..]);
                    }
                    if diff_ab.is_empty() && diff_ba.is_empty() {
                        continue;
                    }

                    let diff_need = eqs[a].need - eqs[b].need;
                    if diff_need > diff_ab.len() as i32 || -diff_need > diff_ba.len() as i32 {
                        return (Vec::new(), true);
                    }

                    // 1) 一般交集差值边界推导：n_A - n_B = |A \ B|
                    if diff_need == diff_ab.len() as i32 {
                        for &v in &diff_ab {
                            mark_m(v as usize, fixed, mine_set, &mut q, &mut invalid);
                        }
                        for &v in &diff_ba {
                            mark_s(v as usize, fixed, safe_set, &mut q, &mut invalid);
                        }
                        changed = true;
                    } else if -diff_need == diff_ba.len() as i32 {
                        for &v in &diff_ba {
                            mark_m(v as usize, fixed, mine_set, &mut q, &mut invalid);
                        }
                        for &v in &diff_ab {
                            mark_s(v as usize, fixed, safe_set, &mut q, &mut invalid);
                        }
                        changed = true;
                    } else if diff_ab.is_empty() {
                        // 2) 严格子集 A ⊂ B => B \ A = n_B - n_A
                        let need = eqs[b].need - eqs[a].need;
                        if need == 0 {
                            for &v in &diff_ba {
                                mark_s(v as usize, fixed, safe_set, &mut q, &mut invalid);
                            }
                            changed = true;
                        } else if need == diff_ba.len() as i32 {
                            for &v in &diff_ba {
                                mark_m(v as usize, fixed, mine_set, &mut q, &mut invalid);
                            }
                            changed = true;
                        } else if alive_eqs + new_eqs.len() < max_eqs
                            && seen.insert_slice(need, &diff_ba)
                        {
                            new_eqs.push((need, diff_ba.clone()));
                            changed = true;
                        }
                    } else if diff_ba.is_empty() {
                        // 2) 严格子集 B ⊂ A => A \ B = n_A - n_B
                        let need = eqs[a].need - eqs[b].need;
                        if need == 0 {
                            for &v in &diff_ab {
                                mark_s(v as usize, fixed, safe_set, &mut q, &mut invalid);
                            }
                            changed = true;
                        } else if need == diff_ab.len() as i32 {
                            for &v in &diff_ab {
                                mark_m(v as usize, fixed, mine_set, &mut q, &mut invalid);
                            }
                            changed = true;
                        } else if alive_eqs + new_eqs.len() < max_eqs
                            && seen.insert_slice(need, &diff_ab)
                        {
                            new_eqs.push((need, diff_ab.clone()));
                            changed = true;
                        }
                    }

                    if !q.is_empty() {
                        drain(
                            &mut q,
                            &mut eqs,
                            &mut alive_eqs,
                            &mut v2e,
                            fixed,
                            safe_set,
                            mine_set,
                            &mut invalid,
                        );
                    }
                    if invalid {
                        return (Vec::new(), true);
                    }
                }
            }
        }

        for (mut need, vars) in new_eqs {
            let mut rem = Vec::with_capacity(vars.len());
            for v in vars {
                match fixed[v as usize] {
                    1 => {}
                    2 => need -= 1,
                    _ => rem.push(v),
                }
            }
            if need < 0 || need > rem.len() as i32 {
                return (Vec::new(), true);
            }
            if rem.is_empty() {
                continue;
            }
            if need == 0 {
                for v in rem {
                    mark_s(v as usize, fixed, safe_set, &mut q, &mut invalid);
                }
            } else if need == rem.len() as i32 {
                for v in rem {
                    mark_m(v as usize, fixed, mine_set, &mut q, &mut invalid);
                }
            } else {
                let ei = eqs.len();
                for &v in &rem {
                    v2e[v as usize].push(ei);
                }
                eqs.push(Eq {
                    need,
                    vars: rem,
                    alive: true,
                });
                alive_eqs += 1;
            }
            if invalid {
                return (Vec::new(), true);
            }
        }

        drain(
            &mut q,
            &mut eqs,
            &mut alive_eqs,
            &mut v2e,
            fixed,
            safe_set,
            mine_set,
            &mut invalid,
        );
        if invalid {
            return (Vec::new(), true);
        }
        if !changed || timed_out {
            break;
        }
    }

    let out = eqs
        .into_iter()
        .filter(|e| e.alive && !e.vars.is_empty())
        .map(|e| Constraint {
            need: e.need,
            variables: e.vars,
        })
        .collect();
    (out, false)
}


#[inline]
fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

/// ALG-B2 / ALG-B3: 精确整数高斯消元（RREF）+ 区间界传播（Bounds Consistency）。
/// 无浮点误差；若系数可能溢出 i64 则安全跳过该行消元，保证 100% 声音性。
fn rref_bounds_reduce(
    n_vars: usize,
    cons: Vec<Constraint>,
    fixed: &mut [u8],
    safe_set: &mut HashSet<usize>,
    mine_set: &mut HashSet<usize>,
) -> (Vec<Constraint>, bool) {
    if cons.len() < 2 || cons.len() > 96 {
        return (cons, false);
    }
    // 仅收集未固定活跃变量
    let mut active_map = vec![usize::MAX; n_vars];
    let mut active_vars: Vec<usize> = Vec::new();
    for c in &cons {
        for &v in &c.variables {
            let vi = v as usize;
            if fixed[vi] == 0 && active_map[vi] == usize::MAX {
                active_map[vi] = active_vars.len();
                active_vars.push(vi);
            }
        }
    }
    let m_cols = active_vars.len();
    if m_cols == 0 || m_cols > 96 {
        return (cons, false);
    }

    // 构造精确整数矩阵（最后一列为右端项 b）
    let mut mat: Vec<Vec<i64>> = Vec::with_capacity(cons.len());
    for c in &cons {
        let mut row = vec![0i64; m_cols + 1];
        let mut rhs = c.need as i64;
        for &v in &c.variables {
            let vi = v as usize;
            match fixed[vi] {
                1 => {}
                2 => rhs -= 1,
                _ => row[active_map[vi]] += 1,
            }
        }
        row[m_cols] = rhs;
        mat.push(row);
    }

    // 精确整数行最简化（遇到可能溢出 i64 的消元步直接跳过该行，绝不丢声音性）
    let n_rows = mat.len();
    let mut pivot_row = 0usize;
    for col in 0..m_cols {
        if pivot_row >= n_rows {
            break;
        }
        let Some(mut found) = (pivot_row..n_rows).find(|&r| mat[r][col] != 0) else {
            continue;
        };
        if found != pivot_row {
            mat.swap(pivot_row, found);
        }
        found = pivot_row;
        let piv = mat[found][col];
        let mut safe_piv = true;
        for r in 0..n_rows {
            if r == found || mat[r][col] == 0 {
                continue;
            }
            let factor = mat[r][col];
            let g = gcd_i64(piv, factor);
            let s_row = piv / g;
            let s_piv = factor / g;
            let mut next_row = vec![0i64; m_cols + 1];
            let mut ok = true;
            for k in 0..=m_cols {
                let a = mat[r][k].checked_mul(s_row);
                let b = mat[found][k].checked_mul(s_piv);
                match (a, b) {
                    (Some(av), Some(bv)) => {
                        if let Some(dv) = av.checked_sub(bv) {
                            next_row[k] = dv;
                        } else {
                            ok = false;
                            break;
                        }
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                safe_piv = false;
                break;
            }
            // GCD 约分保持系数紧凑
            let mut row_g = 0i64;
            for &val in &next_row {
                if val != 0 {
                    row_g = if row_g == 0 { val.abs() } else { gcd_i64(row_g, val) };
                    if row_g == 1 {
                        break;
                    }
                }
            }
            if row_g > 1 {
                for val in &mut next_row {
                    *val /= row_g;
                }
            }
            mat[r] = next_row;
        }
        if safe_piv {
            pivot_row += 1;
        }
    }

    // 区间界传播（Bounds Consistency）：迭代至不动点
    let mut changed = true;
    while changed {
        changed = false;
        for row in &mat {
            let mut rhs = row[m_cols];
            let mut lo = 0i64;
            let mut hi = 0i64;
            let mut nnz = 0usize;
            for (c, &orig_v) in active_vars.iter().enumerate() {
                let a = row[c];
                if a == 0 {
                    continue;
                }
                match fixed[orig_v] {
                    1 => {}
                    2 => rhs -= a,
                    _ => {
                        nnz += 1;
                        if a < 0 {
                            lo += a;
                        } else {
                            hi += a;
                        }
                    }
                }
            }
            if nnz == 0 {
                if rhs != 0 {
                    return (Vec::new(), true);
                }
                continue;
            }
            if rhs < lo || rhs > hi {
                return (Vec::new(), true);
            }
            for (c, &orig_v) in active_vars.iter().enumerate() {
                let a = row[c];
                if a == 0 || fixed[orig_v] != 0 {
                    continue;
                }
                let lo_rest = if a < 0 { lo - a } else { lo };
                let hi_rest = if a > 0 { hi - a } else { hi };
                let can_zero = rhs >= lo_rest && rhs <= hi_rest;
                let can_one = rhs - a >= lo_rest && rhs - a <= hi_rest;
                if !can_zero && !can_one {
                    return (Vec::new(), true);
                } else if !can_zero {
                    fixed[orig_v] = 2;
                    mine_set.insert(orig_v);
                    changed = true;
                } else if !can_one {
                    fixed[orig_v] = 1;
                    safe_set.insert(orig_v);
                    changed = true;
                }
            }
        }
    }

    // 过滤已固定变量并保留原有 0/1 系数方程给回溯
    let mut out = Vec::with_capacity(cons.len());
    for c in cons {
        let mut need = c.need;
        let mut vars = Vec::with_capacity(c.variables.len());
        for v in c.variables {
            match fixed[v as usize] {
                1 => {}
                2 => need -= 1,
                _ => vars.push(v),
            }
        }
        if need < 0 || need > vars.len() as i32 {
            return (Vec::new(), true);
        }
        if !vars.is_empty() {
            out.push(Constraint {
                need,
                variables: vars,
            });
        }
    }
    (out, false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveStatus {
    Solved,
    UnsolvableProven,
    UnknownLimitReached,
    InvalidState,
    Cancelled,
    TimedOut,
}

pub struct AnalyzeResult {
    pub safe: Vec<(usize, usize)>,
    pub mines: Vec<(usize, usize)>,
    pub invalid: bool,
    pub aborted: bool,
    pub probs: HashMap<usize, f64>,
    pub frontier_keys: Vec<usize>,
    pub unsolved: Vec<usize>,
    pub outside_safe: bool,
    pub outside_mines: bool,
    pub exact_probs: bool,
}

#[allow(clippy::too_many_arguments)]
fn analyze_internal(
    board: &[i8],
    rev: &[bool],
    flg: &[bool],
    rows: usize,
    cols: usize,
    max_vars: usize,
    max_sol: usize,
    with_probs: bool,
    reduce: bool,
    rem_mines: Option<usize>,
    unflagged_cnt: usize,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
) -> AnalyzeResult {
    let empty_invalid = || AnalyzeResult {
        safe: Vec::new(),
        mines: Vec::new(),
        invalid: true,
        aborted: false,
        probs: HashMap::new(),
        frontier_keys: Vec::new(),
        unsolved: Vec::new(),
        outside_safe: false,
        outside_mines: false,
        exact_probs: true,
    };
    let empty_aborted = || AnalyzeResult {
        safe: Vec::new(),
        mines: Vec::new(),
        invalid: false,
        aborted: true,
        probs: HashMap::new(),
        frontier_keys: Vec::new(),
        unsolved: Vec::new(),
        outside_safe: false,
        outside_mines: false,
        exact_probs: true,
    };

    let (keys, raw_cons) =
        match build_constraints(board, rev, flg, rows, cols, deadline, cancel, found) {
            Ok(v) => v,
            Err(BuildConstraintsError::Invalid) => return empty_invalid(),
            Err(BuildConstraintsError::Aborted) => return empty_aborted(),
        };
    if keys.is_empty() {
        return AnalyzeResult {
            safe: Vec::new(),
            mines: Vec::new(),
            invalid: false,
            aborted: false,
            probs: HashMap::new(),
            frontier_keys: Vec::new(),
            unsolved: Vec::new(),
            outside_safe: false,
            outside_mines: false,
            exact_probs: true,
        };
    }

    let mut fixed = vec![0u8; keys.len()];
    let mut safe = HashSet::new();
    let mut mines = HashSet::new();
    let mut probs = HashMap::new();
    let cons = if with_probs || reduce {
        let (c, invalid) = reduce_subsets(
            keys.len(),
            &raw_cons,
            &mut fixed,
            &mut safe,
            &mut mines,
            deadline,
            cancel,
            found,
        );
        if invalid {
            return empty_invalid();
        }
        let (c2, rref_inv) = rref_bounds_reduce(keys.len(), c, &mut fixed, &mut safe, &mut mines);
        if rref_inv {
            return empty_invalid();
        }
        c2
    } else {
        raw_cons
    };

    let fixed_mines_cnt = mines.len() as i32;
    let mut skipped = Vec::new();
    let mut solved_comps: Vec<(Vec<usize>, BacktrackResult)> = Vec::new();
    let mut all_complete = true;
    let mut sum_min = 0i32;
    let mut sum_max = 0i32;
    let mut timed_out = false;

    for comp in components(keys.len(), &cons, &fixed) {
        if !timed_out && should_abort(deadline, cancel, found) {
            timed_out = true;
        }
        if timed_out || comp.variables.len() > max_vars {
            all_complete = false;
            // 单步假设试探（Probing）：对超限/未完成分量尝试固定 x=0/1 做单位传播，
            // 若产生矛盾则可 100% 声音地确定必雷/必安全，无需等待全枚举或重型 CDCL。
            if !timed_out {
                // BUG-5: 预建 var_to_cons 邻接表与可复用状态缓冲，消除 try_fix 内反复克隆约束集合
                let p_count = comp.constraint_ids.len();
                let eq_vars: Vec<&[u32]> = comp
                    .constraint_ids
                    .iter()
                    .map(|&cid| cons[cid].variables.as_slice())
                    .collect();
                let mut base_need = Vec::with_capacity(p_count);
                let mut base_rem = Vec::with_capacity(p_count);
                let mut var_to_cons: HashMap<usize, Vec<usize>> = HashMap::new();
                for (ci, &cid) in comp.constraint_ids.iter().enumerate() {
                    base_need.push(cons[cid].need);
                    base_rem.push(cons[cid].variables.len() as i32);
                    for &vv in &cons[cid].variables {
                        var_to_cons.entry(vv as usize).or_default().push(ci);
                    }
                }
                let mut base_applied = vec![false; keys.len()];
                let mut pf = Vec::with_capacity(keys.len());
                let mut applied = Vec::with_capacity(keys.len());
                let mut p_need = Vec::with_capacity(p_count);
                let mut p_rem = Vec::with_capacity(p_count);
                let mut pq = VecDeque::with_capacity(comp.variables.len() + 1);
                for &pv in &comp.variables {
                    if should_abort(deadline, cancel, found) {
                        timed_out = true;
                        break;
                    }
                    if fixed[pv] != 0 {
                        continue;
                    }
                    let mut try_fix = |val: u8| -> bool {
                        pf.clear();
                        pf.extend_from_slice(&fixed);
                        applied.clear();
                        applied.extend_from_slice(&base_applied);
                        p_need.clear();
                        p_need.extend_from_slice(&base_need);
                        p_rem.clear();
                        p_rem.extend_from_slice(&base_rem);
                        pq.clear();
                        pf[pv] = val;
                        pq.push_back(pv);
                        while let Some(u) = pq.pop_front() {
                            if applied[u] {
                                continue;
                            }
                            applied[u] = true;
                            let is_m = pf[u] == 2;
                            if let Some(adj) = var_to_cons.get(&u) {
                                for &ci in adj {
                                    if p_rem[ci] == 0 {
                                        continue;
                                    }
                                    p_rem[ci] -= 1;
                                    if is_m {
                                        p_need[ci] -= 1;
                                    }
                                    let need = p_need[ci];
                                    let rem = p_rem[ci];
                                    if need < 0 || need > rem {
                                        return false;
                                    }
                                    if rem > 0 && (need == 0 || need == rem) {
                                        let target = if need == 0 { 1 } else { 2 };
                                        for &vv in eq_vars[ci] {
                                            let vi = vv as usize;
                                            if applied[vi] {
                                                continue;
                                            }
                                            if pf[vi] == 0 {
                                                pf[vi] = target;
                                                pq.push_back(vi);
                                            } else if pf[vi] != target {
                                                return false;
                                            }
                                        }
                                        p_rem[ci] = 0;
                                    }
                                }
                            }
                        }
                        true
                    };
                    let ok0 = try_fix(1);
                    let ok1 = try_fix(2);
                    if !ok0 && !ok1 {
                        return empty_invalid();
                    } else if !ok0 || !ok1 {
                        let is_mine = !ok0;
                        fixed[pv] = if is_mine { 2 } else { 1 };
                        base_applied[pv] = true;
                        if is_mine {
                            mines.insert(pv);
                        } else {
                            safe.insert(pv);
                        }
                        if let Some(adj) = var_to_cons.get(&pv) {
                            for &ci in adj {
                                if base_rem[ci] == 0 {
                                    continue;
                                }
                                base_rem[ci] -= 1;
                                if is_mine {
                                    base_need[ci] -= 1;
                                }
                                if base_need[ci] < 0 || base_need[ci] > base_rem[ci] {
                                    return empty_invalid();
                                }
                            }
                        }
                    }
                }
            }
            if with_probs {
                skipped.extend(comp.variables.into_iter().filter(|&v| fixed[v] == 0));
            }
            continue;
        }
        let res = backtrack(
            keys.len(),
            &comp.variables,
            &comp.constraint_ids,
            &cons,
            max_sol,
            deadline,
            cancel,
            found,
        );
        if res.invalid {
            return empty_invalid();
        }
        if res.incomplete {
            all_complete = false;
            if with_probs {
                skipped.extend(comp.variables.iter().copied());
            }
        } else {
            sum_min += res.min_mines;
            sum_max += res.max_mines;
            for (i, &vi) in comp.variables.iter().enumerate() {
                if res.mine_counts[i] == 0 {
                    safe.insert(vi);
                } else if res.mine_counts[i] == res.solutions {
                    mines.insert(vi);
                } else if with_probs {
                    probs.insert(keys[vi], res.mine_counts[i] as f64 / res.solutions as f64);
                }
            }
            if rem_mines.is_some() {
                solved_comps.push((comp.variables, res));
            }
        }
    }

    // 全局剩余雷数耦合推理（仅在所有边界分量均完整枚举时启用，保证 100% 声音性）
    let mut outside_safe = false;
    let mut outside_mines = false;
    if let Some(rm) = rem_mines {
        if all_complete {
            let outside = unflagged_cnt.saturating_sub(keys.len()) as i32;
            let rem_eff = rm as i32 - fixed_mines_cnt;
            if sum_min > rem_eff || sum_max + outside < rem_eff {
                return empty_invalid();
            }
            if outside > 0 {
                if sum_min == rem_eff {
                    outside_safe = true;
                } else if sum_max + outside == rem_eff {
                    outside_mines = true;
                }
            }
            // ALG-B5: 跨分量精确 Mine-Count 卷积 DP（u128 检查溢出；溢出时安全退回上下界判定）
            if !solved_comps.is_empty() && rem_eff >= 0 {
                let rem_u = rem_eff as usize;
                let out_u = outside as usize;
                let ncr_len = out_u.min(rem_u) + 1;
                let mut ncr = vec![0u128; ncr_len];
                ncr[0] = 1;
                let mut dp_ok = true;
                let gcd_u128 = |mut a: u128, mut b: u128| -> u128 {
                    while b != 0 {
                        let t = a % b;
                        a = b;
                        b = t;
                    }
                    a
                };
                for r in 1..ncr_len {
                    let mut num = (out_u - r + 1) as u128;
                    let mut den = r as u128;
                    let g1 = gcd_u128(num, den);
                    num /= g1;
                    den /= g1;
                    let prev = ncr[r - 1] / den;
                    let Some(val) = prev.checked_mul(num) else {
                        dp_ok = false;
                        break;
                    };
                    ncr[r] = val;
                }
                if dp_ok {
                    let get_comb = |r: usize| -> u128 { ncr.get(r).copied().unwrap_or(0) };
                    let conv_add = |dp: &[u128], res: &BacktrackResult| -> Option<Vec<u128>> {
                        let mut next = vec![0u128; rem_u + 1];
                        let k_lo = res.min_mines.max(0) as usize;
                        let k_hi = (res.max_mines.max(0) as usize).min(rem_u);
                        for (s, &base) in dp.iter().enumerate() {
                            if base == 0 {
                                continue;
                            }
                            for k in k_lo..=k_hi.min(rem_u - s) {
                                let cnt = res.sol_by_k[k] as u128;
                                if cnt == 0 {
                                    continue;
                                }
                                let term = base.checked_mul(cnt)?;
                                next[s + k] = next[s + k].checked_add(term)?;
                            }
                        }
                        Some(next)
                    };
                    let m = solved_comps.len();
                    let mut pref: Vec<Vec<u128>> = Vec::with_capacity(m + 1);
                    let mut p0 = vec![0u128; rem_u + 1];
                    p0[0] = 1;
                    pref.push(p0);
                    for (_, res) in &solved_comps {
                        if let Some(next) = conv_add(pref.last().unwrap(), res) {
                            pref.push(next);
                        } else {
                            dp_ok = false;
                            break;
                        }
                    }
                    let mut suff: Vec<Vec<u128>> = vec![Vec::new(); m + 1];
                    if dp_ok {
                        let mut s0 = vec![0u128; rem_u + 1];
                        s0[0] = 1;
                        suff[m] = s0;
                        for i in (0..m).rev() {
                            if let Some(next) = conv_add(&suff[i + 1], &solved_comps[i].1) {
                                suff[i] = next;
                            } else {
                                dp_ok = false;
                                break;
                            }
                        }
                    }
                    if dp_ok {
                        let mut total_w: u128 = 0;
                        for (s, &d) in pref[m].iter().enumerate() {
                            if d == 0 {
                                continue;
                            }
                            if let Some(t) = d.checked_mul(get_comb(rem_u - s)).and_then(|x| total_w.checked_add(x)) {
                                total_w = t;
                            } else {
                                dp_ok = false;
                                break;
                            }
                        }
                        if dp_ok {
                            if total_w == 0 {
                                return empty_invalid();
                            }
                            let mut comp_updates: Vec<(usize, Option<f64>, u8)> = Vec::new();
                            let mut upd_ok = true;
                            'comp_loop: for (i, (vars, res)) in solved_comps.iter().enumerate() {
                                let n_v = vars.len();
                                let mut other = vec![0u128; rem_u + 1];
                                for (a, &pa) in pref[i].iter().enumerate() {
                                    if pa == 0 {
                                        continue;
                                    }
                                    for (b, &sb) in suff[i + 1].iter().enumerate().take(rem_u - a + 1) {
                                        if sb == 0 {
                                            continue;
                                        }
                                        if let Some(t) = pa.checked_mul(sb).and_then(|x| other[a + b].checked_add(x)) {
                                            other[a + b] = t;
                                        } else {
                                            upd_ok = false;
                                            break 'comp_loop;
                                        }
                                    }
                                }
                                let k_lo = res.min_mines.max(0) as usize;
                                let k_hi = (res.max_mines.max(0) as usize).min(rem_u);
                                let mut wk = vec![0u128; n_v + 1];
                                for k in k_lo..=k_hi {
                                    if res.sol_by_k[k] == 0 {
                                        continue;
                                    }
                                    let mut w: u128 = 0;
                                    for (s, &os) in other.iter().enumerate().take(rem_u - k + 1) {
                                        if os == 0 {
                                            continue;
                                        }
                                        if let Some(t) = os.checked_mul(get_comb(rem_u - k - s)).and_then(|x| w.checked_add(x)) {
                                            w = t;
                                        } else {
                                            upd_ok = false;
                                            break 'comp_loop;
                                        }
                                    }
                                    wk[k] = w;
                                }
                                for (vi_local, &vi) in vars.iter().enumerate() {
                                    let mut mw: u128 = 0;
                                    for k in k_lo..=k_hi {
                                        let c = res.mine_by_k[k * n_v + vi_local] as u128;
                                        if c == 0 || wk[k] == 0 {
                                            continue;
                                        }
                                        if let Some(t) = c.checked_mul(wk[k]).and_then(|x| mw.checked_add(x)) {
                                            mw = t;
                                        } else {
                                            upd_ok = false;
                                            break 'comp_loop;
                                        }
                                    }
                                    if mw == 0 {
                                        comp_updates.push((vi, None, 1));
                                    } else if mw == total_w {
                                        comp_updates.push((vi, None, 2));
                                    } else if with_probs {
                                        comp_updates.push((vi, Some((mw as f64) / (total_w as f64)), 0));
                                    }
                                }
                            }
                            if upd_ok {
                                for (vi, p_opt, kind) in comp_updates {
                                    match kind {
                                        1 => {
                                            safe.insert(vi);
                                            probs.remove(&keys[vi]);
                                        }
                                        2 => {
                                            mines.insert(vi);
                                            probs.remove(&keys[vi]);
                                        }
                                        _ => {
                                            if let Some(pr) = p_opt {
                                                probs.insert(keys[vi], pr);
                                            }
                                        }
                                    }
                                }
                                if out_u > 0 {
                                    let mut out_w: u128 = 0;
                                    let mut out_ok = true;
                                    for (s, &d) in pref[m].iter().enumerate() {
                                        if d == 0 || rem_u < s + 1 {
                                            continue;
                                        }
                                        let r = rem_u - s - 1;
                                        if r >= out_u {
                                            continue;
                                        }
                                        let c_out = match get_comb(r).checked_mul((out_u - r) as u128) {
                                            Some(v) => v / (out_u as u128),
                                            None => {
                                                out_ok = false;
                                                break;
                                            }
                                        };
                                        if let Some(t) = d.checked_mul(c_out).and_then(|x| out_w.checked_add(x)) {
                                            out_w = t;
                                        } else {
                                            out_ok = false;
                                            break;
                                        }
                                    }
                                    if out_ok {
                                        if out_w == 0 {
                                            outside_safe = true;
                                        } else if out_w == total_w {
                                            outside_mines = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let safe_rc = safe
        .iter()
        .filter(|i| !mines.contains(i))
        .map(|&i| (keys[i] / cols, keys[i] % cols))
        .collect();
    let mines_rc = mines
        .iter()
        .map(|&i| (keys[i] / cols, keys[i] % cols))
        .collect();
    let unsolved = skipped.into_iter().map(|v| keys[v]).collect();

    AnalyzeResult {
        safe: safe_rc,
        mines: mines_rc,
        invalid: false,
        aborted: false,
        probs,
        frontier_keys: keys,
        unsolved,
        outside_safe,
        outside_mines,
        exact_probs: all_complete,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_with_rem(
    board: &[i8],
    rev: &[bool],
    flg: &[bool],
    rows: usize,
    cols: usize,
    max_vars: usize,
    max_sol: usize,
    with_probs: bool,
    reduce: bool,
    rem_mines: Option<usize>,
    unflagged_cnt: usize,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
) -> AnalyzeResult {
    analyze_internal(
        board,
        rev,
        flg,
        rows,
        cols,
        max_vars,
        max_sol,
        with_probs,
        reduce,
        rem_mines,
        unflagged_cnt,
        deadline,
        cancel,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn analyze(
    board: &[i8],
    rev: &[bool],
    flg: &[bool],
    rows: usize,
    cols: usize,
    max_vars: usize,
    max_sol: usize,
    with_probs: bool,
    reduce: bool,
    deadline: Instant,
) -> AnalyzeResult {
    analyze_with_rem(
        board,
        rev,
        flg,
        rows,
        cols,
        max_vars,
        max_sol,
        with_probs,
        reduce,
        None,
        0,
        deadline,
        None,
    )
}

pub fn is_solvable(
    board: &[i8],
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    deadline: Instant,
) -> bool {
    is_solvable_internal(board, rows, cols, mines, sr, sc, deadline, None, None)
}

/// 内部求解状态，同时供局部改雷（构造性修复）读取当前卡住的边界。
struct SolveOutcome {
    solved: bool,
    status: SolveStatus,
    stuck_rev: Vec<bool>,
    stuck_flg: Vec<bool>,
    stuck_frontier: Vec<usize>,
    stuck_rev_cnt: usize,
}

#[allow(clippy::too_many_arguments)]
fn solve_with_state(
    board: &[i8],
    rows: usize,
    cols: usize,
    _mines: usize,
    sr: usize,
    sc: usize,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
    capture_stuck: bool,
) -> SolveOutcome {
    let total = rows * cols;
    let actual_mines = board.iter().filter(|&&v| v == -1).count();
    let mut rev = vec![false; total];
    let mut flg = vec![false; total];
    let mut rev_cnt = 0usize;
    let mut flg_cnt = 0usize;
    let mut in_frontier = vec![false; total];
    let mut frontier_q = Vec::with_capacity(total / 2);

    let fail_with = |status: SolveStatus| SolveOutcome {
        solved: false,
        status,
        stuck_rev: Vec::new(),
        stuck_flg: Vec::new(),
        stuck_frontier: Vec::new(),
        stuck_rev_cnt: 0,
    };
    let fail_empty = || fail_with(SolveStatus::InvalidState);

    let add_front =
        |r: usize, c: usize, rev: &[bool], in_frontier: &mut [bool], frontier_q: &mut Vec<usize>| {
            neighbors(r, c, rows, cols, |nr, nc| {
                let ni = nr * cols + nc;
                if rev[ni] && board[ni] > 0 && !in_frontier[ni] {
                    in_frontier[ni] = true;
                    frontier_q.push(ni);
                }
            });
        };

    let open_flood = |r: usize,
                      c: usize,
                      rev: &mut [bool],
                      flg: &[bool],
                      rev_cnt: &mut usize,
                      in_frontier: &mut [bool],
                      frontier_q: &mut Vec<usize>,
                      q: &mut VecDeque<(usize, usize)>|
     -> bool {
        let idx = r * cols + c;
        if rev[idx] || flg[idx] {
            return true;
        }
        if board[idx] == -1 {
            return false;
        }
        rev[idx] = true;
        *rev_cnt += 1;
        q.clear();
        q.push_back((r, c));
        let mut steps = 0usize;
        while let Some((cr, cc)) = q.pop_front() {
            steps += 1;
            if (steps & 255) == 0 && should_abort(deadline, cancel, found) {
                return false;
            }
            let ci = cr * cols + cc;
            if board[ci] > 0 && !in_frontier[ci] {
                in_frontier[ci] = true;
                frontier_q.push(ci);
            }
            add_front(cr, cc, rev, in_frontier, frontier_q);
            if board[ci] == 0 {
                let mut bad = false;
                neighbors(cr, cc, rows, cols, |nr, nc| {
                    let ni = nr * cols + nc;
                    if !bad && !rev[ni] && !flg[ni] {
                        if board[ni] == -1 {
                            bad = true;
                        } else {
                            rev[ni] = true;
                            *rev_cnt += 1;
                            q.push_back((nr, nc));
                        }
                    }
                });
                if bad {
                    return false;
                }
            }
        }
        true
    };

    let mut bfs_q = VecDeque::with_capacity(64);
    if !open_flood(
        sr,
        sc,
        &mut rev,
        &flg,
        &mut rev_cnt,
        &mut in_frontier,
        &mut frontier_q,
        &mut bfs_q,
    ) {
        return fail_empty();
    }

    let mut snap = Vec::with_capacity(total / 2);
    let mut unk = Vec::with_capacity(8);

    for iter in 0..(4 * total) {
        if (iter & 7) == 0 && should_abort(deadline, cancel, found) {
            let st = if cancel.is_some_and(|c| c.load(Ordering::Relaxed))
                || found.is_some_and(|f| f.load(Ordering::Relaxed))
            {
                SolveStatus::Cancelled
            } else {
                SolveStatus::TimedOut
            };
            return fail_with(st);
        }
        if rev_cnt >= total - actual_mines {
            return SolveOutcome {
                solved: true,
                status: SolveStatus::Solved,
                stuck_rev: Vec::new(),
                stuck_flg: Vec::new(),
                stuck_frontier: Vec::new(),
                stuck_rev_cnt: rev_cnt,
            };
        }
        let mut prog = false;
        let rem_m = actual_mines as isize - flg_cnt as isize;
        let unflagged_cnt = total - rev_cnt - flg_cnt;
        let rem_u = unflagged_cnt as isize;
        if rem_m < 0 || rem_u < rem_m {
            return fail_empty();
        }
        if rem_m == 0 {
            for k in 0..total {
                if !rev[k] && !flg[k] {
                    if !open_flood(
                        k / cols,
                        k % cols,
                        &mut rev,
                        &flg,
                        &mut rev_cnt,
                        &mut in_frontier,
                        &mut frontier_q,
                        &mut bfs_q,
                    ) {
                        return fail_empty();
                    }
                    prog = true;
                }
            }
            if prog {
                continue;
            }
        }
        if rem_u > 0 && rem_m == rem_u {
            for k in 0..total {
                if !rev[k] && !flg[k] {
                    flg[k] = true;
                    flg_cnt += 1;
                    add_front(k / cols, k % cols, &rev, &mut in_frontier, &mut frontier_q);
                    prog = true;
                }
            }
            if prog {
                continue;
            }
        }

        // L2: 增量边界规则
        snap.clear();
        snap.append(&mut frontier_q);
        for &k in &snap {
            in_frontier[k] = false;
        }
        for &k in &snap {
            if !rev[k] || board[k] <= 0 {
                continue;
            }
            let r = k / cols;
            let c = k % cols;
            unk.clear();
            let mut f_cnt = 0i32;
            neighbors(r, c, rows, cols, |nr, nc| {
                let ni = nr * cols + nc;
                if flg[ni] {
                    f_cnt += 1;
                } else if !rev[ni] {
                    unk.push((nr, nc));
                }
            });
            let need = (board[k] as i32) - f_cnt;
            if need < 0 || need > unk.len() as i32 {
                return fail_empty();
            }
            if !unk.is_empty() {
                if need == 0 {
                    for &(nr, nc) in &unk {
                        if !open_flood(
                            nr,
                            nc,
                            &mut rev,
                            &flg,
                            &mut rev_cnt,
                            &mut in_frontier,
                            &mut frontier_q,
                            &mut bfs_q,
                        ) {
                            return fail_empty();
                        }
                        prog = true;
                    }
                } else if need == unk.len() as i32 {
                    for &(nr, nc) in &unk {
                        let ni = nr * cols + nc;
                        if !rev[ni] && !flg[ni] {
                            flg[ni] = true;
                            flg_cnt += 1;
                            add_front(nr, nc, &rev, &mut in_frontier, &mut frontier_q);
                            prog = true;
                        }
                    }
                }
            }
        }
        if prog {
            continue;
        }

        // L3: 紧凑子集 + 交集差值 + u64 位掩码回溯（动态 MRV + 单位传播 + 全局雷数耦合）
        let res = analyze_internal(
            board,
            &rev,
            &flg,
            rows,
            cols,
            SOLVER_MAX_VARS,
            SOLVER_MAX_SOLUTIONS,
            false,
            true,
            Some(rem_m as usize),
            unflagged_cnt,
            deadline,
            cancel,
            found,
        );
        if res.invalid {
            return fail_empty();
        }
        for (r, c) in res.mines {
            let ni = r * cols + c;
            if !rev[ni] && !flg[ni] {
                flg[ni] = true;
                flg_cnt += 1;
                add_front(r, c, &rev, &mut in_frontier, &mut frontier_q);
                prog = true;
            }
        }
        for (r, c) in res.safe {
            if !open_flood(
                r,
                c,
                &mut rev,
                &flg,
                &mut rev_cnt,
                &mut in_frontier,
                &mut frontier_q,
                &mut bfs_q,
            ) {
                return fail_empty();
            }
            prog = true;
        }
        if res.outside_safe || res.outside_mines {
            let mut is_frontier = vec![false; total];
            for &fk in &res.frontier_keys {
                is_frontier[fk] = true;
            }
            if res.outside_safe {
                for k in 0..total {
                    if !rev[k] && !flg[k] && !is_frontier[k] {
                        if !open_flood(
                            k / cols,
                            k % cols,
                            &mut rev,
                            &flg,
                            &mut rev_cnt,
                            &mut in_frontier,
                            &mut frontier_q,
                            &mut bfs_q,
                        ) {
                            return fail_empty();
                        }
                        prog = true;
                    }
                }
            } else {
                for k in 0..total {
                    if !rev[k] && !flg[k] && !is_frontier[k] {
                        flg[k] = true;
                        flg_cnt += 1;
                        add_front(k / cols, k % cols, &rev, &mut in_frontier, &mut frontier_q);
                        prog = true;
                    }
                }
            }
        }
        if !prog {
            let st = if res.exact_probs {
                SolveStatus::UnsolvableProven
            } else {
                SolveStatus::UnknownLimitReached
            };
            if capture_stuck {
                return SolveOutcome {
                    solved: false,
                    status: st,
                    stuck_rev: rev,
                    stuck_flg: flg,
                    stuck_frontier: res.frontier_keys,
                    stuck_rev_cnt: rev_cnt,
                };
            }
            return fail_with(st);
        }
    }
    let solved = rev_cnt >= total - actual_mines;
    SolveOutcome {
        solved,
        status: if solved {
            SolveStatus::Solved
        } else {
            SolveStatus::UnknownLimitReached
        },
        stuck_rev: Vec::new(),
        stuck_flg: Vec::new(),
        stuck_frontier: Vec::new(),
        stuck_rev_cnt: rev_cnt,
    }
}

#[allow(clippy::too_many_arguments)]
fn is_solvable_internal(
    board: &[i8],
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
) -> bool {
    solve_with_state(board, rows, cols, mines, sr, sc, deadline, cancel, found, false).solved
}

/// 局部改雷：交换 (m_idx: 雷) 与 (s_idx: 安全格)，增量更新 3x3 数字。
#[inline]
pub(crate) fn swap_mine(board: &mut [i8], rows: usize, cols: usize, m_idx: usize, s_idx: usize) {
    let mr = m_idx / cols;
    let mc = m_idx % cols;
    let sr = s_idx / cols;
    let sc = s_idx % cols;
    let mut adj_m = 0i8;
    neighbors(mr, mc, rows, cols, |nr, nc| {
        let ni = nr * cols + nc;
        if ni == s_idx {
            adj_m += 1;
        } else if board[ni] == -1 {
            adj_m += 1;
        } else {
            board[ni] -= 1;
        }
    });
    board[m_idx] = 0;
    board[s_idx] = -1;
    neighbors(sr, sc, rows, cols, |nr, nc| {
        let ni = nr * cols + nc;
        if ni != m_idx && board[ni] != -1 {
            board[ni] += 1;
        }
    });
    board[m_idx] = adj_m;
}

/// 高密度盘面构造性修复：当求解卡在未解边界时，尝试把边界上 1 颗雷与合法的非安全区/非边界安全格互换并从头重验。
/// 最终返回的一定是通过完整 is_solvable_internal 校验的 100% 声音无猜盘面。
#[allow(clippy::too_many_arguments)]
fn try_repair_board(
    board: &mut [i8],
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    mut outcome: SolveOutcome,
    deadline: Instant,
    cancel: Option<&AtomicBool>,
    found: Option<&AtomicBool>,
) -> bool {
    let total = rows * cols;
    let mut rng = rand::thread_rng();
    let is_start_safe = |k: usize| {
        let r = k / cols;
        let c = k % cols;
        r.abs_diff(sr) <= 1 && c.abs_diff(sc) <= 1
    };

    for _attempt in 0..4 {
        if should_abort(deadline, cancel, found) || outcome.stuck_frontier.is_empty() {
            return false;
        }
        let mut is_frontier = vec![false; total];
        let mut f_idx_map = vec![usize::MAX; total];
        for (i, &fk) in outcome.stuck_frontier.iter().enumerate() {
            is_frontier[fk] = true;
            f_idx_map[fk] = i;
        }
        // ALG-D2: 通过共享已翻开数字格构建死锁前沿连通分量，优先定位最小冲突核进行定向改雷。
        let n_f = outcome.stuck_frontier.len();
        let mut parent: Vec<usize> = (0..n_f).collect();
        let find = |mut x: usize, parent: &mut [usize]| -> usize {
            while parent[x] != x {
                let gp = parent[parent[x]];
                parent[x] = gp;
                x = parent[x];
            }
            x
        };
        for k in 0..total {
            if !outcome.stuck_rev[k] || board[k] <= 0 {
                continue;
            }
            let mut first = usize::MAX;
            neighbors(k / cols, k % cols, rows, cols, |nr, nc| {
                let ni = nr * cols + nc;
                let fi = f_idx_map[ni];
                if fi != usize::MAX && !outcome.stuck_rev[ni] && !outcome.stuck_flg[ni] {
                    if first == usize::MAX {
                        first = find(fi, &mut parent);
                    } else {
                        let rf = find(fi, &mut parent);
                        if rf != first {
                            parent[rf] = first;
                        }
                    }
                }
            });
        }
        let mut comp_mines: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut comp_sizes: HashMap<usize, usize> = HashMap::new();
        let mut all_frontier_mines = Vec::new();
        for (i, &fk) in outcome.stuck_frontier.iter().enumerate() {
            let root_id = find(i, &mut parent);
            *comp_sizes.entry(root_id).or_insert(0) += 1;
            if board[fk] == -1 && !outcome.stuck_rev[fk] && !outcome.stuck_flg[fk] {
                comp_mines.entry(root_id).or_default().push(fk);
                all_frontier_mines.push(fk);
            }
        }
        let frontier_mines = comp_mines
            .into_iter()
            .filter(|(_, ms)| !ms.is_empty())
            .min_by_key(|(rid, _)| comp_sizes.get(rid).copied().unwrap_or(usize::MAX))
            .map(|(_, ms)| ms)
            .unwrap_or(all_frontier_mines);
        if frontier_mines.is_empty() {
            return false;
        }
        let mut target_safes = Vec::new();
        for k in 0..total {
            if board[k] != -1
                && !outcome.stuck_rev[k]
                && !outcome.stuck_flg[k]
                && !is_frontier[k]
                && !is_start_safe(k)
            {
                target_safes.push(k);
            }
        }
        // 若边界外已没有安全格，允许在边界内找一个非当前已翻开的安全格互换
        if target_safes.is_empty() {
            for &fk in &outcome.stuck_frontier {
                if board[fk] != -1 && !outcome.stuck_rev[fk] && !outcome.stuck_flg[fk] && !is_start_safe(fk) {
                    target_safes.push(fk);
                }
            }
        }
        if target_safes.is_empty() {
            return false;
        }

        let prev_rev_cnt = outcome.stuck_rev_cnt;
        let prev_frontier_len = outcome.stuck_frontier.len();
        let m_idx = frontier_mines[rng.gen_range(0..frontier_mines.len())];
        let s_idx = target_safes[rng.gen_range(0..target_safes.len())];
        swap_mine(board, rows, cols, m_idx, s_idx);
        let next = solve_with_state(board, rows, cols, mines, sr, sc, deadline, cancel, found, true);
        if next.solved {
            return true;
        }
        // D-3: 若交换后进度倒退或卡住前沿变大，立即回滚交换避免随机游走恶化。
        let worse = next.status != SolveStatus::UnsolvableProven
            || next.stuck_rev_cnt < prev_rev_cnt
            || (next.stuck_rev_cnt == prev_rev_cnt && next.stuck_frontier.len() > prev_frontier_len);
        if worse {
            swap_mine(board, rows, cols, s_idx, m_idx);
        } else {
            outcome = next;
        }
    }
    false
}

pub fn pick_lowest_prob(
    res: &AnalyzeResult,
    rev: &[bool],
    flg: &[bool],
    rows: usize,
    cols: usize,
    mines: usize,
    flag_count: usize,
) -> Option<(usize, usize, f64)> {
    let total = rows * cols;
    let unrev = (0..total).filter(|&i| !rev[i] && !flg[i]).count();
    if unrev == 0 {
        return None;
    }
    let rem_m = mines.saturating_sub(flag_count).min(unrev) as f64;
    // ALG-E4: 相同最低雷率（差值 < 1e-9）时，按「相邻未翻开非旗格数 + 边缘/角落倾向」做次级排序，
    // 优先选择信息增量更高、更容易破局的格子（边缘/角落可降低后续猜雷分叉）。
    let guess_score = |r: usize, c: usize| -> i32 {
        let mut unk_n = 0i32;
        let mut rev_n = 0i32;
        neighbors(r, c, rows, cols, |nr, nc| {
            let ni = nr * cols + nc;
            if rev[ni] {
                rev_n += 1;
            } else if !flg[ni] {
                unk_n += 1;
            }
        });
        let is_edge = (r == 0 || r + 1 == rows || c == 0 || c + 1 == cols) as i32;
        rev_n * 4 + unk_n + is_edge * 2
    };
    let mut best: Option<(usize, usize, f64, i32)> = None;
    for (&k, &p) in &res.probs {
        let r = k / cols;
        let c = k % cols;
        let sc = guess_score(r, c);
        if best.is_none_or(|b| p < b.2 - 1e-9 || ((p - b.2).abs() <= 1e-9 && sc > b.3)) {
            best = Some((r, c, p, sc));
        }
    }
    let f_set: HashSet<usize> = res.frontier_keys.iter().copied().collect();
    let outside = unrev.saturating_sub(f_set.len());
    if outside > 0 {
        // BUG-8: 补计未插旗必雷（res.mines）；存在 unsolved 分量时对剩余期望雷数按均值近似（UI 端标注“· 近似”）
        let sum: f64 = res.probs.values().sum::<f64>() + res.mines.len() as f64;
        let denom = (outside + res.unsolved.len()) as f64;
        let op = ((rem_m - sum) / denom).clamp(0.0, 1.0);
        if best.is_none_or(|b| op <= b.2 + 1e-9) {
            let mut out_best: Option<(usize, usize, f64, i32)> = None;
            for r in 0..rows {
                for c in 0..cols {
                    let k = r * cols + c;
                    if !rev[k] && !flg[k] && !f_set.contains(&k) {
                        let sc = guess_score(r, c);
                        if out_best.is_none_or(|b| sc > b.3) {
                            out_best = Some((r, c, op, sc));
                        }
                    }
                }
            }
            if let Some((r, c, p, sc)) = out_best {
                if best.is_none_or(|b| p < b.2 - 1e-9 || ((p - b.2).abs() <= 1e-9 && sc > b.3)) {
                    return Some((r, c, p));
                }
            }
        }
    }
    best.map(|(r, c, p, _)| (r, c, p))
}

pub struct GeneratedBoard {
    pub board: Vec<i8>,
    pub bv3: usize,
}

/// 可选种子版无猜生成器（传入 Some(seed) 时单线程确定性复现每日无猜盘面）。
pub fn spawn_noguess_generator_seeded(
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    timeout_secs: f32,
    cancel: Arc<AtomicBool>,
    seed: Option<u32>,
) -> mpsc::Receiver<Option<GeneratedBoard>> {
    let (tx, rx) = mpsc::channel();
    let deadline = Instant::now() + Duration::from_secs_f32(timeout_secs.clamp(0.1, 30.0));
    let found = Arc::new(AtomicBool::new(false));
    let density = (mines as f64) / ((rows * cols).max(1) as f64);
    let enable_repair = density >= 0.18;

    if let Some(s) = seed {
        std::thread::spawn(move || {
            let mut rng = Mulberry32::new(s);
            while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
                let b = gen_board(rows, cols, mines, sr, sc, Some(&mut rng));
                if is_solvable_internal(
                    &b,
                    rows,
                    cols,
                    mines,
                    sr,
                    sc,
                    deadline,
                    Some(&cancel),
                    Some(&found),
                ) {
                    if !found.swap(true, Ordering::SeqCst)
                        && Instant::now() < deadline
                        && !cancel.load(Ordering::Relaxed)
                    {
                        let bv = calc_3bv(&b, rows, cols);
                        let _ = tx.send(Some(GeneratedBoard { board: b, bv3: bv }));
                    }
                    return;
                }
            }
            let _ = tx.send(None);
        });
        return rx;
    }

    let workers = std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(1).clamp(1, 8))
        .unwrap_or(2);
    let remaining = Arc::new(std::sync::atomic::AtomicUsize::new(workers));

    for _ in 0..workers {
        let tx = tx.clone();
        let cancel = cancel.clone();
        let found = found.clone();
        let remaining = remaining.clone();
        std::thread::spawn(move || {
            while Instant::now() < deadline
                && !cancel.load(Ordering::Relaxed)
                && !found.load(Ordering::Relaxed)
            {
                let mut b = gen_board(rows, cols, mines, sr, sc, None);
                let outcome = solve_with_state(
                    &b,
                    rows,
                    cols,
                    mines,
                    sr,
                    sc,
                    deadline,
                    Some(&cancel),
                    Some(&found),
                    enable_repair,
                );
                let ok = outcome.solved
                    || (enable_repair
                        && outcome.status == SolveStatus::UnsolvableProven
                        && try_repair_board(
                            &mut b,
                            rows,
                            cols,
                            mines,
                            sr,
                            sc,
                            outcome,
                            deadline,
                            Some(&cancel),
                            Some(&found),
                        ));
                if ok {
                    if !found.swap(true, Ordering::SeqCst)
                        && Instant::now() < deadline
                        && !cancel.load(Ordering::Relaxed)
                    {
                        let bv = calc_3bv(&b, rows, cols);
                        let _ = tx.send(Some(GeneratedBoard { board: b, bv3: bv }));
                    }
                    return;
                }
            }
            if remaining.fetch_sub(1, Ordering::SeqCst) == 1 && !found.load(Ordering::SeqCst) {
                let _ = tx.send(None);
            }
        });
    }
    rx
}

pub fn spawn_noguess_generator(
    rows: usize,
    cols: usize,
    mines: usize,
    sr: usize,
    sc: usize,
    timeout_secs: f32,
    cancel: Arc<AtomicBool>,
) -> mpsc::Receiver<Option<GeneratedBoard>> {
    spawn_noguess_generator_seeded(rows, cols, mines, sr, sc, timeout_secs, cancel, None)
}
