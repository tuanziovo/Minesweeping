package com.minesweeper.game.core

import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.floor

data class AnalyzeResult(
    val safe: Set<Int>,
    val mines: Set<Int>,
    val probs: Map<Int, Double>,
    val usedFallback: Boolean,
    val hasContradiction: Boolean = false,
)

data class GeneratedBoard(
    val board: IntArray,
    val fallbackUsed: Boolean,
    val seedUsed: Long? = null,
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is GeneratedBoard) return false
        return board.contentEquals(other.board) &&
            fallbackUsed == other.fallbackUsed &&
            seedUsed == other.seedUsed
    }

    override fun hashCode(): Int {
        var result = board.contentHashCode()
        result = 31 * result + fallbackUsed.hashCode()
        result = 31 * result + (seedUsed?.hashCode() ?: 0)
        return result
    }
}

/**
 * Deterministic Mulberry32 PRNG matching the web & Rust implementations.
 */
class Mulberry32(seed: Int) {
    private var state: UInt = seed.toUInt()

    fun nextDouble(): Double {
        state += 1831565813u
        var t = (state xor (state shr 15)) * (1u or state)
        t = (t + ((t xor (t shr 7)) * (61u or t))) xor t
        return (t xor (t shr 14)).toDouble() / 4294967296.0
    }

    fun nextInt(bound: Int): Int {
        if (bound <= 1) return 0
        return floor(nextDouble() * bound.toDouble()).toInt().coerceIn(0, bound - 1)
    }
}

object Solver {
    const val MAX_EXACT_VARS = 22
    const val MAX_SOLUTIONS = 60_000

    /**
     * FNV-1a 32-bit daily challenge seed matching web `daily()`.
     */
    fun dailySeedLegacy(dateStr: String): UInt {
        var h = 2166136261u
        for (b in dateStr.toByteArray(Charsets.UTF_8)) {
            h = h xor (b.toUByte().toUInt())
            h *= 16777619u
        }
        return h
    }

    /**
     * Generates a board with a guaranteed 3x3 safe zone around ([safeRow], [safeCol]).
     */
    fun generateBoard(
        rows: Int,
        cols: Int,
        mines: Int,
        safeRow: Int,
        safeCol: Int,
        seeded: Mulberry32? = null,
    ): IntArray {
        val total = rows * cols
        val board = IntArray(total)
        val candidates = ArrayList<Int>(total)
        for (k in 0 until total) {
            val r = k / cols
            val c = k % cols
            if (abs(r - safeRow) > 1 || abs(c - safeCol) > 1) {
                candidates += k
            }
        }
        val need = mines.coerceIn(0, candidates.size)
        if (seeded != null) {
            for (i in candidates.lastIndex downTo 1) {
                val j = seeded.nextInt(i + 1)
                val tmp = candidates[i]
                candidates[i] = candidates[j]
                candidates[j] = tmp
            }
        } else {
            candidates.shuffle()
        }
        for (i in 0 until need) {
            val k = candidates[i]
            board[k] = -1
            val r = k / cols
            val c = k % cols
            GameEngine.forEachNeighbor(r, c, rows, cols) { nr, nc ->
                val ni = nr * cols + nc
                if (board[ni] != -1) board[ni] += 1
            }
        }
        return board
    }

    private data class Constraint(
        val need: Int,
        val vars: IntArray, // sorted unique cell indices
    )

