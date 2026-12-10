# Choosing the right tool

Lessons about picking algorithms for AoC puzzles, drawn from the solutions in `aoc-implementation/`. How to write the code elegantly is in `ELEGANCE.md`. New lessons are added as puzzles teach them.

## Check a technique's precondition before reaching for it

Every standard technique only works when the problem has a certain shape. Before using one, ask whether this puzzle has that shape:

| Technique | Works only when | Where it didn't hold |
|---|---|---|
| `memo fun` | the same call happens more than once | 2023 d12 part 1: every call got a different string, so the cache never hit. (held) 2025 d7 part 2: beams merge on the same cells, so ~3·10¹³ timelines come from a few thousand calls. 2021 d12 part 2: 96,528 cave paths, but at most about 700 `(cave, visited small caves, second visit used)` states (11 caves × 32 sets of the 5 small caves × 2), so `memo` took it from 1.25 s to 6 ms |
| memoizing a result | the subproblems don't loop back on themselves | 2023 d16: beams cycle, and merged sets cost as much as walking |
| Dijkstra's visited set | a node is everything that decides the next moves | 2023 d17: the position alone wasn't enough |
| A* | the estimate is close to the real cost and never above it | 2023 d17: the estimate was too low to prune, so it ran slower |
| cycle detection | the state repeats, and the whole state is what you compare | (held) 2023 d14: the whole grid repeats after 126 cycles |

