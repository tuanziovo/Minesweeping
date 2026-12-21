use rand::Rng;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub const SOLVER_MAX_VARS: usize = 22;
pub const SOLVER_MAX_SOLUTIONS: usize = 60_000;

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
    variables: Vec<usize>,
}

struct BacktrackResult {
    invalid: bool,
    incomplete: bool,
    solutions: usize,
    mine_counts: Vec<usize>,
}

fn backtrack(
    vars: &[usize],
    c_ids: &[usize],
    cons: &[Constraint],
    max_sol: usize,
    deadline: Instant,
) -> BacktrackResult {
    let n = vars.len();
    let mut idx_map = HashMap::with_capacity(n);
    for (i, &v) in vars.iter().enumerate() {
        idx_map.insert(v, i);
    }
    struct Eq {
        need: i32,
        vars: Vec<usize>,
    }
    let eqs: Vec<Eq> = c_ids
        .iter()
        .map(|&id| Eq {
            need: cons[id].need,
            vars: cons[id]
                .variables
                .iter()
                .filter_map(|v| idx_map.get(v).copied())
                .collect(),
        })
        .collect();
    let mut v_to_eq = vec![Vec::new(); n];
    for (ei, eq) in eqs.iter().enumerate() {
        for &v in &eq.vars {
            v_to_eq[v].push(ei);
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| v_to_eq[b].len().cmp(&v_to_eq[a].len()));

    let mut val = vec![0i32; n];
    let mut sum = vec![0i32; eqs.len()];
    let mut rem: Vec<i32> = eqs.iter().map(|e| e.vars.len() as i32).collect();
    let mut mine_counts = vec![0usize; n];
    let mut solutions = 0usize;
    let mut incomplete = false;
    let mut steps = 0usize;

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        depth: usize,
        order: &[usize],
        v_to_eq: &[Vec<usize>],
        eqs: &[Eq],
        val: &mut [i32],
        sum: &mut [i32],
        rem: &mut [i32],
        mine_counts: &mut [usize],
        solutions: &mut usize,
        incomplete: &mut bool,
        steps: &mut usize,
        max_sol: usize,
        deadline: Instant,
    ) {
        if *incomplete {
            return;
        }
        *steps += 1;
        if (*steps & 4095) == 0 && Instant::now() > deadline {
            *incomplete = true;
            return;
        }
        if depth == order.len() {
            *solutions += 1;
            for i in 0..val.len() {
                mine_counts[i] += val[i] as usize;
            }
            if *solutions >= max_sol {
                *incomplete = true;
            }
            return;
        }
        let v = order[depth];
        for b in 0..=1 {
            val[v] = b;
            let mut ok = true;
            for &ei in &v_to_eq[v] {
                rem[ei] -= 1;
                sum[ei] += b;
                if sum[ei] > eqs[ei].need || sum[ei] + rem[ei] < eqs[ei].need {
                    ok = false;
                }
            }
            if ok {
                dfs(
                    depth + 1,
                    order,
                    v_to_eq,
                    eqs,
                    val,
                    sum,
                    rem,
                    mine_counts,
                    solutions,
                    incomplete,
                    steps,
                    max_sol,
                    deadline,
                );
            }
            for &ei in &v_to_eq[v] {
                rem[ei] += 1;
                sum[ei] -= b;
            }
            if *incomplete {
                return;
            }
        }
    }

    dfs(
        0,
        &order,
        &v_to_eq,
        &eqs,
        &mut val,
        &mut sum,
        &mut rem,
        &mut mine_counts,
        &mut solutions,
        &mut incomplete,
        &mut steps,
        max_sol,
        deadline,
    );

    BacktrackResult {
        invalid: solutions == 0 && !incomplete,
        incomplete,
        solutions,
        mine_counts,
    }
}