    /**
     * Analyzes current board state using:
     * 1. Direct single-cell deduction
     * 2. Pairwise subset reduction
     * 3. Connected-component exact backtracking with mine-count weighting (up to [MAX_EXACT_VARS])
     * 4. Local probability fallback for oversized frontiers
     */
    fun analyzeWithRemaining(
        rows: Int,
        cols: Int,
        board: IntArray,
        revealed: BooleanArray,
        flagged: BooleanArray,
        totalMines: Int,
        cancel: AtomicBoolean? = null,
    ): AnalyzeResult {
        val n = rows * cols
        val safe = LinkedHashSet<Int>()
        val knownMines = LinkedHashSet<Int>()
        val unrevealed = mutableListOf<Int>()
        var flaggedCount = 0

        for (i in 0 until n) {
            if (flagged[i]) {
                flaggedCount += 1
                knownMines += i
            } else if (!revealed[i]) {
                unrevealed += i
            }
        }

        if (flaggedCount > totalMines) {
            return AnalyzeResult(emptySet(), knownMines, emptyMap(), usedFallback = false, hasContradiction = true)
        }

        if (unrevealed.isEmpty()) {
            return AnalyzeResult(emptySet(), knownMines, emptyMap(), usedFallback = false)
        }
        var remainingMines = totalMines - flaggedCount

        // Iterative logical deduction: direct + subset reduction
        var progress = true
        while (progress && cancel?.get() != true) {
            progress = false
            val constraints = buildConstraints(rows, cols, board, revealed, knownMines, safe)

            // Contradiction check (e.g., player placed wrong flag)
            if (constraints.any { it.need < 0 || it.need > it.vars.size }) {
                return AnalyzeResult(emptySet(), knownMines, emptyMap(), usedFallback = false, hasContradiction = true)
            }

            // Direct rules
            for (con in constraints) {
                if (con.vars.isEmpty()) continue
                if (con.need == 0) {
                    for (v in con.vars) {
                        if (safe.add(v)) progress = true
                    }
                } else if (con.need == con.vars.size) {
                    for (v in con.vars) {
                        if (knownMines.add(v)) {
                            remainingMines -= 1
                            if (remainingMines < 0) {
                                return AnalyzeResult(emptySet(), knownMines, emptyMap(), usedFallback = false, hasContradiction = true)
                            }
                            progress = true
                        }
                    }
                }
            }

            if (progress) continue

            // Subset reduction (A ⊂ B => B \ A has need_B - need_A)
            outer@ for (i in constraints.indices) {
                val a = constraints[i]
                if (a.vars.isEmpty()) continue
                for (j in constraints.indices) {
                    if (i == j) continue
                    val b = constraints[j]
                    if (b.vars.size <= a.vars.size) continue
                    if (!isSubset(a.vars, b.vars)) continue
                    val diffVars = difference(b.vars, a.vars)
                    val diffNeed = b.need - a.need
                    if (diffNeed == 0) {
                        for (v in diffVars) {
                            if (safe.add(v)) progress = true
                        }
                        if (progress) break@outer
                    } else if (diffNeed == diffVars.size) {
                        for (v in diffVars) {
                            if (knownMines.add(v)) {
                                remainingMines -= 1
                                if (remainingMines < 0) {
                                    return AnalyzeResult(emptySet(), knownMines, emptyMap(), usedFallback = false, hasContradiction = true)
                                }
                                progress = true
                            }
                        }
                        if (progress) break@outer
                    }
                }
            }
        }

        val probs = HashMap<Int, Double>()
        for (s in safe) probs[s] = 0.0
        for (m in knownMines) if (!flagged[m]) probs[m] = 1.0

        val unknownCells = unrevealed.filter { it !in safe && it !in knownMines }
        if (unknownCells.isEmpty()) {
            return AnalyzeResult(safe, knownMines, probs, usedFallback = false)
        }

        // Remaining trivial global checks
        if (remainingMines == 0) {
            for (u in unknownCells) {
                safe += u
                probs[u] = 0.0
            }
            return AnalyzeResult(safe, knownMines, probs, usedFallback = false)
        }
        if (remainingMines >= unknownCells.size) {
            for (u in unknownCells) {
                knownMines += u
                probs[u] = 1.0
            }
            return AnalyzeResult(safe, knownMines, probs, usedFallback = false)
        }

        // Exact backtracking on frontier connected components
        val frontierConstraints = buildConstraints(rows, cols, board, revealed, knownMines, safe)
            .filter { it.vars.isNotEmpty() }
        val frontierVars = LinkedHashSet<Int>()
        for (con in frontierConstraints) {
            for (v in con.vars) frontierVars += v
        }

        var usedFallback = false
        val components = splitComponents(frontierConstraints)
        var accountedMines = 0.0
        var sumCompMin = 0
        var sumCompMax = 0
        var allExact = true

        for (comp in components) {
            if (cancel?.get() == true) {
                usedFallback = true
                allExact = false
                break
            }
            val compVars = LinkedHashSet<Int>()
            for (con in comp) for (v in con.vars) compVars += v
            val varList = compVars.toList()

            if (varList.size <= MAX_EXACT_VARS) {
                val res = solveComponent(varList, comp, remainingMines, cancel)
                if (res != null && res.totalSolutions > 0) {
                    sumCompMin += res.minMines
                    sumCompMax += res.maxMines
                    for (i in varList.indices) {
                        val cell = varList[i]
                        val p = res.mineCounts[i].toDouble() / res.totalSolutions.toDouble()
                        probs[cell] = p
                        accountedMines += p
                        if (res.mineCounts[i] == 0L) safe += cell
                        else if (res.mineCounts[i] == res.totalSolutions) knownMines += cell
                    }
                    continue
                }
            }
            allExact = false
            usedFallback = true
            // Local ratio fallback for oversized/timed-out component
            val localSum = HashMap<Int, Double>()
            val localCnt = HashMap<Int, Int>()
            for (con in comp) {
                val p = (con.need.toDouble() / con.vars.size.toDouble()).coerceIn(0.0, 1.0)
                for (v in con.vars) {
                    localSum[v] = (localSum[v] ?: 0.0) + p
                    localCnt[v] = (localCnt[v] ?: 0) + 1
                }
            }
            for (v in varList) {
                val est = (localSum[v] ?: 0.0) / (localCnt[v] ?: 1)
                probs[v] = est
                accountedMines += est
            }
        }

        // Cross-component feasibility check against global remaining mines
        val interiorCells = unknownCells.filter { it !in frontierVars }
        if (allExact && components.isNotEmpty()) {
            if (sumCompMin > remainingMines || sumCompMax + interiorCells.size < remainingMines) {
                return AnalyzeResult(emptySet(), knownMines, emptyMap(), usedFallback = false, hasContradiction = true)
            }
        }

        // Assign uniform probability to interior (non-frontier) cells
        if (interiorCells.isNotEmpty()) {
            val interiorProb = ((remainingMines - accountedMines) / interiorCells.size.toDouble())
                .coerceIn(0.0, 1.0)
            for (cell in interiorCells) {
                probs[cell] = interiorProb
            }
        }

        return AnalyzeResult(safe, knownMines, probs, usedFallback)
    }