When the precondition fails, the technique either gives wrong answers (d17's visited set) or only adds code (d12's `memo`, d17's A*).

## A node is everything that decides what happens next

In a graph search, two arrivals are the same node only if every future move is the same from both. In 2023 d17 the allowed moves depend on the direction and on the steps already taken in it, so a node is (position, direction, steps), not the position. Get this wrong and Dijkstra gives wrong answers (pruning by position) or runs slowly (re-expanding states it has already handled).

## Prune ties only when one best path is enough

A search that remembers the best cost per state (`mins`) must decide what to do with a second arrival at the *same* cost. Ask whether you need one best path or every one of them:

- **One is enough:** prune ties (`mins[state] <= cost: continue`). 2024 d16 part 2 used `<` and re-expanded every tie: 1.07 s, against 140 ms with `<=` (the best tiles came from `mins` afterwards, not from the search).
- **All are needed:** let ties through (`mins[state] < cost: continue`). In 2024 d21 every shortest path on a keypad costs a different number of presses one robot further up, so the search has to try them all. `<=` kept only the first path to each key and every example came out a few presses too long (68 expected, 70 got).

The same `<`/`<=` is right in one puzzle and wrong in the next, so choose it from the question, not from the last puzzle where it worked. With all paths kept, d21's cost depends only on `(from, to, level)`, and those calls repeat across codes and levels: part 2's 25 robots take 13 ms with `memo fun`.

## When it's slow, ask whether the growth or the constant is the problem

- **The growth is the problem** (exponential, like trying both values for every `?` in 2023 d12): no faster machine helps; the algorithm has to change.
- **The constant is the problem** (a linear walk done many times, like 2023 d14's tilts or d16's 440 beams): the algorithm is fine; it's the interpreter's speed. The compiler will fix it, so don't make the code worse for it.

Estimate the work before optimizing: number of states × work per state. 2023 d17 has about 240,000 states; at ~1 µs per statement in the reference interpreter, 2–3 s is simply that cost.

Then measure each step separately, because the obvious suspect isn't always the slow one. In 2025 d8 part 2 the 500,000 pairs of 1,000 boxes looked like the cost, but building them took 1 s of 6.8 s. The rest went to checking "is everything connected?" with `circuits.to_set().len()` after each of 8,479 connections. Keeping a count of circuits, minus one per real merge, brought it to 1.35 s.

Inside a slow loop, count what it skips and why. In 2024 d9 part 2 (moving whole files into the leftmost gap that fits), the scan for a gap skipped 24.3 million gaps that were already full and only 1.3 million that were too small. Gaps fill from the left and only ever shrink, so a gap too small for a size stays too small for it. One starting index per file size (sizes are 0–9), moved forward only when that size is looked up, means the scans pass each gap at most once per size: 22 s became 93 ms. Before that, keeping files and gaps in two separate lists, instead of inserting a split gap into one list, had removed both the insertions and an index bug (45 s and a wrong answer).

## Generate the candidates instead of filtering them all

When most of a range fails one cheap rule, build only the values that pass it, and keep the full definition as the filter. In 2019 d4 only about 3,000 of the 541,000 numbers have digits that never go down; a recursion where each digit starts from the previous one builds just those, and the run went from 1.29 s to 24 ms. Keep the full check (`meets`, written like the puzzle text) even though the generator already enforces part of it: the examples then test the rules directly, the repeated check is cheap on the few candidates, and the answer stays right as long as the generator never *misses* a valid value. Producing extra candidates would only cost time. In 2025 d2 the ranges hold 1.4 million IDs, but an invalid ID is one short part repeated, so building it from the part (`part * pow(10, d) + part`, repeated) went from 12 s to 4 ms. Start the part at the range's own first digits, not at the smallest part of that length, or the loop still walks through thousands of candidates below the range. A Set drops IDs that come from two part lengths (`222222` is `2` six times and `222` twice). The candidates can also come from the data instead of the list: in 2024 d19 a towel that fits at the start of a design has to equal one of its first `max_len` (8) prefixes, so `design[0..i] in towels` with a Set checks 8 strings instead of asking all ~450 towels `starts_with` (280 ms to 22 ms). Filtering the list first (towels no longer than the design) made it twice as slow: the filter removed almost nothing, and still ran once per towel.

## Greedy is right when the first choice outweighs everything after it

To build the largest number from digits picked in order (2025 d3: 12 batteries out of 100), the first digit matters more than all later ones together, so take the largest digit you can, digit by digit, without searching. "Can" means it leaves enough digits after it for the rest (`start..len - left`), and among equal digits take the earliest, which leaves the most choice for later. A stable sort gives the earliest for free: `(start..end).to_sorted(by = batteries[it], desc = true).first()`. Part 1 (2 digits) is the same idea; writing the two picks out by hand reads fine there.

## When a change only affects its neighbors, recheck only the neighbors

Repeating "scan everything, apply every change, scan again" until nothing changes costs a full scan per round. In 2025 d4 part 2, removing a roll can only make its 8 neighbors removable, so keep a stack of positions to check: start with every position, and after each removal push its neighbors. The order doesn't change the result, because a removal only ever lowers other rolls' counts: anything removable stays removable until it's removed. That went from 1.6 s (rounds) to 233 ms. If a change could also make cells *stop* qualifying, the order would matter, and rounds would be the safe choice.

## Overlapping ranges: sort by start, count only what's past the furthest end

To measure the union of ranges that overlap (2025 d5 part 2: about 3.4·10¹⁴ IDs, far too many for a Set), sort the ranges by their start and keep `last`, the highest value counted so far. Each range adds only its part above `last` (`max(from, last + 1)..=to`, possibly nothing), then `last = max(last, to)`. Sorting is what makes this work: a later range can't start before an earlier one, so nothing below `last` is ever left uncounted. Merging the ranges first (an inner loop that grows `to` while the next range starts inside it) gives the same answer, but needs two loops and a skip for ranges already merged.

## Split by parity, then halve

When presses add up and you want the fewest (2025 d10 part 2: buttons raise counters, reach every target exactly), look at the target's parity first. A button pressed twice adds an even amount, so the odd counters fix which buttons are pressed an odd number of times: a subset, as in part 1 where presses toggle. Press that subset once, and every remainder is even, so the rest is the same problem for `(target - adds) / 2`, with each press counting twice: `k + 2 · solve(half)`. Several subsets can match a parity, and the smallest isn't always best (in 36 of 177 machines a bigger one won), so try all of them; `memo` pays off because different subsets reach the same halves. Group the subsets by their parity once per machine (a `Map` from mask to subsets), so a call only looks up its own. It replaced Gaussian elimination plus a search over the free buttons, and runs in 1.4 s. A sentinel like `-1` for "impossible" must be checked before it enters `k + 2 · …`, where it turns into a small, valid-looking count.

## Parse nested input with one call per value

Nested input (2022 d13 packets like `[1,[2,[3]]]`) parses most simply with a recursive function where each call reads exactly one value: a whole number, or a list whose loop calls the function once per element and stops at `]`. Pass the position as `inout` (`fun parse(packet: string, inout at: int) -> Data`), so each call moves it forward itself; returning `(value, position)` pairs makes every caller unpack and reassign. Check for `]` before reading an element, or `[]` gets parsed as a list holding an empty list. In d13, a loop condition `i < packet.len()` hid exactly that bug, and the tests still passed. Compared with a character loop that keeps a stack of open lists and a buffer for the digits, it's shorter, handles `[]` without a special case, and ran faster (34 ms vs 47 ms).

## Search one digit at a time when the output is built digit by digit

In 2024 d17 part 2, each loop of the program shifts A right by 3 and prints one number, so the output has one number per base-8 digit of A, and the last number sees only the top digit. Instead of trying every A, fix A's digits from the top: for each new digit try `0..8` and keep the ones whose output matches the end of the program. A digit that matches can still lead to a dead end, because the higher bits leak into later outputs, so it's a search with backtracking (a recursion), not a greedy pick; trying the digits in increasing order makes the first complete A the lowest. Check each candidate before recursing on it, not on entry, so the starting call needs no special case, and compare whole lists (`run(candidate) != program[pos - 1..]`), which also catches a wrong length.

## Make the equations linear, then solve the small unknowns first

2023 d24 part 2 (a rock that hits 300 hailstones) looks like it needs a solver: each hailstone adds its own collision time, and the time multiplies the rock's unknown velocity. Remove the time within one hailstone (multiply its x equation by the y factor and the other way round, without dividing, so a matching speed can't break it), and the products of two unknowns left over (`X·VY`, `Y·VX`) are the same for every hailstone, so subtracting two hailstones' equations cancels them. That leaves linear equations, one per pair. Before solving, estimate the sizes: Cramer's determinant for an unknown replaces its column with the right-hand side (here positions × velocities, about 10¹⁷). Replacing a column of small numbers (velocity differences) with it overflowed even 128 bits for X and Y; replacing a column of big ones fit for VX and VY. So solve the velocities first, then put them back and solve X, Y and Z as 2×2 systems with small numbers. Fraction-free Gaussian elimination keeps intermediate values the same size as Cramer's, so it doesn't change what fits. Check that every division is exact: a remainder means bad hailstones or a mistake.

