#!/usr/bin/env node
/**
 * Standalone Node.js smoke & soundness test for web/index.html solver.
 * Zero external dependencies (no Playwright required).
 *
 * Run: node tests/web_solver_smoke.cjs
 */
'use strict';

const fs = require('fs');
const path = require('path');
const assert = require('assert');

const htmlPath = path.join(__dirname, '..', 'web', 'index.html');
const html = fs.readFileSync(htmlPath, 'utf8');
const startScript = html.lastIndexOf('<script>');
const endScript = html.lastIndexOf('</script>');
assert(startScript >= 0 && endScript > startScript, 'Main <script> block not found');
const js = html.slice(startScript + 8, endScript);

// 1. Syntax check entire main JS script block
new Function(js);
console.log('[PASS] web/index.html main <script> syntax check');

function extractFn(src, name) {
  const idx = src.indexOf(`function ${name}(`);
  assert(idx >= 0, `Missing function ${name}`);
  let i = src.indexOf('{', idx);
  let depth = 0;
  for (; i < src.length; i++) {
    if (src[i] === '{') depth++;
    else if (src[i] === '}') {
      depth--;
      if (depth === 0) return src.slice(idx, i + 1);
    }
  }
  throw new Error(`Unclosed function ${name}`);
}

const bundle = [
  extractFn(js, 'inB'),
  extractFn(js, 'nbrs'),
  extractFn(js, 'genBoard'),
  extractFn(js, 'workerMain').replace(
    /\n\s*self\.onmessage\s*=/,
    '\n    self.__analyze = analyze;\n    self.onmessage ='
  ),
  'return { genBoard, nbrs, runWorker: (s) => workerMain(s) };',
].join('\n');

const { genBoard, nbrs, runWorker } = new Function(bundle)();
const host = { postMessage() {} };
runWorker(host);
const analyze = host.__analyze;

const parseKey = (cols) => (k) => {
  if (typeof k === 'number') return k;
  if (Array.isArray(k)) return k[0] * cols + k[1];
  const [r, c] = String(k).split(',').map(Number);
  return r * cols + c;
};

// 2. Unit test: BUG-1 (sum_min < sum_max global remaining mines coupling)
{
  const b = [
    [1, 0, 0, 0, 0],
    [0, 0, 0, 0, 0],
    [1, 0, 0, 0, 0],
  ];
  const rev = [
    [true, false, true, true, false],
    [true, false, true, true, false],
    [true, false, true, true, true],
  ];
  const flg = Array.from({ length: 3 }, () => Array(5).fill(false));
  const r2 = analyze(b, rev, flg, 3, 5, 22, 60000, true, 2, 5);
  assert(!r2.invalid && !r2.outsideSafe, 'rem=2 must NOT be outsideSafe when sum_min=1 < sum_max=2');
  const r3 = analyze(b, rev, flg, 3, 5, 22, 60000, true, 3, 5);
  assert(!r3.invalid && !r3.outsideMines, 'rem=3 must NOT be outsideMines when sum_max+outside=4 > 3');
  const r1 = analyze(b, rev, flg, 3, 5, 22, 60000, true, 1, 5);
  assert(!r1.invalid && r1.outsideSafe, 'rem=1 MUST be outsideSafe when sum_min=1 == rem');
  const r4 = analyze(b, rev, flg, 3, 5, 22, 60000, true, 4, 5);
  assert(!r4.invalid && r4.outsideMines, 'rem=4 MUST be outsideMines when sum_max+outside=4 == rem');
  console.log('[PASS] BUG-1 unit test (sum_min < sum_max)');
}

// 3. Unit test: 1-2-1 pattern
{
  const b = [
    [0, 0, 0],
    [1, 2, 1],
  ];
  const rev = [
    [false, false, false],
    [true, true, true],
  ];
  const flg = [
    [false, false, false],
    [false, false, false],
  ];
  const r = analyze(b, rev, flg, 2, 3, 22, 60000, true, 2, 3);
  const pk = parseKey(3);
  const s = new Set((r.safe || []).map(pk));
  const m = new Set((r.mines || []).map(pk));
  assert(!r.invalid && s.has(1) && m.has(0) && m.has(2), '1-2-1 must deduce safe=(0,1), mines=(0,0),(0,2)');
  console.log('[PASS] 1-2-1 pattern unit test');
}