fn build_constraints(
    board: &[i8],
    rev: &[bool],
    flg: &[bool],
    rows: usize,
    cols: usize,
    deadline: Instant,
) -> Option<(Vec<usize>, Vec<Constraint>)> {
    let mut k2i = HashMap::new();
    let mut keys = Vec::new();
    let mut constraints = Vec::new();

    for r in 0..rows {
        if (r & 7) == 0 && Instant::now() > deadline {
            return None;
        }
        for c in 0..cols {
            let idx = r * cols + c;
            if !rev[idx] || board[idx] <= 0 {
                continue;
            }
            let mut f = 0i32;
            let mut unk = Vec::new();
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
                return None;
            }
            if !unk.is_empty() {
                let vars = unk
                    .into_iter()
                    .map(|k| {
                        *k2i.entry(k).or_insert_with(|| {
                            let id = keys.len();
                            keys.push(k);
                            id
                        })
                    })
                    .collect();
                constraints.push(Constraint { need, variables: vars });
            }
        }
    }
    Some((keys, constraints))
}

struct Component {
    variables: Vec<usize>,
    constraint_ids: Vec<usize>,
}

fn components(n_vars: usize, cons: &[Constraint], fixed: &[u8]) -> Vec<Component> {
    let mut v2c = vec![Vec::new(); n_vars];
    for (ci, c) in cons.iter().enumerate() {
        for &v in &c.variables {
            v2c[v].push(ci);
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
                    if !vis_v[v] && fixed[v] == 0 {
                        vis_v[v] = true;
                        qv.push(v);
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

fn reduce_subsets(
    n_vars: usize,
    cons: &[Constraint],
    fixed: &mut [u8],
    safe_set: &mut HashSet<usize>,
    mine_set: &mut HashSet<usize>,
    deadline: Instant,
) -> Vec<Constraint> {
    struct Eq {
        need: i32,
        vars: HashSet<usize>,
        alive: bool,
    }
    let mut eqs: Vec<Eq> = cons
        .iter()
        .map(|c| Eq {
            need: c.need,
            vars: c.variables.iter().copied().collect(),
            alive: true,
        })
        .collect();

    let sig = |need: i32, vars: &HashSet<usize>| -> String {
        let mut v: Vec<usize> = vars.iter().copied().collect();
        v.sort_unstable();
        format!(
            "{}|{}",
            need,
            v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
        )
    };

    let mut seen: HashSet<String> = eqs.iter().map(|e| sig(e.need, &e.vars)).collect();
    let mut v2e: Vec<HashSet<usize>> = vec![HashSet::new(); n_vars];
    for (ei, e) in eqs.iter().enumerate() {
        for &v in &e.vars {
            v2e[v].insert(ei);
        }
    }

    let mut q = Vec::new();
    let mark_s = |v: usize, fixed: &mut [u8], safe_set: &mut HashSet<usize>, q: &mut Vec<usize>| {
        if fixed[v] == 0 {
            fixed[v] = 1;
            safe_set.insert(v);
            q.push(v);
        }
    };
    let mark_m = |v: usize, fixed: &mut [u8], mine_set: &mut HashSet<usize>, q: &mut Vec<usize>| {
        if fixed[v] == 0 {
            fixed[v] = 2;
            mine_set.insert(v);
            q.push(v);
        }
    };

    for ei in 0..eqs.len() {
        if eqs[ei].vars.is_empty() {
            eqs[ei].alive = false;
            continue;
        }
        if eqs[ei].need == 0 {
            for &v in &eqs[ei].vars {
                mark_s(v, fixed, safe_set, &mut q);
            }
            eqs[ei].vars.clear();
            eqs[ei].alive = false;
        } else if eqs[ei].need == eqs[ei].vars.len() as i32 {
            for &v in &eqs[ei].vars {
                mark_m(v, fixed, mine_set, &mut q);
            }
            eqs[ei].vars.clear();
            eqs[ei].alive = false;
        }
    }

    let drain = |q: &mut Vec<usize>,
                 eqs: &mut [Eq],
                 v2e: &mut [HashSet<usize>],
                 fixed: &mut [u8],
                 safe_set: &mut HashSet<usize>,
                 mine_set: &mut HashSet<usize>| {
        while let Some(v) = q.pop() {
            let is_m = fixed[v] == 2;
            let list: Vec<usize> = v2e[v].drain().collect();
            for ei in list {
                if !eqs[ei].alive || !eqs[ei].vars.remove(&v) {
                    continue;
                }
                if is_m {
                    eqs[ei].need -= 1;
                }
                if eqs[ei].vars.is_empty() {
                    eqs[ei].alive = false;
                } else if eqs[ei].need == 0 {
                    let vs: Vec<usize> = eqs[ei].vars.drain().collect();
                    eqs[ei].alive = false;
                    for vv in vs {
                        mark_s(vv, fixed, safe_set, q);
                    }
                } else if eqs[ei].need == eqs[ei].vars.len() as i32 {
                    let vs: Vec<usize> = eqs[ei].vars.drain().collect();
                    eqs[ei].alive = false;
                    for vv in vs {
                        mark_m(vv, fixed, mine_set, q);
                    }
                }
            }
        }
    };

    drain(&mut q, &mut eqs, &mut v2e, fixed, safe_set, mine_set);

    let max_eqs = (cons.len() * 4).clamp(512, 4096);
    let mut ops: usize = 0;
    let mut timed_out = false;
    for _pass in 0..6 {
        if Instant::now() > deadline {
            break;
        }
        let mut changed = false;
        let mut by_var: HashMap<usize, Vec<usize>> = HashMap::new();
        for (ei, e) in eqs.iter().enumerate() {
            if e.alive && !e.vars.is_empty() {
                for &v in &e.vars {
                    by_var.entry(v).or_default().push(ei);
                }
            }
        }
        let mut pairs = HashSet::new();
        let mut new_eqs = Vec::new();
        'outer: for list in by_var.values() {
            for &a in list {
                for &b in list {
                    ops = ops.wrapping_add(1);
                    if (ops & 255) == 0 && Instant::now() > deadline {
                        timed_out = true;
                        break 'outer;
                    }
                    if a == b || !eqs[a].alive || !eqs[b].alive {
                        continue;
                    }
                    if eqs[a].vars.len() >= eqs[b].vars.len() {
                        continue;
                    }
                    if !pairs.insert((a, b)) {
                        continue;
                    }
                    if eqs[a].vars.iter().all(|v| eqs[b].vars.contains(v)) {
                        let diff: Vec<usize> = eqs[b]
                            .vars
                            .iter()
                            .copied()
                            .filter(|v| !eqs[a].vars.contains(v))
                            .collect();
                        let need = eqs[b].need - eqs[a].need;
                        if need < 0 || need > diff.len() as i32 {
                            continue;
                        }
                        if need == 0 {
                            for v in diff {
                                mark_s(v, fixed, safe_set, &mut q);
                            }
                            changed = true;
                        } else if need == diff.len() as i32 {
                            for v in diff {
                                mark_m(v, fixed, mine_set, &mut q);
                            }
                            changed = true;
                        } else if eqs.len() + new_eqs.len() < max_eqs {
                            let set: HashSet<usize> = diff.into_iter().collect();
                            let sg = sig(need, &set);
                            if seen.insert(sg) {
                                new_eqs.push((need, set));
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
        for (need, set) in new_eqs {
            let ei = eqs.len();
            for &v in &set {
                v2e[v].insert(ei);
            }
            eqs.push(Eq {
                need,
                vars: set,
                alive: true,
            });
        }
        drain(&mut q, &mut eqs, &mut v2e, fixed, safe_set, mine_set);
        if !changed || timed_out {
            break;
        }
    }

    eqs.into_iter()
        .filter(|e| e.alive && !e.vars.is_empty())
        .map(|e| Constraint {
            need: e.need,
            variables: e.vars.into_iter().collect(),
        })
        .collect()
}

pub struct AnalyzeResult {
    pub safe: Vec<(usize, usize)>,
    pub mines: Vec<(usize, usize)>,
    pub invalid: bool,
    pub probs: HashMap<usize, f64>,
    pub frontier_keys: Vec<usize>,
    pub unsolved: Vec<usize>,
}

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
    let Some((keys, raw_cons)) = build_constraints(board, rev, flg, rows, cols, deadline) else {
        return AnalyzeResult {
            safe: Vec::new(),
            mines: Vec::new(),
            invalid: true,
            probs: HashMap::new(),
            frontier_keys: Vec::new(),
            unsolved: Vec::new(),
        };
    };
    if keys.is_empty() {
        return AnalyzeResult {
            safe: Vec::new(),
            mines: Vec::new(),
            invalid: false,
            probs: HashMap::new(),
            frontier_keys: Vec::new(),
            unsolved: Vec::new(),
        };
    }

    let mut fixed = vec![0u8; keys.len()];
    let mut safe = HashSet::new();
    let mut mines = HashSet::new();
    let mut probs = HashMap::new();
    let cons = if with_probs || reduce {
        reduce_subsets(keys.len(), &raw_cons, &mut fixed, &mut safe, &mut mines, deadline)
    } else {
        raw_cons
    };

    let mut skipped = Vec::new();
    let mut timed_out = false;
    for comp in components(keys.len(), &cons, &fixed) {
        if with_probs && !timed_out && Instant::now() > deadline {
            timed_out = true;
        }
        if timed_out || comp.variables.len() > max_vars {
            if with_probs {
                skipped.extend(comp.variables);
            }
            continue;
        }
        let res = backtrack(&comp.variables, &comp.constraint_ids, &cons, max_sol, deadline);
        if res.invalid {
            return AnalyzeResult {
                safe: Vec::new(),
                mines: Vec::new(),
                invalid: true,
                probs: HashMap::new(),
                frontier_keys: Vec::new(),
                unsolved: Vec::new(),
            };
        }
        if res.incomplete && with_probs {
            skipped.extend(comp.variables.iter().copied());
        }
        if !res.incomplete {
            for (i, &vi) in comp.variables.iter().enumerate() {
                if res.mine_counts[i] == 0 {
                    safe.insert(vi);
                } else if res.mine_counts[i] == res.solutions {
                    mines.insert(vi);
                } else if with_probs {
                    probs.insert(keys[vi], res.mine_counts[i] as f64 / res.solutions as f64);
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
        probs,
        frontier_keys: keys,
        unsolved,
    }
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
    let total = rows * cols;
    let mut rev = vec![false; total];
    let mut flg = vec![false; total];
    let mut rev_cnt = 0usize;
    let mut flg_cnt = 0usize;
    let mut frontier = HashSet::new();

    let add_front = |r: usize, c: usize, rev: &[bool], frontier: &mut HashSet<usize>| {
        neighbors(r, c, rows, cols, |nr, nc| {
            let ni = nr * cols + nc;
            if rev[ni] && board[ni] > 0 {
                frontier.insert(ni);
            }
        });
    };

    let open_flood = |r: usize,
                      c: usize,
                      rev: &mut [bool],
                      flg: &[bool],
                      rev_cnt: &mut usize,
                      frontier: &mut HashSet<usize>,
                      opened: &mut Vec<usize>|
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
        opened.push(idx);
        let mut q = VecDeque::new();
        q.push_back((r, c));
        let mut steps = 0usize;
        while let Some((cr, cc)) = q.pop_front() {
            steps += 1;
            if (steps & 255) == 0 && Instant::now() > deadline {
                return false;
            }
            let ci = cr * cols + cc;
            if board[ci] > 0 {
                frontier.insert(ci);
            }
            add_front(cr, cc, rev, frontier);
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
                            opened.push(ni);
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

    let mut opened = Vec::new();
    if !open_flood(
        sr,
        sc,
        &mut rev,
        &flg,
        &mut rev_cnt,
        &mut frontier,
        &mut opened,
    ) {
        return false;
    }

    let mut unflagged: HashSet<usize> = (0..total).filter(|&i| !rev[i] && !flg[i]).collect();

    for iter in 0..(4 * total) {
        if (iter & 7) == 0 && Instant::now() > deadline {
            return false;
        }
        if rev_cnt >= total - mines {
            return true;
        }
        let mut prog = false;
        let rem_m = mines as isize - flg_cnt as isize;
        let rem_u = unflagged.len() as isize;
        if rem_m < 0 || rem_u < rem_m {
            return false;
        }
        if rem_m == 0 {
            let todo: Vec<usize> = unflagged.iter().copied().collect();
            for k in todo {
                opened.clear();
                if !open_flood(
                    k / cols,
                    k % cols,
                    &mut rev,
                    &flg,
                    &mut rev_cnt,
                    &mut frontier,
                    &mut opened,
                ) {
                    return false;
                }
                for o in &opened {
                    unflagged.remove(o);
                }
                prog = true;
            }
            if prog {
                continue;
            }
        }
        if rem_u > 0 && rem_m == rem_u {
            let todo: Vec<usize> = unflagged.iter().copied().collect();
            for k in todo {
                if !rev[k] && !flg[k] {
                    flg[k] = true;
                    flg_cnt += 1;
                    add_front(k / cols, k % cols, &rev, &mut frontier);
                    unflagged.remove(&k);
                    prog = true;
                }
            }
            if prog {
                continue;
            }
        }

        let snap: Vec<usize> = frontier.drain().collect();
        for k in snap {
            let r = k / cols;
            let c = k % cols;
            if !rev[k] || board[k] <= 0 {
                continue;
            }
            let mut unk = Vec::new();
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
                return false;
            }
            if !unk.is_empty() {
                if need == 0 {
                    for (nr, nc) in unk {
                        opened.clear();
                        if !open_flood(
                            nr,
                            nc,
                            &mut rev,
                            &flg,
                            &mut rev_cnt,
                            &mut frontier,
                            &mut opened,
                        ) {
                            return false;
                        }
                        for o in &opened {
                            unflagged.remove(o);
                        }
                        prog = true;
                    }
                } else if need == unk.len() as i32 {
                    for (nr, nc) in unk {
                        let ni = nr * cols + nc;
                        if !rev[ni] && !flg[ni] {
                            flg[ni] = true;
                            flg_cnt += 1;
                            add_front(nr, nc, &rev, &mut frontier);
                            unflagged.remove(&ni);
                            prog = true;
                        }
                    }
                }
            }
        }
        if prog {
            continue;
        }

        let res = analyze(
            board,
            &rev,
            &flg,
            rows,
            cols,
            SOLVER_MAX_VARS,
            SOLVER_MAX_SOLUTIONS,
            false,
            true,
            deadline,
        );
        if res.invalid {
            return false;
        }
        for (r, c) in res.mines {
            let ni = r * cols + c;
            if !rev[ni] && !flg[ni] {
                flg[ni] = true;
                flg_cnt += 1;
                add_front(r, c, &rev, &mut frontier);
                unflagged.remove(&ni);
                prog = true;
            }
        }
        for (r, c) in res.safe {
            opened.clear();
            if !open_flood(
                r,
                c,
                &mut rev,
                &flg,
                &mut rev_cnt,
                &mut frontier,
                &mut opened,
            ) {
                return false;
            }
            for o in &opened {
                unflagged.remove(o);
            }
            prog = true;
        }
        if !prog {
            return false;
        }
    }
    rev_cnt >= total - mines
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
    let mut best: Option<(usize, usize, f64)> = None;
    for (&k, &p) in &res.probs {
        if best.map_or(true, |b| p < b.2) {
            best = Some((k / cols, k % cols, p));
        }
    }
    let f_set: HashSet<usize> = res.frontier_keys.iter().copied().collect();
    let outside = unrev.saturating_sub(f_set.len());
    if outside > 0 {
        let sum: f64 = res.probs.values().sum();
        let denom = (outside + res.unsolved.len()) as f64;
        let op = ((rem_m - sum) / denom).clamp(0.0, 1.0);
        if best.map_or(true, |b| op < b.2 - 1e-9) {
            for r in 0..rows {
                for c in 0..cols {
                    let k = r * cols + c;
                    if !rev[k] && !flg[k] && !f_set.contains(&k) {
                        return Some((r, c, op));
                    }
                }
            }
        }
    }
    best
}

pub struct GeneratedBoard {
    pub board: Vec<i8>,
    pub bv3: usize,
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
    let (tx, rx) = mpsc::channel();
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 4))
        .unwrap_or(2);
    let deadline = Instant::now() + Duration::from_secs_f32(timeout_secs.clamp(0.1, 30.0));
    let found = Arc::new(AtomicBool::new(false));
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
                let b = gen_board(rows, cols, mines, sr, sc, None);
                if is_solvable(&b, rows, cols, mines, sr, sc, deadline) {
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