    /**
     * Picks the best hint cell:
     * 1. Any logically proven safe cell
     * 2. Otherwise the unknown cell with lowest mine probability
     */
    fun pickHintCell(
        rows: Int,
        cols: Int,
        board: IntArray,
        revealed: BooleanArray,
        flagged: BooleanArray,
        totalMines: Int,
        cancel: AtomicBoolean? = null,
    ): Int? {
        val analysis = analyzeWithRemaining(rows, cols, board, revealed, flagged, totalMines, cancel)
        analysis.safe.firstOrNull { !revealed[it] && !flagged[it] }?.let { return it }
        return analysis.probs.entries
            .filter { (idx, _) -> !revealed[idx] && !flagged[idx] && idx !in analysis.mines }
            .minByOrNull { it.value }
            ?.key
    }

    /**
     * Verifies whether a generated board is solvable from ([startRow], [startCol]) without guessing.
     */
    fun isSolvableWithoutGuess(
        board: IntArray,
        rows: Int,
        cols: Int,
        startRow: Int,
        startCol: Int,
        cancel: AtomicBoolean? = null,
    ): Boolean {
        val n = rows * cols
        val totalMines = board.count { it == -1 }
        val nonMines = n - totalMines
        val revealed = BooleanArray(n)
        val flagged = BooleanArray(n)
        var revealedCount = 0

        fun flood(startIdx: Int) {
            if (revealed[startIdx] || flagged[startIdx]) return
            val q = ArrayDeque<Int>()
            q.add(startIdx)
            revealed[startIdx] = true
            revealedCount += 1
            while (q.isNotEmpty()) {
                val cur = q.removeFirst()
                if (board[cur] == 0) {
                    val cr = cur / cols
                    val cc = cur % cols
                    GameEngine.forEachNeighbor(cr, cc, rows, cols) { nr, nc ->
                        val ni = nr * cols + nc
                        if (!revealed[ni] && !flagged[ni] && board[ni] != -1) {
                            revealed[ni] = true
                            revealedCount += 1
                            if (board[ni] == 0) q.add(ni)
                        }
                    }
                }
            }
        }

        flood(startRow * cols + startCol)
        if (revealedCount >= nonMines) return true

        var guard = 0
        while (revealedCount < nonMines && guard < n + 10) {
            if (cancel?.get() == true) return false
            guard += 1
            val res = analyzeWithRemaining(rows, cols, board, revealed, flagged, totalMines, cancel)
            var changed = false
            for (m in res.mines) {
                if (!flagged[m]) {
                    flagged[m] = true
                    changed = true
                }
            }
            for (s in res.safe) {
                if (!revealed[s] && !flagged[s]) {
                    if (board[s] == -1) return false // Should never happen for sound solver
                    flood(s)
                    changed = true
                }
            }
            if (!changed) return false
        }
        return revealedCount >= nonMines
    }