function makeRng(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6D2B79F5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// 4. Exhaustive brute-force cross-check (400 small 4x4 boards)
{
  const rng = makeRng(999991);
  let checked = 0;
  let maxErr = 0;
  for (let trial = 0; trial < 400; trial++) {
    const rows = 4, cols = 4, mines = 3 + (trial % 4);
    const sr = Math.floor(rng() * rows), sc = Math.floor(rng() * cols);
    const b2d = genBoard(rows, cols, mines, sr, sc, rng);
    const rev = Array.from({ length: rows }, () => Array(cols).fill(false));
    const flg = Array.from({ length: rows }, () => Array(cols).fill(false));
    rev[sr][sc] = true;
    const safeCells = [];
    for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
      if (b2d[r][c] !== -1 && (r !== sr || c !== sc)) safeCells.push([r, c]);
    }
    const more = 1 + Math.floor(rng() * Math.min(4, safeCells.length));
    for (let k = 0; k < more; k++) {
      const idx = Math.floor(rng() * safeCells.length);
      const [r, c] = safeCells.splice(idx, 1)[0];
      rev[r][c] = true;
    }
    const unks = [];
    const uIdx = Array.from({ length: rows }, () => Array(cols).fill(-1));
    let flagCnt = 0;
    for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
      if (flg[r][c]) flagCnt++;
      else if (!rev[r][c]) { uIdx[r][c] = unks.length; unks.push(r * cols + c); }
    }
    if (!unks.length || unks.length > 14) continue;
    const rem = mines - flagCnt;
    const cons = [];
    for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
      if (!rev[r][c] || b2d[r][c] <= 0) continue;
      let f = 0, vs = [];
      nbrs(r, c, rows, cols, (nr, nc) => {
        if (flg[nr][nc]) f++;
        else if (!rev[nr][nc]) vs.push(uIdx[nr][nc]);
      });
      cons.push({ need: b2d[r][c] - f, vs });
    }
    const n = unks.length;
    let totalSol = 0;
    const mCnt = new Array(n).fill(0);
    const assign = new Array(n).fill(0);
    const dfs = (i, used) => {
      if (used > rem || used + (n - i) < rem) return;
      if (i === n) {
        for (const c of cons) {
          let s = 0;
          for (const v of c.vs) s += assign[v];
          if (s !== c.need) return;
        }
        totalSol++;
        for (let j = 0; j < n; j++) mCnt[j] += assign[j];
        return;
      }
      assign[i] = 0; dfs(i + 1, used);
      assign[i] = 1; dfs(i + 1, used + 1);
    };
    dfs(0, 0);
    const res = analyze(b2d, rev, flg, rows, cols, 22, 60000, true, rem, n);
    assert(!res.invalid, `trial ${trial}: unexpected invalid`);
    const pk = parseKey(cols);
    const fset = new Set((res.frontierKeys || []).map(pk));
    const safeSet = new Set((res.safe || []).map(pk));
    const mineSet = new Set((res.mines || []).map(pk));
    const probMap = new Map((res.probs || []).map(([k, p]) => [pk(k), p]));
    for (let j = 0; j < n; j++) {
      const cell = unks[j];
      const trueP = mCnt[j] / totalSol;
      const predSafe = safeSet.has(cell) || (!fset.has(cell) && res.outsideSafe);
      const predMine = mineSet.has(cell) || (!fset.has(cell) && res.outsideMines);
      if (predSafe) assert(mCnt[j] === 0, `trial ${trial} cell ${cell}: false safe`);
      if (predMine) assert(mCnt[j] === totalSol, `trial ${trial} cell ${cell}: false mine`);
      if (mCnt[j] > 0 && mCnt[j] < totalSol && fset.has(cell)) {
        const sp = probMap.get(cell);
        assert(sp !== undefined, `trial ${trial} cell ${cell}: missing prob`);
        const err = Math.abs(sp - trueP);
        if (err > maxErr) maxErr = err;
        assert(err < 1e-10, `trial ${trial} cell ${cell}: prob err ${err}`);
      }
    }
    checked++;
  }
  console.log(`[PASS] Brute-force DP cross-check: ${checked} states, maxProbErr=${maxErr.toExponential(3)}`);
}