## Double the coordinates to give the gaps between cells their own positions

When something lives between cells (a gap between pipes, a fence between plots, a boundary a ray must not touch), double every coordinate: cells land on even positions, and the gaps between them on odd ones, so they get their own positions to store, search or compare.

- **2023 d10 part 2:** the enclosed tiles can be reached by squeezing between two pipes. In a doubled grid, the loop's tiles sit at `2 * pos`, the connection between two tiles at `2 * pos + dir`, and a flood fill from the edge walks through the gaps without any special rule.
- **2024 d12 part 2:** a fence on top of a cell and a fence under the cell above it lie on the same grid line, but they face opposite ways, and only fences facing the same way join into one side. Storing a top fence at `2 * pos` and a bottom fence at `2 * pos + Down` puts them on different rows (10 and 9 for the line between rows 4 and 5), so sorting and counting the breaks no longer merges them. Without it, the example where two `B` regions touch at a corner gave 312 instead of 368.
- **2025 d9 part 2:** a ray cast from an odd position in the doubled grid can never land exactly on the boundary.

The doubled position needs a comment: `2 * pos + Down` doesn't say why the `+ Down` is there.

## Don't simulate what you can compute

- **Huge repetition counts** (2023 d14, a billion cycles): find where the state repeats and jump ahead with `%`. Save each step's answer as you go, so you don't have to replay the cycles to reach it.
- **Expanding the input** (2023 d11, a million times wider): don't build the bigger grid; compute each position's offset (the empty rows and columns before it).
- **Area of a dug-out loop** (2023 d18): don't dig into a grid and flood-fill; the shoelace formula on the corner points gives the area, and Pick's theorem adds the trench itself: `area + perimeter / 2 + 1`. The `+ 1` is the loop's full turn: a closed loop has 4 more outer corners than inner ones, each adding an extra quarter square. With distances in the hundreds of thousands (part 2), it's the only way.
- **Line of sight on a grid** (2019 d10): don't walk from one point toward another looking for blockers. Two points hide each other exactly when they lie in the same direction, and the direction is the offset divided by its `gcd`. "How many are visible" is the number of distinct directions: `.map(direction(pos, it)).to_set().len()`, exact with integers, no floats or angles. Walking is right when you need what's *on* the path, not just whether it's clear: in part 2, the rotation that hits an asteroid is the number of asteroids between it and the station, counted over `1..gcd` steps. The whole firing order is then one sort by `(rotation, angle)`, with no simulated laser and no state.
- **Sorting by angle without floats** (2019 d10 part 2): a quadrant offset plus `y / (x + y)` within the quadrant grows with the angle, so it works as an integer sort key. But integer division rounds, and two directions can get the same key: with `mask = rows * cols`, the 3,072 directions of a 36×36 grid got only 2,700 keys. Two different fractions with denominators up to `D` differ by at least `1 / D²`, so scaling by `D²` (`pow(rows + cols, 2)`) keeps every key distinct.
- **Counting paths that must pass given points** (2025 d11 part 2, ~5·10¹⁴ paths): don't walk the paths. `memo fun count_paths(from, to)` counts each segment once, and paths through `fft` then `dac` are `paths(svr, fft) · paths(fft, dac) · paths(dac, out)`, since each path splits at those points in exactly one way. In a graph without cycles at most one order of the points has paths, so adding both orders replaces checking the input for which one comes first.
- **Counting a range that has a boundary** (2023 d6): when the condition holds on one interval, binary search for its edge instead of testing every value.
- **The first moment something becomes impossible** (2024 d18 part 2, the first falling byte that cuts off the exit): when an answer can only go from yes to no and never back (a blocked exit stays blocked), binary search on the time instead of simulating every step. That's about 12 searches for 3,450 bytes. Searching again after every byte took 52 s; searching again only when a byte landed on the current path took 100 searches, 2.8 s; the binary search took 99 ms, and each search only has to answer yes or no, so it's part 1's search with no path to rebuild. Name the invariant the loop keeps ("a path with the first `open` bytes, none with the first `blocked`"), since that's what makes it correct.