    /**
     * Generates a guaranteed no-guess board within [timeoutMs], respecting [cancel].
     * Falls back to a standard safe-zone board if the timeout expires.
     */
    fun generateNoGuessBoard(
        rows: Int,
        cols: Int,
        mines: Int,
        startRow: Int,
        startCol: Int,
        timeoutMs: Long = 6000L,
        seed: Long? = null,
        cancel: AtomicBoolean? = null,
    ): GeneratedBoard {
        val deadlineNanos = System.nanoTime() + timeoutMs.coerceIn(100L, 30_000L) * 1_000_000L
        val rng = seed?.let { Mulberry32((it xor (it ushr 32)).toInt()) }
        var attempts = 0
        while (attempts < 400 && System.nanoTime() < deadlineNanos) {
            if (cancel?.get() == true) break
            attempts += 1
            val candidate = generateBoard(rows, cols, mines, startRow, startCol, rng)
            if (isSolvableWithoutGuess(candidate, rows, cols, startRow, startCol, cancel)) {
                return GeneratedBoard(candidate, fallbackUsed = false, seedUsed = seed)
            }
        }
        val fallback = generateBoard(rows, cols, mines, startRow, startCol, rng)
        return GeneratedBoard(fallback, fallbackUsed = true, seedUsed = seed)
    }

    private data class ComponentSolution(
        val totalSolutions: Long,
        val mineCounts: LongArray,
        val minMines: Int = 0,
        val maxMines: Int = 0,
    )