// 5. Randomized multi-step fuzzing (1,700 games)
function fuzz(rows, cols, mines, games, maxVars, label) {
  const pk = parseKey(cols);
  let steps = 0;
  for (let g = 0; g < games; g++) {
    const rng = makeRng(20260 + g * 31 + rows * 7 + cols * 13);
    const sr = Math.floor(rng() * rows), sc = Math.floor(rng() * cols);
    const b2d = genBoard(rows, cols, mines, sr, sc, rng);
    const total = rows * cols;
    const rev = Array.from({ length: rows }, () => Array(cols).fill(false));
    const flg = Array.from({ length: rows }, () => Array(cols).fill(false));
    const flood = (r0, c0) => {
      const q = [[r0, c0]];
      rev[r0][c0] = true;
      while (q.length) {
        const [ur, uc] = q.pop();
        if (b2d[ur][uc] === 0) {
          nbrs(ur, uc, rows, cols, (nr, nc) => {
            if (!rev[nr][nc] && b2d[nr][nc] !== -1) {
              rev[nr][nc] = true;
              if (b2d[nr][nc] === 0) q.push([nr, nc]);
            }
          });
        }
      }
    };
    flood(sr, sc);
    for (let t = 0; t < 200; t++) {
      steps++;
      let flagCnt = 0, unflaggedCnt = 0;
      for (let i = 0; i < total; i++) {
        const r = Math.floor(i / cols), c = i % cols;
        if (flg[r][c]) flagCnt++;
        else if (!rev[r][c]) unflaggedCnt++;
      }
      if (!unflaggedCnt) break;
      const rem = mines - flagCnt;
      const res = analyze(b2d, rev, flg, rows, cols, maxVars, 60000, true, rem, unflaggedCnt);
      assert(!res.invalid, `${label} g=${g} t=${t}: false invalid`);
      const fset = new Set((res.frontierKeys || []).map(pk));
      for (const k of (res.safe || [])) {
        const idx = pk(k);
        assert(b2d[Math.floor(idx / cols)][idx % cols] !== -1, `${label} g=${g} t=${t}: false safe`);
      }
      for (const k of (res.mines || [])) {
        const idx = pk(k);
        assert(b2d[Math.floor(idx / cols)][idx % cols] === -1, `${label} g=${g} t=${t}: false mine`);
      }
      if (res.outsideSafe) {
        for (let i = 0; i < total; i++) {
          const r = Math.floor(i / cols), c = i % cols;
          if (!rev[r][c] && !flg[r][c] && !fset.has(i)) {
            assert(b2d[r][c] !== -1, `${label} g=${g} t=${t}: false outsideSafe`);
          }
        }
      }
      if (res.outsideMines) {
        for (let i = 0; i < total; i++) {
          const r = Math.floor(i / cols), c = i % cols;
          if (!rev[r][c] && !flg[r][c] && !fset.has(i)) {
            assert(b2d[r][c] === -1, `${label} g=${g} t=${t}: false outsideMines`);
          }
        }
      }
      let progressed = false;
      for (const k of (res.mines || [])) {
        const idx = pk(k), r = Math.floor(idx / cols), c = idx % cols;
        if (!flg[r][c]) { flg[r][c] = true; progressed = true; }
      }
      for (const k of (res.safe || [])) {
        const idx = pk(k), r = Math.floor(idx / cols), c = idx % cols;
        if (!rev[r][c]) { flood(r, c); progressed = true; }
      }
      if (!progressed) break;
    }
  }
  console.log(`[PASS] Fuzz ${label}: ${games} games / ${steps} steps, 0 errors`);
}

fuzz(9, 9, 10, 1000, 18, '9x9/10');
fuzz(16, 16, 40, 500, 12, '16x16/40');
fuzz(16, 30, 99, 200, 12, '16x30/99');
console.log('ALL WEB SOLVER SMOKE TESTS PASSED!');