## Check whether the input is nicer than the puzzle promises

Sometimes the general problem is hard but the actual input has extra structure. In 2023 d8 each start runs in a clean cycle, so the answer is the `lcm` of the cycle lengths, which the puzzle text never promises. Look at the input (print the cycle lengths, the first few states) before writing the general solution. Then check the shortcut's own precondition on what you printed: in 2023 d20, `rx` is fed by one Conjunction whose inputs each send a high pulse on a regular cycle, and `lcm` is right only because each input's first high pulse comes exactly at its period (no offset). Write that assumption in a comment next to the `lcm`. In 2025 d12 the general problem (packing irregular shapes) is very hard, but every region in the input either fits all its presents as plain 3×3 squares (521 regions) or has fewer cells than the presents themselves (479), with none in between, so an area check gives the answer. Check both sides of such a claim: the shortcut code tests only one of them.

The extra structure can make a heuristic safe, or it can make the exact search cheap, and it's worth knowing which one you rely on. 2024 d23 part 2 asks for the biggest set of computers all connected to each other (the maximum clique, NP-hard in general). Growing a set greedily from each computer, adding every neighbor connected to all members so far, fails on a network where each member's first neighbor is an outsider (`x-a x-b y-c y-d` plus the 4-clique `a b c d` gives `c,d,y`). In the input every one of the 520 computers has exactly 13 neighbors, so a member of the 13-computer answer has one outsider, which only blocks if it comes early in that member's list. Greedy then wins from at least one start, in 32 ms. Count the degrees before trusting it, and say so in a comment. The same count shows the other way: with only 13 neighbors per computer, an exact search over each computer's neighbors also stays small (exponential in the degree, not in the network's size).

## Beware an input that passes by luck

A wrong algorithm can still give the right answer on your input. In 2023 d10 part 1, the search followed one-sided pipe connections and wandered into about 3,300 cells off the loop. The answer was right only because none of those branches got farther than the loop's farthest point. The puzzle's noisy example caught it. In 2023 d17 part 2, letting the crucible stop at the end before its minimum straight run still gave the right input answer, because the cheapest arrival there happened to be legal; the puzzle's second example (47 instead of 71) caught it. Run every example in the puzzle text, not just the clean one. In 2023 d19 part 2, a rule whose value lies outside the current range would produce a piece with a negative size and grow the other piece past the range's ends; the input never contains such a rule, so the answer is right anyway. In 2023 d20 part 2, recording the press number on *every* high pulse overwrote a period with a later multiple whenever an input fired twice before the others had fired once; the input passed only because its periods are close together, and recording only the first hit fixed it. Relying on that is fine once you know it (see the section above); the danger is relying on it without knowing. In 2025 d9 part 2, "no loop edge passes through the rectangle's inside" means the rectangle is entirely inside the loop *or entirely outside it*; the example's notch from (2,1) to (7,3) passes and is outside. Telling the two apart needs one ray cast from a point that can't lie on the boundary (double every coordinate, then use odd ones). The input skips it safely because the loop is round except for one narrow cut, and an outside rectangle can only sit where the loop bends inward: the largest such rectangle (168 million) is a ninth of the answer (1.45 billion). Write that down next to the code. In 2021 d12, checking `n in path` on a path stored as a comma-joined string matched substrings (`ta` inside `start`); the input passed because none of its cave names fits inside another.

## A total that adds up doesn't prove the parts are right

A control sum, like checking that all the pieces of a split add up to the whole (2023 d19: every accepted and rejected range together is `pow(4000, 4)`), catches pieces that overlap or go missing. It can't catch a mistake that moves weight from one piece to another: a split one off moves values between the two sides, and the total stays the same. Test the pieces themselves on a small case you can count by hand.

## Let a memoized search decide one piece of input per call

When a `memo fun` places things along the input, the state decides which checks you have to write by hand. 2023 d12's first working version used `rec(group, start)`, "this group starts exactly here": the cells between groups belonged to no call, so it needed a `break` loop for the gap after each group, the same loop again before the first group, an `.all(… != '#')` after the last, and a check on the cell before each group. With `count(group, pos)`, "the ways to place the remaining groups from this cell on", each call decides one cell: leave it empty (only if it isn't `#`) or start the next group there. Every gap check falls out of the structure, the end of the row counts 1 only when all groups are placed, and each call does two things instead of looping over every later start (part 2: 1.26 s → 768 ms).

## Trace a position back instead of building the string

When a sequence is built by copying its own earlier parts, the letter at a huge position can be found without building anything: work out which step wrote it, and which earlier position that step copied it from, then repeat until you land in the seed. In 2026 d8 part 2 (position 10¹⁴), step `n` appends `n` letters copied from position `n` onwards, so a position near `n²/2` comes from one near `2n`. Each jump takes roughly a square root of the position, which means the seed is about 6 jumps away. The step that wrote a position is found by binary search on "the length after `n` steps", with no `sqrt` needed. The 16 letters take 4 ms; building the string would need 10¹⁴ letters.

## Deduce the smallest fact, and turn global rules into local ones

In a puzzle solved by deduction, record the smallest fact you can know, not just the finished answer for a cell. In 2026 d9 part 2 (repair every damaged trace so they all form one loop), deciding whole tiles got stuck with about 2,000 tiles undecided: a tile that can only be `|` or `J` certainly connects up, but a tile-by-tile solver has nowhere to write that down. Deciding each connection between two neighbors (connected, not connected, unknown) passes that fact on to the neighbor.

The "single loop" condition looks like something you check at the end, but it also gives a local rule: never connect the two ends of the same segment unless it's the last connection. Keeping a map from each open end to its segment's other end makes that a single lookup, and a join updates only the four ends involved (both joined tiles and both far ends). All four can now be decided differently, so all four go back on the stack; forgetting the far ends left 51 tiles undecided. With that rule, deduction alone decides every tile on the input, no search needed. Without it, the same code gives part 1's answer.

## Push every input through at once, as ranges with counts

To ask "which inputs give this output?" of a program with branches, run all inputs forward together instead of undoing the program from the output. In 2026 d11 part 2, each line either shifts the accumulator (`acc + X`) or mirrors it (`X - acc`), but only if a condition holds. Going backwards from `2026`, one value can have two predecessors (ran or skipped), and after 60 of the 154 lines a probe was holding 3.3 million values. Going forward, a range stays a range: a condition cuts it at `Y`, and only one part gets shifted or mirrored. Shifting and mirroring never send two numbers to the same place, so within a piece every result has exactly one origin, and the answer is how many pieces contain `2026`.

The pieces still pile up (millions by line 76), because many of them are identical. Keep a `Map` from `(from, to)` to how many pieces landed there: at most 119 entries, and part 2 takes 25 ms. The starting range doesn't need `int::Min`/`int::Max`: the constants add up to 2.7·10¹⁴, so a start beyond ±10¹⁵ can never come back to 2026, and nothing overflows.