    private fun solveComponent(
        vars: List<Int>,
        constraints: List<Constraint>,
        maxMines: Int,
        cancel: AtomicBoolean?,
    ): ComponentSolution? {
        val indexMap = HashMap<Int, Int>(vars.size)
        vars.forEachIndexed { idx, cell -> indexMap[cell] = idx }

        val mappedCons = constraints.map { con ->
            val mappedVars = con.vars.toList().mapNotNull { indexMap[it] }.toIntArray()
            Constraint(con.need, mappedVars)
        }
        val varCons = Array(vars.size) { mutableListOf<Int>() }
        mappedCons.forEachIndexed { ci, con ->
            for (vi in con.vars) varCons[vi] += ci
        }

        val assign = IntArray(vars.size) { -1 }
        val mineCounts = LongArray(vars.size)
        var totalSolutions = 0L
        var minFound = Int.MAX_VALUE
        var maxFound = 0
        var aborted = false

        fun backtrack(pos: Int, usedMines: Int) {
            if (aborted) return
            if (totalSolutions >= MAX_SOLUTIONS || cancel?.get() == true) {
                aborted = true
                return
            }
            if (usedMines > maxMines) return
            if (pos == vars.size) {
                totalSolutions += 1L
                if (usedMines < minFound) minFound = usedMines
                if (usedMines > maxFound) maxFound = usedMines
                for (i in assign.indices) {
                    if (assign[i] == 1) mineCounts[i] += 1L
                }
                return
            }

            for (value in 0..1) {
                if (value == 1 && usedMines + 1 > maxMines) continue
                assign[pos] = value
                var ok = true
                for (ci in varCons[pos]) {
                    val con = mappedCons[ci]
                    var placed = 0
                    var undecided = 0
                    for (vi in con.vars) {
                        when (assign[vi]) {
                            1 -> placed += 1
                            -1 -> undecided += 1
                        }
                    }
                    if (placed > con.need || placed + undecided < con.need) {
                        ok = false
                        break
                    }
                }
                if (ok) backtrack(pos + 1, usedMines + value)
            }
            assign[pos] = -1
        }

        backtrack(0, 0)
        return if (aborted || totalSolutions == 0L) null else ComponentSolution(totalSolutions, mineCounts, minFound, maxFound)
    }

    private fun buildConstraints(
        rows: Int,
        cols: Int,
        board: IntArray,
        revealed: BooleanArray,
        knownMines: Set<Int>,
        knownSafe: Set<Int>,
    ): List<Constraint> {
        val result = ArrayList<Constraint>()
        for (r in 0 until rows) {
            for (c in 0 until cols) {
                val idx = r * cols + c
                if (!revealed[idx]) continue
                val num = board[idx]
                if (num < 0) continue
                var need = num
                val unknown = mutableListOf<Int>()
                GameEngine.forEachNeighbor(r, c, rows, cols) { nr, nc ->
                    val ni = nr * cols + nc
                    if (ni in knownMines) {
                        need -= 1
                    } else if (!revealed[ni] && ni !in knownSafe) {
                        unknown += ni
                    }
                }
                if (unknown.isNotEmpty()) {
                    unknown.sort()
                    result += Constraint(need, unknown.toIntArray())
                } else if (need != 0) {
                    result += Constraint(need, IntArray(0))
                }
            }
        }
        return result
    }

    private fun splitComponents(constraints: List<Constraint>): List<List<Constraint>> {
        val varToCons = HashMap<Int, MutableList<Int>>()
        constraints.forEachIndexed { ci, con ->
            for (v in con.vars) {
                varToCons.getOrPut(v) { mutableListOf() } += ci
            }
        }
        val visited = BooleanArray(constraints.size)
        val components = mutableListOf<List<Constraint>>()
        val queue = ArrayDeque<Int>()
        for (i in constraints.indices) {
            if (visited[i]) continue
            visited[i] = true
            queue.add(i)
            val comp = mutableListOf<Constraint>()
            while (queue.isNotEmpty()) {
                val ci = queue.removeFirst()
                comp += constraints[ci]
                for (v in constraints[ci].vars) {
                    for (nextCi in varToCons[v].orEmpty()) {
                        if (!visited[nextCi]) {
                            visited[nextCi] = true
                            queue.add(nextCi)
                        }
                    }
                }
            }
            components += comp
        }
        return components
    }

    private fun isSubset(small: IntArray, large: IntArray): Boolean {
        var i = 0
        var j = 0
        while (i < small.size && j < large.size) {
            when {
                small[i] == large[j] -> {
                    i += 1
                    j += 1
                }
                small[i] > large[j] -> j += 1
                else -> return false
            }
        }
        return i == small.size
    }

    private fun difference(large: IntArray, small: IntArray): IntArray {
        val out = ArrayList<Int>(large.size - small.size)
        var i = 0
        var j = 0
        while (i < large.size) {
            if (j < small.size && large[i] == small[j]) {
                i += 1
                j += 1
            } else {
                out += large[i]
                i += 1
            }
        }
        return out.toIntArray()
    }
}
