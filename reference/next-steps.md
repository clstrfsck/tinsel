# Next steps for the native backend

Written 2026-11-11 at the end of phase 4 (`native-plan.md`, section 12),
revised the same day after its last round of fixes, on 2026-11-12
after a round of profiling and the radix tree (items 1 and 2), and on
2026-11-13 after `where` constants as locals and faster comparisons of
small values (items 3 and 4), found by converting AoC 2017, and on
2026-11-14 after profiling two slow 2016 solutions (item 5), and on
2026-11-20 after measuring what allocation costs (item 8, and "Not
candidates"), and on 2026-11-21 with a first library idea ("Library
ideas, for after December"), and on 2026-11-22 with four error message
ideas ("Error message ideas, for after December"), a second library
idea (`xs.insert`) and more slow IR interpreter cases ("Known loose
ends"). Native code is
the default for `tinsel run` and `tinsel test`. This note records where
things stand and what could come next, so that another round (if there
is one) can start from it.

## Where things stand

Best of two, wall clock, release builds, Apple M3 Max, real inputs with
`--no-examples`, both engines measured together. "Plan baseline" is the
tree-walker when the plan was written (`native-plan.md`, section 1);
Racket is from the same table.

| Solution | Plan baseline | Tree-walker | Native | vs tree-walker | Racket |
|---|---|---|---|---|---|
| 2019 day 25 | 2.51 s | 1.65 s | 0.36 s | 4.6× | 0.76 s |
| 2024 day 6 | 1.67 s | 1.15 s | 0.35 s | 3.3× | 0.53 s |
| 2018 day 24 | 5.72 s | 4.33 s | 1.42 s | 3.0× | 1.91 s |
| 2020 day 23 | 10.18 s | 7.18 s | 1.08 s | 6.6× | 3.46 s |
| 2020 day 15 | 8.53 s | 6.31 s | 1.16 s | 5.4× | 3.65 s |
| 2023 day 23 | 3.32 s | 2.72 s | 1.07 s | 2.5× | 1.57 s |
| 2018 day 9 | 3.51 s | 2.63 s | 0.45 s | 5.8× | 1.69 s |
| 2021 day 23 | 3.51 s | 3.05 s | 1.05 s | 2.9× | 1.84 s |
| 2018 day 11 | 3.44 s | 3.29 s | 0.55 s | 6.0× | 1.93 s |
| 2019 day 18 | 2.86 s | 2.61 s | 1.47 s | 1.8× | 1.76 s |
| 2022 day 23 | 5.33 s | 3.98 s | 2.14 s | 1.9× | 3.60 s |
| 2024 day 22 | 2.96 s | 1.72 s | 0.71 s | 2.4× | 2.31 s |
| 2018 day 14 | 8.79 s | 6.92 s | 1.29 s | 5.4× | 9.67 s |
| 2018 day 15 | 10.24 s | 5.70 s | 3.97 s | 1.4× | 11.70 s |
| 2022 day 20 | 3.03 s | 1.96 s | 1.41 s | 1.4× | 4.74 s |

The table was measured again on 2026-11-13, with the same method as
`TIMINGS.md`.

Against the goals in `native-plan.md` section 1:

- **Faster than the tree-walker on every solution:** yes, on the 187
  solutions of 2018 to 2025 in `TIMINGS.md` apart from 10–20 ms of
  compiling on the quickest. 2022 day 20, level until 2026-11-13 (its
  time is mostly list slicing in the shared runtime), is now 1.41 s
  natively against 1.96 s. Of the 2017 solutions added that day, day 14
  is level (0.50 s on both), for the same reason: its knot hashes are
  list reversals and joins in the runtime. So is 2016 day 16 (0.29 s
  against 0.27 s on 2026-11-14), whose time is string replacements and
  counts.
- **Faster than Racket on every solution:** yes, on all 15.
- **Median speed-up of at least 3×:** 3.0× against today's tree-walker,
  met since the `where` change of 2026-11-13 (2.9× before), and 4.2×
  against the plan's. The tree-walker shares every runtime improvement,
  so runtime work doesn't move this ratio; compiler work, such as item
  3, does.
- **All of `tests/` passing natively, with the same results and errors:**
  yes, with the leak check on in debug builds.

Over the whole corpus, native code takes 35.46 s against 86.56 s on the
tree-walker (2.44×); on 2026-11-12 it was 39.03 s against 85.63 s, and
at the end of phase 4 44.52 s against 92.50 s.

## Where the time goes now

From the profiles taken during phase 4, updated with those of
2026-11-12:

- **Compiled code itself: 1–4%** of the mid-range solutions.
- **Ordered maps and sets:** before the radix tree, about 45% of 2019
  day 25 (Intcode memory reads), about a third of 2018 day 24 (`gs[x]`,
  half of it the loop-invariant `gs[a]`), and about a third of 2018
  day 15 and a quarter of 2022 day 23 (`in` against sets of positions
  inside search functions). Sets and maps of ints and positions now use
  the radix tree; those keyed by strings or longer tuples still walk a
  B-tree.
- **Allocation, copying and freeing:** a fifth to a third everywhere:
  tuples, argument vectors for library calls, lists. Measured on
  2026-11-20, little of this is the allocator itself. A small allocation
  and its free cost about 5 ns in mimalloc (a one-item `Vec` built and
  dropped, 50 million times, against 0.7 ns for an inline array), and
  the slow solutions make tens of millions of them (2018 day 15: 104
  million; 2019 day 18: 37 million): about 0.2 s and 0.09 s of their
  run times. The rest is making and destroying values: reference
  counts, drop glue, copying items. That is only saved by not making the
  values (items 10 and 13), not by allocating them differently.
  Where the allocations come from (sampled stack traces in the
  allocator): argument vectors for library calls (`rt_builtin`; half of
  2019 day 18's), closures (three allocations each: captures, the
  closure, its heap object; most of 2022 day 23's), comprehension
  accumulators and their final lists (`rt_acc`, `rt_done`), and library
  code that builds a `Vec` only to make a tuple of it (`pairs`, `zip`).
- **Hashing and comparing search states:** about a third of 2019 day 18
  (`dijkstra`'s table of states); half of its time is the solution's own
  `next` function.
- **List slicing:** most of 2022 day 20.
- **`where` records:** before 2026-11-13, a function with a `where` block
  made a record on every call and forced each constant through the
  runtime: over half of 2020 day 23, and about a third of 2017 day 25.
  About two thirds of the corpus's `where` blocks are now plain locals
  (item 3); the rest keep their records (below).

## Candidates, in order of expected value

### 1. Profile the solutions with the smallest speed-up: done

Done 2026-11-12 for 2018 day 15, 2022 day 23, 2019 day 18 and 2024
day 22. It found two cheap, general fixes:

- **Comparing positions:** two packed `(x, y)` pairs compare as one
  integer comparison (`Word::pair_order`) inline in `Value::cmp`, rather
  than an out-of-line call that decodes both words. 2018 day 15 13%
  faster.
- **`counts` and `tally`:** totals are kept in a hash table and sorted
  into the map once, rather than a lookup, a key check and an insert in
  the persistent map per item. 2024 day 22 31% faster.

The rest of 2018 day 15 and 2022 day 23 was B-tree lookups, which led to
item 2. 2019 day 18 had no cheap fix.

Profiling the slowest remaining solutions is still the cheapest way to
find the next fix: as of 2026-11-13, 2018 day 15 (3.97 s), 2022 day 23
(2.14 s), 2019 day 18 (1.47 s), 2018 day 24 (1.42 s) and 2022 day 20
(1.41 s). Converting a new year of puzzles is another: 2017 found items
3 and 4, and 2016 item 5.

### 2. An ordered radix trie for int and position keys (runtime): done

Done 2026-11-12. Sets and maps are now `ValueSet`/`ValueMap`
(`src/value/coll.rs`): a 16-way radix tree with compressed paths
(`src/value/radix.rs`) while every key is a fixnum, or every key a packed
pair, and `imbl` otherwise. Keys map to `u64`s that sort as the values do
(the sign bit flipped; for pairs, `Word::pair_order`). Leaves sit inline
in their parent's slots and keep the key's `Value`, so walks lend `&Value`
as `imbl` does.

A binary Patricia tree (as in Haskell's `IntMap`) was tried first: lookups
only 1.6–1.8× faster than `imbl`, since a lookup follows about 15 pointers
for 20,000 keys. The 16-way tree needs about 4: lookups 4.2–4.4× faster,
persistent inserts 1.9–2.3×, in-place builds 2.3–3.4×, walks level.

Whole solutions, release, native, best of two, against the build just
before it: the corpus 41.55 s → 39.24 s (−5.6%); 2020 day 11 −44%, 2021 day 25 −34%, 2019 day 25 −28%,
2024 day 20 −28%, 2023 day 16 −22%, 2018 day 15 −18%, 2022 day 23 −12%;
nothing slower.

### 3. `where` constants as plain locals (compiler): done

Done 2026-11-13. Each `where` block was lowered to a record: a cell per
constant, filled on first use by a thunk that captures the record. That
is what laziness needs in general, but it costs an allocation, a call
through the runtime and a state check per use, on every call: about 80
ns a call, which in 2017 day 25 (12 million calls) was a third of its
time.

`src/ir/wheres.rs`, a pass after lowering, turns a record into plain
locals when that can't be told apart: each constant is computed by
inlining its thunk at its first use, and later uses read the result. It
applies when nothing but the function and the cells' own thunks use the
record (no `where` function or lambda captures it), the cells don't
force each other in a cycle, and each cell has a use that comes before
all its others on every path and can't run twice for the same record
(not inside a loop that doesn't make a new one; missing that made 2022
day 23 take 82 s in the first version). A force inside another cell's
thunk counts as a use where that thunk is inlined, so cells are handled
before the cells they use. Laziness is kept exactly: a constant that
isn't reached still isn't computed, and errors come from the same
constant, at the same point.

A count over the corpus before starting: 190 `where` records, of which
75 qualified counting only direct uses and 121 (64%) with uses inside
other constants; 57 are captured by a function or lambda, and the rest
have a constant first used in separate branches. Tests:
`tests/features/where_constants.tin` (12 checks on all engines) and a
`dbg`-based test that a constant is computed once, even in a loop.

- **Gain:** the native total 38.60 s → 35.46 s with item 4 (−8%); 2020
  day 23 −55% (2.39 s → 1.08 s), 2018 day 14 −28%, 2024 day 22 −24%, 2022
  day 20 −21%; nothing slower.
- **Still open:** records captured by a `where` function or lambda, and
  constants first used in separate branches (a local per branch would
  work, computing it at most once on each path).

### 4. Fast comparisons of small values (runtime): done

Done 2026-11-13. A map keyed by `(state, 0)`, with a char in the tuple,
missed the fast path for pairs of small ints, and each comparison went
through the general one twice (for the tuple, then the char): about a
third of 2017 day 25. Now `none`, bools, small ints and chars compare by
a (type, value) key read from the word's bits, also as tuple elements.
A unit test checks the order against the general one on 576 pairs of
mixed values. 0.8% over the corpus, 3–5% for solutions with many tuple
keys, 9% for 2017 day 25.

The same profile pointed at the radix tree's `remove`, about 3.5 times
the cost of `insert` there. Three changes (scanning for a node's last
child only where one can be left, skipping the lookup before a removal,
and keeping one-child nodes to avoid freeing and rebuilding them as day
25 toggles cells) made no measurable difference and were reverted.

### 5. Faster `in xs.indices`, string constants and interpolation: done

Done 2026-11-14, from profiling 2016 day 5 (MD5 hashes of `"{door}{i}"`)
and day 25 (an assembunny interpreter), which took 3.44 s and 2.45 s
natively. Four fixes:

- **`x in xs.indices`:** an interpreter's `pc not in program.indices`
  built a range on every step only to test it: half of day 25. `simplify`
  now fuses a call to `indices` with an `in` or `not in` right after it,
  when nothing else uses the range, into `Op::InIndices`: a bounds check
  for a list or tuple, and the library's `indices` and `in` themselves
  otherwise, so results and errors are unchanged. IR only; the
  tree-walker still builds the range.
- **Matching against a string constant:** `EqConst` with a heap constant
  (as in `("cpy", x, y) => ...`) fell back to the IR interpreter through
  `rt_op`, 43 million times in day 25. It is now a direct call, `rt_eq`.
- **String interpolation:** each value was rendered into a string of its
  own and copied; `Value::write_display` appends it, with small ints
  written without `fmt`. Both engines.
- **`md5`'s hex digits:** `format!("{:x}")` on the digest took more time
  than the hashing (40% of day 5); the digits are now written directly.

Day 25 1.22 s (−50%), day 5 about 2.1 s (−35%), and 2016 day 12, another
assembunny program, 0.47 s → 0.06 s; nothing slower. Tests: `in indices`
and `not in indices` in `tests/features/collections.tin` (including two
errors), and interpolation of edge values in `basics.tin`.

Left over: day 5 is now 40% the MD5 compression itself (the crate's) and
about a quarter the lazy `map` and `filter` (each item passes through the
tree-walker's iterator, which calls the compiled lambdas); day 25 still
compares opcode strings (about a fifth). Its solution now stops at the
first wrong output, and proves alternation by finding a repeated state.
Day 14 hashes each index 2,017 times: `md5(s, times: n)` (added
2026-11-14) does those rounds without a string or a call per round, which
took it from 7.68 s to 5.50 s; what is left is nearly all MD5 itself.

### 6. Loop-invariant hoisting (compiler)

CSE removes repeats within one pass of a loop body, but not work that is
the same on every pass, such as `gs[a]` in 2018 day 24's `choose`.
Hoisting can raise an error from a loop that runs no times, so it needs
either a proof that the body runs or the value cached on the first pass.

- **Expected gain:** mainly 2018 day 24; small elsewhere.

### 7. A per-call-site cache of compiled targets (compiler)

A call through a function value looks up the closure's compiled code in
the runtime every time (`rt_tail_target`). An inline cache of the last
closure and its code would skip that.

- **Expected gain:** a few percent on closure-heavy code.

### 8. Library calls without a heap-allocated argument vector (runtime): tried, slower

Every library call that has no direct entry builds a `Vec` for its
arguments. On 2026-11-20, `Args.pos` became an `ArgVec`: up to four
arguments inline (the unused slots `none`), else a `Vec`, dereferencing
to a slice, so most of the library's 173 uses of `args.pos` were
unchanged and the change took about 15 edits. Built straight from
compiled code's argument words (`Words` given a `size_hint`), with its
methods inlined, it was **2–10% slower** on the five solutions that make
the most library calls (2019 day 18: 1.354 s to 1.398 s; 2017 day 25:
1.772 s to 1.942 s). The 18 million vectors of 2019 day 18 cost about
0.09 s at 5 ns each, and dropping the four-slot array on every call,
moving the larger `Args` and the extra branches in `push` and `deref`
cost more than that. Reverted.

- **If tried again:** only with something that avoids dropping unused
  slots and passes the arguments by reference, such as a slice of
  compiled code's own argument words. That changes the signature of
  every library function, and the most it could save is about 5 ns a
  call.

### 9. Small lists without the final copy (runtime)

A comprehension's result is accumulated in a growable vector and then
copied into a small list's single allocation. Adopting the vector as it
is would change how lists are stored.

- **Expected gain:** a few percent on comprehension-heavy code, at most:
  it saves one allocation (about 5 ns) and one copy per comprehension.
  Item 8 suggests measuring a prototype before committing to it.

### 10. Local type inference (compiler; the plan's original first item)

Knowing a variable is always an int would drop tag checks, reference
counting and error checks around it.

- **Expected gain:** 20–40% on int-heavy loops, which are already 3–6×
  faster than the tree-walker, so it barely moves the median.
- **Cost:** the largest of these.

### 11. Lazy library calls into compiled code (runtime, then compiler)

Over a generator or an infinite range, `map`, `filter`, `scan` and the
rest build a lazy generator, and each element passes through the
tree-walker's iterator, which calls the compiled lambda through four
layers (`ValIter::next`, `Interp::call`, `call_named`,
`ir::interp::call_value`) before reaching native code. Compiled loops
(`Op::Loopable`) only cover finite collections. Found in 2016 day 5,
`(0..).map(i => md5(...)).filter(...)`, where it is about a quarter of
the time (most of the rest is MD5 itself).

- **First step:** a direct path from the iterator to a closure that is
  already compiled, skipping the general dispatch. Nothing changes in
  what runs or in which order, so it is low risk.
- **Further:** compiling a chain over an infinite range that ends in
  `first`, `take`, `take_while`, `any` or `all` as one native loop. Its
  elements, errors and single-pass rules would have to match the
  tree-walker exactly, which is most of the work.
- **Done for `fold` over a generator expression** (2026-11-14):
  `(e for x in xs).fold(init, f)` is lowered as one loop over the
  comprehension that calls `f` directly, when `f` is a function (otherwise
  the library call, as before). On 10 million steps natively it went from
  1.12 s to 0.16 s (with an int accumulator, 1.02 s to 0.10 s), level
  with `fold` over a range. Found in 2015 day 6's first version.
- **Expected gain:** small over the corpus: on 2026-11-14 only 13 calls
  in the 237 solutions (before 2015 was added) start from an infinite
  range, plus a few chains on `iterate`, and nearly all are cheap. About
  1 s of 2016 day 5's 7.3 s (some 40 ns for each of 25 million elements).
  Worth doing once a profile shows it more widely.

### 12. The right of `and` and `or` as a tail position (language, all engines)

SPEC 8.1 counts only the whole body of a clause and the branches of `if`
and `match` as tail positions. So `v == bit and f(...)` is not a tail
call: a recursive function written that way is memoized, hashing its
arguments on every call, and its recursion uses stack. Found in 2016 day
25, where `alternates` carries a growing set of seen states: the memo
warning fired, and the fix was rewriting it as
`if v == bit then f(...) else false`. The two forms read as the same
thing, so the difference is easy to trip over.

- **The catch:** `and` and `or` check that their right operand is a
  bool (`true and 5` is an error), and a plain tail call would skip
  that check. The check is idempotent, so a chain of tail calls needs
  only one: the trampoline (and the compiled tail-call loop) can carry a
  "must be a bool" flag, with the span of the `and` or `or` that set it,
  and check the final result once. The space stays constant. Which span
  the error reports, and what its trace shows, must be settled and be
  the same on all three engines.
- **What changes:** the SPEC 8.1 definition of a tail call (wording to
  agree with the user); the call-graph classification in the resolver,
  so these functions become loops and stop being memoized; tail calls in
  the tree-walker, the IR lowering and native code; and tests for the
  memoization change, deep recursion through `and`/`or`, and the bool
  check on a tail call's result.
- **Risk:** a function that is recursive only through `and`/`or` and
  really does repeat its arguments loses its memo, and could get much
  slower. It would need `@memo`. Before deciding, find the corpus's
  recursive functions that are memoized only because of an `and`/`or`
  call, and time them both ways.
- **Expected gain:** not speed in general, but fewer surprises: no
  hidden hashing in search-style recursion, and constant stack for loops
  written with `and`/`or`.
- **Surveyed 2026-11-14, and parked:** with the right of `and`/`or` as a
  tail position, the memo decision changed for no function in any of the
  262 solutions. The trap is real for new code (2016 day 25 met it), but
  the size limit on memo keys (SPEC 8.1, added the same day after the
  same survey) now takes away its cost: a growing state passed through
  `and` is no longer hashed. What remains is stack depth.

### 13. Fewer intermediate values (compiler)

What 2026-11-20 found the "allocation" share to be (item 8): making and
destroying values, not the allocator. The values compiled code makes
only to take apart again needn't exist.

**How many there are** (measured 2026-11-20 by recording when each heap
object was made and freed, in all 262 solutions): 199 million values die
at age 0 or 1, that is, before more than one other heap object is made,
counting every comprehension accumulator. By kind: lists 83 million,
tuples 53 million, accumulators 32 million, closures 31 million.

**What each costs** (3 million calls, native, per call, against plain
arithmetic at 4.0 ns):

| Intermediate | Extra |
|---|---|
| A 3-tuple, built and read with `.0`, `.1`, `.2` | 18 ns |
| The same tuple through `(a, b, c) = ...` in a `where` block | 36 ns (rebuilt; see 13a) |
| A closure capturing a variable, against one that doesn't | 24 ns |
| `[i, i + 1, i + 2, i + 3].sum` | 69 ns |
| `[x + i for x in 0..<4].sum` | 125 ns |

At those costs, the upper bound over the corpus is about 6–7 s of 59 s
(10–12%), and 10–25% on the solutions that make the most (2019 day 12,
2017 days 24 and 25, 2020 day 23, 2015 day 15, 2022 day 23). Most of it
needs large changes; what is realistic is about 5–10% in all.

#### 13a. No tuple rebuilt after a `where` destructuring: done

A destructuring `where` constant, `(a, b, c) = rhs`, compiled to: take
the items of `rhs`, build a new tuple of them (what the constant's thunk
returns), and take the items of that again. When `wheres` inlines the
thunk as a local, the new tuple reaches its items through a block
parameter, so `simplify`'s removal of tuples only taken apart didn't see
it. `simplify` now first replaces the parameters of a block entered by a
single `jump` with that jump's arguments (2026-11-20).

- **Result:** 2017 day 25 from 1.764 s to 1.536 s (13% faster); 2019
  days 19, 21 and 25 about 5% faster. Over the corpus, 58.85 s to
  58.63 s (0.4%): the pattern is in 106 of the 262 files (230 places),
  but mostly in constants computed once, and only a few solutions
  destructure inside their hot functions. 2017 day 13 measured 4% slower,
  but its hot lambda compiles exactly as before (only `part1`'s thunk
  changed), so that is the binary's layout, not this change.

#### 13b. Comprehensions fused into what consumes them

A comprehension whose list is only summed, counted, folded or given to
`min` or `max` could be the loop that does that, with no accumulator and
no list (item 11 is the lazy form of this).

- **Expected gain:** up to about 2–3 s over the corpus (32 million
  comprehensions at about 100 ns), perhaps half that in practice, since
  the loop still does the work per item.
- **Cost:** medium to large.

#### 13c. Library calls with a literal lambda compiled as loops

`filter`, `map`, `any`, `all`, `count` and `min_by` given a literal
lambda could be compiled as a loop in the caller: no closure, and no call
through the runtime per item (about 12 ns each). This is where 2018 day
15 and 2022 day 23 make their closures.

- **Expected gain:** about 0.7 s over the corpus for the closures, plus
  the per-item calls; more if the lists these calls return (as in
  `nbrs4(p).filter(...)`) then needn't be made either.
- **Cost:** large; it overlaps item 11.

## Not candidates

- **Hashed maps and sets with sorted views** (branch `hash-proto`):
  about 4% across the corpus, with some programs up to 2× slower.
- **Compiling `bfs` and the other searches as loops:** their own
  bookkeeping is a few percent; the time is in the user's `next`
  function.
- **A priority-queue type:** the corpus barely uses sets as priority
  queues, and the searches already have their own.
- **Smaller heap objects** (2026-11-20): every `Rc<Heap>` is 136 bytes,
  because a `where` record (104 bytes) is stored inline; the next largest
  variant, a map, is 48. Boxing the record took objects to 80 bytes.
  Over the corpus: 58.93 s against 59.08 s, no change, and 2020 day 19
  went from 0.152 s to 0.216 s, since it makes a record on nearly every
  call and each now costs a second allocation. mimalloc's cost per
  allocation hardly depends on its size.
- **Tuples from compiled code without a temporary `Vec`** (`rt_tuple`
  building `Tup::Two` and `Tup::Three` directly, 2026-11-20): 0.8% over
  the corpus, within the noise.

## Parallelism, an experiment for after December

### Automatic parallel evaluation (added 2026-12-04)

Tinsel is pure and its values are immutable, so any two independent
evaluations may run in either order with the same result (SPEC 8). That
makes parallelism semantically free; the obstacles are all in the
implementation and in one observable ordering rule.

- **The blocker is `Rc`.** Values are `Rc<Heap>` (`src/value/word.rs`),
  17 `use std::rc::Rc` in `src/` and no `Arc` at all, and `imbl`'s
  `OrdMap`/`OrdSet` are the single-threaded flavour. Nothing can cross a
  thread until those become `Arc`, and atomic refcounting then slows
  down every program, including the single-threaded majority.
  **Measure that penalty first, on the benchmark set, as a go/no-go,**
  the way closure compilation was parked at 1.07x (branch `closure-eval`).
  If it costs more than a few percent it probably sinks the idea.
- **Memo tables are shared mutable state:** `Memo` (`src/eval.rs`),
  `memo_table` (`src/ir/interp.rs`), reached from both the IR
  interpreter and the native runtime (`src/native/rt.rs`). Since
  memoization never changes a result (SPEC 8.1), repeating work is
  safe, so per-thread tables with no sharing are the simplest correct
  answer; a concurrent map is the alternative.
- **It must hold on all three engines** (CLAUDE.md). Cranelift-compiled
  code calling a runtime that assumes one thread is the fiddliest part.
- **One spec rule is in the way.** SPEC 9.2 promises that a lazy chain
  calls its functions element by element, "so `dbg` output comes in that
  order, and a chain that fails for two elements reports the first
  failure in that order". Parallel evaluation breaks both halves. Either
  exclude chains containing `dbg` from parallelism, or change that
  wording; a decision for the user, not an implementation detail.
- **Where it would pay, in increasing difficulty:**
  - **The `example` checks, and the parts in `run`.** Already
    independent, no language semantics involved, and no `Arc` needed if
    each check gets its own evaluator. `tests/support/parallel.rs`
    already exists for the harness (`tests/run_tin_parallel.rs`). In a
    `day` program the parts share constants (SPEC 2.7), so only the
    examples are trivially independent.
  - **`map` over a materialised collection,** the best in-language
    candidate: `input.lines.map(solve)` (2026 day 4), one `bfs` per
    node (EC 2024 quest 18).
  - **General auto-parallelism:** needs a cost model Tinsel can't
    easily have, since it cannot know what one element will cost. A
    size threshold is the usual compromise, and it will sometimes lose.
- **Expected gain: narrow.** Nearly every solution is already well
  under a second natively, and the slow ones (EC quest 5 at 3.6 s,
  quest 7 at 2.6 s) are tail-recursive loops, which are inherently
  sequential, not parallel maps. The `Arc` cost would be paid
  everywhere, the gain earned in a few places.

## Library ideas, for after December

Not native-backend work, but recorded here so the next round can find
them. Each needs a spec entry proposed first, and a measurement against
the hand-written code it would replace.

### `grid(w, h, fill)`, a grid of one repeated cell (added 2026-12-07)

- **Asked for by:** another Tinsel user, who wanted
  `g = grid(xsize, ysize, fill)` to make a w-by-h grid with every cell
  set to `fill`.
- **Why it comes up:** puzzles that build a grid from scratch and then
  write into it (`g.set`), rather than parsing one from the input, have
  no blank-grid constructor.  Today you fake it by making text and
  calling `.grid`, e.g. `("#".repeat(w) ++ "\n").repeat(h).grid` or
  `[".".repeat(w) for _ in 0..<h].join("\n").grid`.  Both work but read
  as string tricks, not "a w-by-h grid of this cell".
- **What:** `grid(w, h, fill)` returning a `grid` of width `w` and
  height `h` with every cell `fill`.  The existing constructors are
  `s.grid` and `s.grid(f)` (SPEC 9.3), which build from text; this is
  the from-dimensions form, next to them.  Natural questions for the
  spec wording: whether `fill` may be any value or only a `char` (the
  text constructors give char grids; `s.grid(f)` allows any cell, so any
  value is consistent), and whether `w` or `h` of 0 is allowed (an empty
  grid) or an error.
- **Gain:** small but broad.  Unlike the other library ideas here it is
  not tied to one puzzle; it is a missing obvious constructor, so the
  bar is "is the idiom awkward enough", not "has a second puzzle wanted
  it".  The current `.repeat.grid` idiom is awkward enough to be worth
  replacing, and the function is tiny.
- **Before adding:** propose the SPEC 9.3 wording (the `fill`-type and
  zero-size questions above), and a `docs/library.md` entry with
  examples; measure nothing, since it replaces a known idiom rather than
  competing with one.

### Kruskal-style `joins(nodes, edges)` (added 2026-11-21)

- **What:** a library function in SPEC 9.7, next to `components`. Given
  the nodes and an ordered sequence of `(a, b)` edges, it lazily yields
  the edges that join two separate groups (Kruskal's accepted edges).
  Inside, a mutable union-find with path compression, which programs
  never see, so values stay pure.
- **Why not a union-find type:** that would be a new SPEC 4 type, with
  equality, hashing, ordering and a display form that three engines
  must agree on, and its fast path (path compression) mutates, which
  works against persistent values. Puzzles that mix connectivity
  questions into other logic are rare, and `bfs` and `components`
  usually serve them better.
- **Motivation:** two hand-written versions in the corpus:
  - AoC 2025 day 8: union-find as a fold over two persistent maps,
    about 15 lines;
  - Everybody Codes 2024 quest 17: Prim's algorithm, about 8 lines.
- **Uses:**
  - A spanning tree's size: `stars.len + joins(stars, by_dist).map(dist).sum`.
  - The last link that makes one group (2025 day 8 part 2):
    `joins(boxes.indices, edges).last`.
  - A distance limit (quest 17 part 3): pass only the short edges, or
    use `take_while` on the edge sequence.
  - Groups after the first n candidate pairs, rejected pairs included
    (2025 day 8 part 1), stay a `components` job.
- **A union-find puzzle that `joins` doesn't cover (added 2026-12-09):**
  AoC 2026 day 9 part 2 (the single loop). Its no-early-loop rule asks,
  between rounds of deductions, whether an undecided edge's two tiles
  are already in one chain. A solution that keeps a union-find that
  grows with each connection answers that in constant time. Ours
  rebuilds `components` each round (about 30 rounds over 19,020 tiles;
  part 2 takes 0.87 s native). `joins` yields accepted edges from one
  sequence and can't answer "same group?" between rounds, and a pure
  function that rebuilds the groups each round is no better than
  `components`. The gain would be speed, not lines, and it would need
  the union-find value type set aside above. Weigh it when settling
  the design.
- **Open questions:**
  - **Name:** `joins` (the result), `kruskal` (the algorithm, like
    `bfs` and `dijkstra`) or `spanning` (the outcome).
  - **Weights:** pairs only, with sorting and weights left to the
    caller (preferred: "connect in this order" puzzles have no
    weights), or `(a, b, w)` triples as well.
  - **`nodes`:** whether it is required. It is needed when isolated
    nodes count, as in "until everything is one group".
- **Gain:** about 10 lines in each of two puzzles out of nearly 300;
  both hand-written versions worked first time. Small, so only after
  December.

### `xs.insert(i, x)`, in place when the list is unshared (added 2026-11-22)

- **Seen in:** Everybody Codes 2024 quest 5 part 2: four columns of about
  99 dancers, and each of 1,564,772 rounds removes the front of one column
  and inserts it in the middle of the next. Tinsel takes 3.6 s native
  (7.6 s tree-walker, 6.0 s IR); an idiomatic Python version with
  `pop(0)` and `insert` takes 1.3 s for both parts. Moving dancers is
  2.7 s of Tinsel's time, about 1.7 µs a round; the shouted number and
  the count map are the rest.
- **Why it's slow:** the insert is written `line[..<at] ++ [c] ++
  line[at..]`, and `line` is still held by `cols`, so it is shared, takes
  the persistent tree form (`src/list.rs`), and each round pays a tree
  split and two joins, plus `drop(1)` on the other column. Python's
  `insert` on a 99-element list is a memmove of under a kilobyte.
  Writing the join as `line[..<at] ++ ([c] ++ line[at..])` made no
  difference.
- **What:** a library `xs.insert(i, x)` (and perhaps `xs.remove_at(i)`),
  with the same result as the slices, covered by SPEC 4.1's "Updates in
  place": a `Vec::insert` when nothing else refers to the list, O(log n)
  on the tree form otherwise. It needs a spec entry in SPEC 9 and the
  usual errors (an index out of range).
- **The hard part:** the function alone isn't enough. In
  `cols.set(j, cols[j].insert(at, c))`, the column is still referred to
  by `cols` while `insert` runs, so it is never unshared. Getting the
  in-place path needs the compiler to see that the old `cols` is dead
  and move the column out of it first (take, update, put back), which
  goes beyond today's last-use fast path for a local. Find out first
  whether that analysis is feasible in the IR, and measure a prototype
  on this quest before writing the spec entry.
- **Gain:** uncertain. Inserting into the middle of a long list each
  step is uncommon in puzzles, and 3.6 s is acceptable; the payoff is
  only if the move-out analysis also helps other nested updates (a list
  of lists or a map of lists changed at one element each step).

### `solve` reporting the determined variables (added 2026-12-07)

- **Seen in:** AoC 2026 day 7 part 2.  The whole document is one linear
  system: 820 equations over 926 names, because 185 names are defined
  twice and each pair is a second equation.  The wanted value, `X`, is
  referenced once and never defined, so following references cannot
  reach it; only elimination can.
- **Why `solve` can't be used today:** the system is underdetermined
  (rank 820 of 926 names), so `solve` returns `none`.  But in the
  reduced form **618 of the 926 variables are uniquely determined**,
  `X` among them, and `X`'s pivot row has zero coefficients on every
  free variable.  `solve` computes all of that and then throws it away:
  the `rank < n` early return (`src/builtins/numbers.rs`, in the
  Gauss-Jordan pass) is the only obstacle.  Measured: `solve` reduces
  the full 820x926 matrix and returns `none` in 0.28 s, and building
  that dense matrix in Tinsel costs 0.04 s, so neither the elimination
  nor the representation is the problem.
- **What:** a named argument that asks for the determined variables
  instead of all-or-nothing, e.g.
  `solve(rows, rhs, partial: true)` returning a map from column index
  to value, omitting the free ones (and omitting, or refusing, a
  determined variable whose value is not an integer).  Day 7 part 2
  would become a few lines reading `X`'s column out of that map,
  replacing 24 lines of hand-written fraction-free elimination with
  pivot selection.
- **Why this shape:** it is a *report more* change, not a new algorithm
  or a new type.  The default stays exactly as it is, so the seven
  existing `solve` callers in the corpus are unaffected, and `solve`
  already accepts more equations than unknowns
  (`solve([[1,0],[0,1],[1,1]], [2,3,5]) == [2,3]` in
  tests/features/maths.tin), so this only relaxes the underdetermined
  case.  Keeping the matrix-of-ints interface means no opinion about how
  the caller names variables.
- **Gain:** one puzzle so far, which is the same bar `convolve` and
  `joins` are held to.  The difference is cost: this is a small
  relaxation of an existing builtin rather than a new primitive, so it
  is cheap and low risk.  Hold for a second puzzle, but prefer it over
  the other two if one arrives.
- **Not fixed by this:** the dense representation.  820x926 is 760k
  cells, fine here, but a much larger system would want sparse input.
  Leave that until something needs it.  Also worth saying plainly: this
  would not have saved the day-7 solve.  The real work was noticing that
  the duplicate definitions make the document a linear system; no
  library change substitutes for that.

### `convolve(xs, ys)`, an exact integer convolution (added 2026-12-04)

- **Seen in:** AoC 2026 day 4 (the shortest repeat length that fits a
  barcode with `?` wildcards). The accepted solution scans candidate
  lengths and gives up at the first conflict, which is O(n x answer):
  0.04 s native on the real input, where almost every wrong length
  fails within a few colours. An O(n log n) method exists: a length `p`
  fails exactly when two different known colours lie a multiple of `p`
  apart, so one correlation gives every bad distance at once, and each
  length then checks its multiples (a harmonic sum).
- **What:** a native `convolve(xs, ys)` on lists of ints, in SPEC 9.5,
  returning the exact `xs.len + ys.len - 1` sums. Inside, an iterative
  number-theoretic transform (prime 998244353, root 3) in `i64`
  arithmetic; where a result could exceed that prime, several primes
  recombined with the existing `crt`. No new type, no floats (SPEC 1,
  Q3), and the result is exact because Tinsel's ints are arbitrary
  precision.
- **A `.tin` library can already do it, slowly:** a recursive NTT in
  plain Tinsel does the real n = 20000 part 2 in 2.0 s native, and
  beats the scan on adversarial input (n = 8000: 0.20 s against
  2.20 s). The twiddle factors must come from a running product
  (`scan`), not `w ** j`, or every butterfly pays a bigint
  exponentiation and the transform never finishes. So this is a speed
  question, not a capability gap: a native builtin would be about
  10-20 ms (an iterative NTT in pure Python does the same work in
  1.8 s), but 2 s already meets SPEC 1's "finishes in seconds".
- **Gain:** none on this puzzle. The scan wins on the real input
  (0.04 s against the transform's 2.0 s), because AoC inputs don't
  defeat the early exit. The transform only wins when the sole conflict
  sits at the end, as in `"r" * (n - 1) ++ "g"`, where the scan becomes
  quadratic.
- **Hold until:** a second puzzle whose real input defeats the O(n^2)
  method, as `find_all` is being held. Day 4 2026 is the first
  candidate and does not qualify on its own; nothing else in nearly 300
  solutions has wanted a convolution. If one does, weigh a shared
  `ntt.tin` (no spec or engine work, 2 s) against a native builtin
  (10-20 ms) before writing the spec entry.

## CLI behaviour ideas, for after December

### `run` warns when a part disagrees with its `answers` block (added 2026-12-06)

- **Seen in:** AoC 2026 day 6, golfing the already-solved code.  An edit
  made `part1` return 1314 while the `answers` block held 1313, and
  `tinsel run` printed `part1: 1314` with no complaint.  `run` checks
  `example` blocks but not `answers` (SPEC 2.4/2.7), so a wrong answer
  slips through when the correct one is sitting in the same file.  The
  right tool for a solved problem is `tinsel test`, but `run` is the
  habit, so the mismatch was silent.
- **What:** when `run` computes a `partN` for which the `answers` block
  defines a value, and the two differ, print a one-line note on stderr,
  e.g. `note: answers block expects part1 = 1313`.  A **note, not a
  failure**: `run` must still produce and print the answer and still
  exit successfully, because its primary use is getting the answer
  before one is known, when the block is empty.  It fires only when an
  answer is recorded and the input file exists (the same condition under
  which `test` checks `answers`, SPEC 2.4).
- **Why not fail:** failing would break `run` as the "give me the
  answer" tool the moment an answer is recorded, and would differ from
  its behaviour on an unsolved part.  The split stays: `run` computes,
  `test` checks.  The note just turns a silent footgun into a visible
  one.
- **Needs:** SPEC 2.7 wording for the note (and a mention in 2.4), plus
  a CLI test pinning it.  It touches the runner, so `just check` rather
  than the single-file shortcut.

## Error message ideas, for after December

Changes to messages only, with no change to what programs mean, except
the last entry, which turns a useless program into a compile error and
so needs a spec change. Like the "keyword used as a name" message (added
2026-11-21 after Everybody Codes quest 19), each should come with a test
that pins the new wording.

### A hint when a method is passed as a function (added 2026-11-22)

- **Seen in:** Everybody Codes 2024 quest 12, where `"ABC".map(g.find)`
  failed with "`find` takes 2 arguments, but was given 1". With UFCS
  (SPEC 5.2), `g.find` with no parentheses is the call `find(g)`, not a
  reference to the method; the fix is `g.find(_)` (SPEC 5.4). The message
  is accurate but doesn't point to the fix.
- **What:** when a call written in method form without parentheses,
  `x.name`, gets too few arguments, add a hint such as "to pass `find`
  as a function, write `g.find(_)`". Other arity errors stay as they are.
- **To find out first:** where the arity error is raised (the resolver,
  for library functions whose arity is known, or at run time), and
  whether the call's syntax (method form, no parentheses) is still known
  there or needs recording in the AST.
- **All three engines** must give the same message, since the harness
  compares `test_error` output with the tree-walker's.
- **Test:** beside `a_keyword_used_as_a_name_is_named_as_a_keyword` in
  `tests/tools.rs`, with a case that must keep the plain message (a
  method call with parentheses and too few arguments).
- **Gain:** small, but it comes up whenever a solution passes a method to
  `map` or `filter`, and the change is low risk.

### A hint when a program's definition hides a library name (added 2026-11-22)

- **Seen in:** Everybody Codes 2024 quest 10. Part 3 added a top-level
  `blocks(g)` (a wall's block corners), which hid the library's
  `text.blocks` that part 2's `samples` already called. Part 2's example
  then failed with "`height` expects a grid, found str", inside the new
  function, with nothing pointing at the clash; renaming it to `corners`
  fixed it. Hiding is deliberate (SPEC 9, "As with any library name, a
  program's own definition ... hides these") and solutions rely on it
  (`next`, `step`, `power`), so it stays legal and unflagged.
- **What:** when a runtime error's stack trace passes through a call that
  resolved to a program's own definition whose name is also a library
  function, add a hint such as "`blocks` here is the definition at line
  76, which hides the library's `blocks`". Only errors get the hint, so
  deliberate hiding that works is never mentioned.
- **To find out first:** whether the trace frames keep enough to tell a
  user function from a library one and to find its definition's line (the
  resolver knows; the IR and native frames may only keep a name), and
  whether to limit the hint to method-form calls (`text.blocks`), which is
  how a library name is usually reached by accident.
- **All three engines** must give the same message and trace.
- **Test:** in `tests/tools.rs`, a program that defines `blocks(g)` and
  calls `"a\n\nb".blocks`, expecting the hint; and one where a hiding
  definition is used correctly and a different error occurs elsewhere,
  expecting no hint.
- **A lighter alternative:** the VS Code extension could underline a
  top-level definition that hides a library function which the same file
  also calls in method form. It works before anything runs, but it would
  also flag files that hide a name on purpose and call their own version
  that way.
- **Gain:** small and rare, but when it happens the error is reported at
  the wrong place, possibly far from the new definition.

### A hint when a `_` makes a smaller lambda than intended (added 2026-11-22)

- **Seen in:** two Everybody Codes 2024 quests.
  - Quest 17: `groups.map(size(list(_)))` failed with "`len` expects a
    collection, found function".
  - Quest 7: `ps.keys.sort_by(essence(ps[_], segments), desc: true)`
    failed with the same message, inside `essence`.

  Both times the intent was a lambda over the whole call
  (`k => essence(ps[k], segments)`), but SPEC 5.4 makes `_` cover only
  the argument it is in (unless that argument is `_` alone), so the
  calls became `size(x => list(x))` and `essence(x => ps[x], segments)`.
  The rule is right, since passing `ps[_]` as a function is sometimes
  what's wanted, so it can't be a compile error. But the error appears
  inside the called function, away from the `_`, and says nothing about
  it.
- **What:** when a runtime error reports a function where it expected
  something else, and that function was made from a `_` placeholder, add
  a hint at the `_`'s place, such as: "the `_` in `ps[_]` (line 31)
  made `ps[_]` the function; for a function of the whole call, write
  `k => essence(ps[k], segments)`". Other "found function" errors stay
  as they are.
- **To find out first:** whether a placeholder lambda's value records
  that it came from `_` and keeps the span of the argument it covers, on
  all three engines (the native lambda may keep only a code pointer and
  a span), and which errors say "found function" (`len`, arithmetic,
  comparisons, indexing).
- **All three engines** must give the same message and trace.
- **Test:** in `tests/tools.rs`, the quest 7 shape expecting the hint,
  and a "found function" error from an ordinary `x => ...` lambda
  expecting none.
- **Gain:** small, but it has come up twice in 18 quests, and each time
  the error pointed at the wrong function.

### A compile error for a leading-dot lambda used as an operand (added 2026-11-22)

- **Seen in:** Everybody Codes 2024 quest 6, where
  `groups.first(.len == 1)` failed at run time with "expected a function
  to call, found a bool". SPEC 5.4 documents why: a leading-dot lambda
  covers only its postfix chain, so `.len == 1` compares a function with
  `1`, which is `false` (equality across types), and `first` then tries
  to call `false`. The fix is `_.len == 1`. The spec warns about this,
  but the error appears away from the cause and doesn't mention the dot.
- **What:** a compile error when a leading-dot lambda is an operand of a
  binary operator (`==`, `!=`, `<` and the other comparisons, arithmetic,
  `and`, `or`, `in`, `++`), such as "`.len == 1` compares a function with
  1; for a predicate, write `_.len == 1`". The suggested fix replaces the
  leading `.` with `_.`.
- **Unlike the other ideas here, this changes the spec:** a program that
  compiles today becomes an error, so it needs the user's agreement and
  new wording for SPEC 5.4's paragraph, for example: "`.len == 2` is a
  compile error: the lambda covers only the chain, so it would compare a
  function with `2`. For a predicate, write `_.len == 2`." No useful
  program is lost: comparing a function with a value is always `false`,
  and ordering or arithmetic on a function is already a runtime error.
- **To find out first:** whether any `.tin` file in `tests/` uses a
  leading-dot lambda as an operand on purpose (none expected), and
  whether a parenthesised `(.len) == 1` should be exempt (probably not:
  it is just as useless).
- **Engines:** the check is in the front end (parser or resolver), so all
  three engines report the same error with no engine work.
- **Test:** a `test_error` in `tests/features/` for `xs.first(.len == 1)`
  pinning the message, and checks that `xs.map(.len)` and
  `xs.filter(_.len == 1)` still compile.
- **Gain:** small but certain: it turns a confusing runtime error far from
  the cause into a compile error on the line that has the mistake, with
  the fix in the message. Cheap and low risk.

## Known loose ends

- Leak reporting on the tree-walker has a known exception (a lambda
  escaping a frame whose `where` constants refer back to it), shown only
  with `TIN_LEAKS=1`.
- The IR interpreter is slow on some programs (3.4 s on 2019 day 25,
  against 1.9 s on the tree-walker); it exists to check the compiler,
  not for speed. More cases where it is slower than the tree-walker,
  from `tinsel test` on the whole file (added 2026-11-22):
  - AoC 2025 day 9: 3.6 s against 0.9 s (4×); comprehensions and `any`
    over a list of edges for each of many pairs.
  - Everybody Codes 2024 quest 7: 17.5 s against 10.5 s (1.7×); part 3
    runs 35 million `scan` steps with a two-argument lambda calling a
    small function.
  - Everybody Codes 2024 quest 9: 1.06 s against 0.84 s (1.25×);
    memoized recursion about 273,000 calls deep.

  For contrast, quest 5 is faster on the IR interpreter (6.0 s against
  7.6 s), with list slicing and joining doing most of the work. The slow
  cases all spend their time in calls to small functions or lambdas, so
  the IR interpreter's call path is the first place to look. Worth a
  profile only if the IR interpreter's speed starts to matter, for
  example if `just check` gets slow.
