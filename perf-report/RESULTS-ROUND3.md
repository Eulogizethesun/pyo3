# Round 3 结果（候选判定与洁净收口）

> 状态：p0–p3 完成。5 个候选（R2-03/04/05/09/10）全部 REJECT，本轮**无接受项**；洁净收口是同源空对照（全表 18 点几何平均 +0.89%，无 ≥5% 改善点）。

- 方案：`PLAN3.md`；入口：`PROMPT3.md`
- 基线：`P3_BASE = 2aed844b`（p0）；每轮 A/B 的 base 为当轮 patch 前的 HEAD
- 测量口径：`workflow/bench.sh`（每次 1 轮，重复 3 次追加同一文件）、`workflow/compare.py`、3 轮中位数
- 判定门槛：目标点改善 ≥5%，同 bench 文件独立对照点 ±3%；亚 5% 视为噪声
- 原始数据保留在本地 `workflow/ab3/`（不提交）

## 0. 背景与目标

- 起点：第二轮（`perf-report/RESULTS-ROUND2.md`）接受了 R2-01、R2-02，其余候选保留在 `perf-report/CANDIDATES-ROUND2.md`。本轮只判定剩余清单中的 5 个实现型候选：R2-03、R2-04、R2-05、R2-09、R2-10；已完成负结果（`call_method` vectorcall、伪不朽等）不重做。
- 完成定义：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` 通过；本文件含「背景 / 逐候选 A/B / 洁净收口最终表 / 接受与拒绝结论 / 适用面 / 复现」；`workflow/campaign-done3` 存在且 `workflow\gate3.cmd` 退出 0。
- 执行协议（`PLAN3.md`）：一轮一个候选，顺序 R2-03 → R2-04 → R2-05 → R2-09 → R2-10；每个候选做「最小实现 → 定向/全量测试 → 与 HEAD 三轮 A/B」；接受门槛为目标点中位数改善 ≥5% 且同 bench 文件独立对照点在 ±3% 内，亚 5 ns 或 <5% 视为噪声；不达标立即 `git checkout --` 回退并记录负结果。
- 本轮结果：5/5 候选全部 REJECT（1 个回归、3 个低于门槛、1 个回归且带安全修复），源码无净改动——`git diff --stat 2aed844b HEAD -- src/ pyo3-ffi/ pyo3-benches/` 为空；洁净收口因此是一次**空对照**，用于量化构建布局本底。
- 约束遵守：全程仅本地 commit，未 push、未改 remote、未访问 GitHub、未开 MR；未改 `PLAN3.md`、`PROMPT3.md`、`perf-report/PERF_REPORT.md`、`METHODOLOGY.md`、`NEXT_OPTIMIZATIONS.md`、`RESULTS-ROUND2.md`、`CANDIDATES-ROUND2.md`，只新增本文件；所有 cargo 命令带 `--offline`，bench 一律经 `workflow/bench.sh`。

## 候选判定

### R2-03 `PySet::new` 预分配构造 —— REJECT（回归）

- **目标点**：`set_new`（`bench_set`，100k 元素，元素为预建的 `Py<PyAny>`）
- **实现**：`src/types/set.rs:try_new_from_iter` 在 `size_hint()` 精确（`upper == Some(lower)`）时，先 `PyList_New(lower)` + `PyList_SET_ITEM` 收集全部转换结果，再一次 `PySet_New(list)`；hint 非精确时保留原 `PySet_Add` 逐个插入路径。新增 `test_set_new_unhashable_error` 对账 TypeError 文案（`unhashable type: 'list'`）。
- **测试**：实现态 `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 879 passed, 0 failed（878 + 新增 1 个）。之后已回退，当前树测试数回到 878。
- **A/B 命令**：
  - base：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-R2-03.txt 1` ×3
  - opt：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-R2-03.txt 1` ×3
  - 对比：`python workflow/compare.py workflow/ab3/base-R2-03.txt workflow/ab3/opt-R2-03.txt`
- **中位数（ns/iter，3/3）**：

| bench 点 | base | opt | delta |
|---|---:|---:|---:|
| `set_new`（目标） | 2463038 | 2899572 | **+17.7%** |
| `iter_set`（同文件对照） | 1300168 | 1278861 | −1.6% |

  同文件对照点在 ±3% 内，其余点位均 ≤±3%（`drop_many_objects_multiple_threads` +3.0%、`iter_list` +1.5%、`decimal_via_extract` +1.5%，其余 ≤±1.6%），可排除构建布局漂移；目标点回归是补丁本身造成的。
- **判定**：REJECT。目标点不但未达 ≥5% 改善，反而回归 17.7%，已 `git checkout -- src/types/set.rs` 回退。
- **负结果分析（测量为准，原因为推测）**：`PySet_New(list)` 路径相对原逐元素 `PySet_Add` 多了三笔开销：(1) 一次 10 万元素的 `PyList` 分配（calloc）+ 释放；(2) benchmark 传入 `&Py<PyAny>`，`IntoPyObject` 输出是 `Borrowed`，写入 list 需 `into_ptr`（incref），list 析构再 decref，即 10 万次引用计数增减，而原路径 `PySet_Add` 直接借用指针；(3) `PySet_New` 内部对 list 再遍历一遍。CPython 的 set 预分配收益不足以抵消上述成本。
- **适用面**：该方案对「元素转换开销高、集合规模中等」的场景理论上仍可能有利，但本组基准（整数、借用对象）不成立；不纳入。

### R2-04 attach 入口合并「读计数 + 自增」 —— REJECT（低于门槛 + 机制未触发）

- **目标点**：`drop_many_objects_multiple_threads`（`bench_py`，5 线程各 drop 200 个 `Py`，主线程忙等）
- **实现**：`src/internal/state.rs:87-106` 的 `try_attach` 在同一 `ATTACH_COUNT.try_with` 闭包内完成「读计数 → `current > 0` 时 `c.set(current + 1)`」，命中后直接返回 `AttachGuard::Assumed`（仍调用 `drop_deferred_references`）；不再经 `assume()` → `increment_attach_count()` 的第二次 TLS 访问。`Ok(Err(-1))` 仍返回 `ForbiddenDuringTraverse`，计数 0/`Err(AccessError)` 仍落到冷路径；`increment_attach_count`、`decrement_attach_count`、`assume()` 本身未改。
- **测试**：实现态 `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → **878 passed, 0 failed**（与 p0 同数，无新增测试）。之后已 `git checkout -- src/internal/state.rs` 回退，当前树为纯净源码。
- **A/B 命令**：
  - base：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-R2-04.txt 1` ×3
  - opt：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-R2-04.txt 1` ×3（首测）；重测写入 `opt-R2-04b.txt` ×3
  - 同目录对照：回退源码后 `bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/ctl-R2-04-pristine-optdir.txt 1` ×3
  - 对比：`python workflow/compare.py workflow/ab3/base-R2-04.txt workflow/ab3/opt-R2-04b.txt`；`... ctl-R2-04-pristine-optdir.txt opt-R2-04b.txt`
- **中位数（ns/iter，3/3）**：

| 对比 | 目标点 base | 目标点 opt | delta |
|---|---:|---:|---:|
| 协议 A/B：`target-lr-base` vs `target-lr-opt`（首测） | 7948 | 8126 | +2.2% |
| 协议 A/B：`target-lr-base` vs `target-lr-opt`（重测） | 7948 | 7537 | **−5.2%** |
| 同目录对照：纯净 vs 补丁（均在 `target-lr-opt`） | 7927 | 7537 | **−4.9%** |

  原始采样：base 7382/7948/8351（跨度 13%）；补丁同一二进制两次 3 轮中位 8126 与 7537（**同一产物两次测得差 7.2%**，首测第 2 轮出现 11912 ns 外部干扰离群）；纯净对照 7688/8164/7927。目标点自报误差 ±655~1514 ns，与效应量同阶。
- **判定**：REJECT。理由三条：
  1. 同目录对照仅 −4.9%，未达 ≥5% 门槛；协议 A/B 的 −5.2% 与同一二进制两次测得的 7.2% 摆动无法区分。
  2. `bench_py` 在固定点位中只有 `drop_many_objects_multiple_threads` 一个点，缺同 bench 文件独立对照；按 CANDIDATES 的「全表漂移」强约束，本轮无关点位漂移远超口径：`list_get_item_unchecked` −13.3%、`tuple_nth` +11.4%、`tuple_nth_back` +16.7%、`iter_set` −6.0%、`list_get_item` −6.1%（同目录对照同样出现），属补丁引起的构建布局效应，非目标点收益。
  3. 机制上该快路在目标 bench 中不被触发：`Python::attach` 的 guard 每次调用结束即析构（`src/marker.rs:414-415`），忙等循环每轮计数都是 0，走 `do_attach_unchecked` 冷路径；`current > 0` 的合并分支不执行，测得的位移只能来自代码布局。
- **适用面**：该改动只在「同一线程嵌套 attach」场景省一次 TLS 读写（亚 µs 级、单次调用不可测），本 campaign 无对应 bench 点位；不纳入。

### R2-05 引用池去 `OnceLock` + `pending_count` 独立 cache line —— REJECT（低于门槛）

- **目标点**：`drop_many_objects_multiple_threads`（`bench_py`，5 线程各 drop 200 个 `Py`，主线程忙等 attach）
- **实现**：
  1. `src/internal/state.rs` 的 `static POOL: OnceLock<ReferencePool>` 改为 `static POOL: ReferencePool`（`ReferencePool::new` 已是 `const fn`），`get_pool()` 直接返回 `&POOL`；`drop_deferred_references` 不再有 `POOL.get()` 的 `OnceLock` 状态读取与分支。
  2. `pending_count` 从 `ReferencePool` 结构体中提出，改为独立的 `#[repr(align(64))] struct PendingCount(AtomicUsize)` 静态量，使其独占一条 cache line，不再与池 `Mutex` 的状态字共线；所有 `fetch_add`/`fetch_sub`/`load` 改走 `PENDING_COUNT.0`。计数先增后取、先减后处理的顺序与注释语义完全不变。
- **测试**：实现态 `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → **878 passed, 0 failed**。之后已 `git checkout -- src/internal/state.rs` 回退，补丁快照保存于 `workflow/ab3/patch-R2-05.diff`（不提交）。
- **A/B 命令**：
  - base：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-R2-05.txt 1` ×3
  - opt：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-R2-05.txt 1` ×3
  - 对比：`python workflow/compare.py workflow/ab3/base-R2-05.txt workflow/ab3/opt-R2-05.txt`
- **中位数（ns/iter，3/3）**：

| bench 点 | base | opt | delta |
|---|---:|---:|---:|
| `drop_many_objects_multiple_threads`（目标） | 7500 | 7643 | **+1.9%** |

  目标点原始采样：base 7488/7500/8236（±1060/±1054/±850）；opt 7578/8185/7643（±1151/±1090/±457）。两组分布重叠，+1.9% 未达 ≥5% 门槛。
- **布局效应（如实记录）**：`bench_py` 在固定点位中只有 `drop_many_objects_multiple_threads` 一个点，**无同 bench 文件独立对照点**。全表无关点位漂移为：`list_get_item_unchecked` −13.3%、`tuple_nth_back` +14.9%、`tuple_nth` +11.5%、`list_get_item` −5.8%，其余 ≤±6.7%。这些点位与引用池无关，属同源码不同构建的代码布局效应，不能归因给补丁，也不能用来佐证目标点收益。
- **判定**：REJECT。目标点无 ≥5% 改善。
- **机制分析（测量为准，原因为推算）**：两条改动路径在目标 bench 中确实被命中——worker 线程 detached drop 每 64 个 flush 一次（5 线程 × 200 个 ≈ 15 次 flush/轮，更新 `pending_count` 与 mutex），主线程忙等循环每轮 `Python::attach` 都会进 `drop_deferred_references` 读取池计数。但效应量受限于：(1) 忙等循环在 ~7.5 µs 窗口内只执行约 10~25 次，每次省一次 `OnceLock`加载/分支仅 ns 级；(2) 每轮仅约 15 次 flush，false-sharing 窗口极短；(3) 窗口耗时主要由 `PyGILState_Ensure`、线程唤醒与 barrier 同步主导。故收益必然远低于 5%，与测量一致。
- **适用面**：只有「大量线程持续 detached drop、频繁 flush 全局池，且同时有热 attach/drain 循环」的负载才可能体现；本 campaign 的 bench 粒度下不可观测，不纳入。

### R2-09 tuple 迭代器 `nth`/`nth_back` 去掉每步 `min(tuple.len())` —— REJECT（回归）

- **目标点**：`tuple_nth`、`tuple_nth_back`（`bench_tuple`，50 元组，每轮 50 次 `list.iter().nth(i)` / `.nth_back(i)`）
- **实现**：`src/types/tuple.rs:392-404`、`448-460`（`BoundTupleIterator`，stable 分支）。元组不可变，`self.length` 在构造时取自 `tuple.len()`、之后只被 `next_back` 减小，故 `self.length.min(self.tuple.len())` 恒等于 `self.length`，改为直接使用 `self.length`；同时把 `self.index + n` 改为 `self.index.checked_add(n)?`，消除巨大 `n` 的回绕（`nth_back` 原实现回绕后可走到 `length - n - 1` 下溢，属潜在不安全）。在两处既有测试中补了 `next()` 后 `nth/nth_back(usize::MAX)` 返回 `None` 的断言（不新增测试函数）。
- **测试**：实现态 `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → **878 passed, 0 failed**。之后已 `git checkout -- src/types/tuple.rs` 回退，补丁快照保存于 `workflow/ab3/patch-R2-09.diff`（不提交）。
- **A/B 命令**：
  - base：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-R2-09.txt 1` ×3
  - opt：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-R2-09.txt 1` ×3
  - 同目录对照：回退源码后 `bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/ctl-R2-09-pristine-optdir.txt 1` ×3
  - 对比：`python workflow/compare.py base-R2-09.txt opt-R2-09.txt`；`... ctl-R2-09-pristine-optdir.txt opt-R2-09.txt`
- **中位数（ns/iter，3/3）**：

| 对比 | `tuple_nth` base | `tuple_nth` opt | delta | `tuple_nth_back` base | `tuple_nth_back` opt | delta |
|---|---:|---:|---:|---:|---:|---:|
| 协议 A/B：`target-lr-base` vs `target-lr-opt` | 383 | 412 | **+7.6%** | 383 | 398 | +3.9% |
| 同目录对照：纯净 vs 补丁（均在 `target-lr-opt`） | 383 | 412 | **+7.6%** | 387 | 398 | +2.8% |

  原始采样——base：`tuple_nth` 382/383/384、`tuple_nth_back` 382/383/386；opt：411/412/417、392/398/399；纯净对照：383/384/383、384/391/387。目标点三个样本紧致且与对照组分离。
- **布局对照（同 bench 文件独立对照）**：`bench_tuple` 内 `tuple_into_pyobject` 在协议 A/B 为 +1.9%，其余 15 个点位在两组对比中均在 ±3.6% 内（`drop_many_objects_multiple_threads` 协议 A/B −3.6% 属 `bench_py` 外部点，与本候选无关）。同文件对照在 ±3% 内，可排除构建布局漂移；目标点回归是补丁本身造成的。
- **判定**：REJECT。目标点未改善反而回归（`tuple_nth` +7.6% 超出 ±3% 对照口径，`tuple_nth_back` +2.8% 落在噪声内），已回退源码。
- **机制分析（测量为准，原因部分为推测）**：候选预期省掉一次 `PyTuple_GET_SIZE`（即 `ob_size` 字段读取），但实测反而多出约 0.58 ns/次（50 次/轮）。可能来源：(1) `checked_add` 引入进位分支与 `?` 早返回，在 `nth` 热路径上比一次 L1 命中的字段读取更贵；(2) 被改函数内联进 benchmark 闭包后改变了代码对齐/宏融合。两种因素本组测量无法区分；无论何者，均无正向收益。
- **适用面**：该路径在「超大 `n` 触发回绕」时修复了潜在下溢，但正常 `nth/nth_back` 无性能收益；若后续仅出于安全重做，应单独以正确性目标评估，不计入性能候选。

### R2-10 TLS 待处理 decref 缓冲容量 64→256 —— REJECT（低于门槛）

- **目标点**：`drop_many_objects_multiple_threads`（`bench_py`，5 线程各 drop 200 个 `Py`，主线程忙等 attach）
- **实现**：`src/internal/state.rs:191` 的 `TLS_PENDING_DECREFS_CAPACITY` 由 `64` 改为 `256`。仅改批量阈值，语义不变：TLS 缓冲满即 flush 到全局池，线程 attach/detach 末尾与线程退出仍会 drain；缓冲分配仍保留复用。
- **测试**：实现态定向 `internal::state` 测试 → 11 passed；`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → **878 passed, 0 failed**（既有测试以常量参数化，容量增大仅增加分配量）。之后已 `git checkout -- src/internal/state.rs` 回退，补丁快照保存于 `workflow/ab3/patch-R2-10.diff`（不提交）。
- **A/B 命令**：
  - base：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-R2-10.txt 1` ×3
  - opt：`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-R2-10.txt 1` ×3
  - 对比：`python workflow/compare.py workflow/ab3/base-R2-10.txt workflow/ab3/opt-R2-10.txt`
- **中位数（ns/iter，3/3）**：

| bench 点 | base | opt | delta |
|---|---:|---:|---:|
| `drop_many_objects_multiple_threads`（目标） | 7268 | 7343 | **+1.0%** |

  目标点原始采样：base 7421/7268/7077（±716/±604/±912）；opt 7343/7531/6767（±923/±1428/±1216）。两组分布完全重叠，opt 三个样本跨度 11.3%，效应量与自报误差同阶。
- **布局对照（如实记录）**：本轮全表其余 17 个点位漂移均在 **±1.4%** 内（最大 `decimal_via_extract` −1.4%、`iter_list` +1.0%、`identify_object_type` +1.0%），构建布局稳定，未出现前几轮的 ±10% 漂移；`bench_py` 在固定点位中只有目标点一个，无同 bench 文件独立对照点。
- **判定**：REJECT。目标点 +1.0%，未达 ≥5% 门槛，已回退源码。
- **机制分析（测量为准，原因部分为推测）**：5 线程 × 200 drops。容量 64 时每线程约 4 次全局池加锁（64/128/192 三次满 flush + detach 末尾 drain 剩余 8 个）；容量 256 时降为 detach 末尾 1 次。理论上每轮每线程省 3 次 mutex，但 ~7.3 µs 窗口由 `PyGILState_Ensure`、线程调度与 barrier 同步主导，池锁频率下降不可观测。实测 +1.0% 与噪声同阶，与 R2-05 的窗口分析一致。
- **适用面**：只有在 detached drop 热点且全局池锁竞争激烈（多线程高频并发 flush）时可能有意义；本 bench 每线程每轮仅一次 flush 的粒度下不可观测，不纳入。

## 洁净收口

- 口径（p2）：基线 = `P3_BASE` `2aed844b`，在独立工作树 `../lr-clean-base3`（detached HEAD）中构建；优化 = 当前工作区 HEAD `b1d22927`。两棵树的**源码完全一致**：`git diff --stat 2aed844b b1d22927` 只涉及 `PROGRESS3.md` 与 `perf-report/RESULTS-ROUND3.md`；`git -C ../lr-clean-base3 diff --stat -- src/ pyo3-ffi/ pyo3-benches/` 为空。因本轮 5 个候选全部 REJECT 且已回退，洁净 A/B 是一次**空对照**：任何非零点位位移都只能归因于构建布局，不能归因于补丁。
- target 目录均为全新首次构建、互不共享：基线 `C:/myprogram/code/py03/target-lr3-clean-base`，优化 `C:/myprogram/code/py03/target-lr3-clean-opt`。
- 基线/优化交替，成对 3 轮（b1,o1,b2,o2,b3,o3），每轮写入同一文件追加：

```bash
# 基线（在 ../lr-clean-base3 内执行，输出落回主工作区）
(cd ../lr-clean-base3 && bash workflow/bench.sh C:/myprogram/code/py03/target-lr3-clean-base \
   C:/myprogram/code/py03/longrun-opt/workflow/final3/base.txt 1)
# 优化
bash workflow/bench.sh C:/myprogram/code/py03/target-lr3-clean-opt workflow/final3/opt.txt 1
# 两条命令各重复 3 次
python workflow/compare.py workflow/final3/base.txt workflow/final3/opt.txt
git worktree remove ../lr-clean-base3
```

- 产物：`workflow/final3/base.txt`、`workflow/final3/opt.txt`，各 54 行；`compare.py` 解析 18 点位 × 3/3 轮（不提交）。

| 点位 | 分组 | base (ns) | opt (ns) | delta |
|---|---|---:|---:|---:|
| `iter_list` | list | 427612 | 422583 | −1.2% |
| `list_get_item` | list | 380435 | 394281 | +3.6% |
| `list_get_item_unchecked` | list | 380444 | 414312 | **+8.9%** |
| `iter_dict` | dict | 1347249 | 1354168 | +0.5% |
| `dict_get_item` | dict | 1865498 | 1863377 | −0.1% |
| `iter_set` | set | 1303885 | 1304961 | +0.1% |
| `set_new` | set | 2456689 | 2473424 | +0.7% |
| `extract_str_extract_success` | extract | 6 | 6 | +0.0%（亚 5 ns，噪声） |
| `extract_int_extract_success` | extract | 4 | 4 | +0.0%（亚 5 ns，噪声） |
| `decimal_via_extract` | extract | 70 | 71 | +1.4%（亚 100 ns） |
| `extract_bigint_small` | extract | 15 | 15 | +0.0% |
| `identify_object_type` | type/ordered | 484 | 488 | +0.8% |
| `ordered_dunder_methods` | type/ordered | 29 | 29 | +0.0%（亚 30 ns，噪声） |
| `ordered_richcmp` | type/ordered | 30 | 30 | +0.0%（亚 30 ns，噪声） |
| `drop_many_objects_multiple_threads` | lifecycle | 7468 | 7706 | +3.2% |
| `tuple_into_pyobject` | tuple | 52 | 52 | +0.0% |
| `tuple_nth` | tuple | 392 | 385 | −1.8% |
| `tuple_nth_back` | tuple | 384 | 385 | +0.3% |

**分组几何平均**（几何平均 = `exp(mean(ln(opt/base))) − 1`，每点取 3 轮中位数）：

| 分组 | 点位数 | 几何平均 delta | 点位明细 |
|---|---:|---:|---|
| list | 3 | **+3.71%** | `iter_list` −1.2%、`list_get_item` +3.6%、`list_get_item_unchecked` +8.9% |
| dict | 2 | +0.20% | `iter_dict` +0.5%、`dict_get_item` −0.1% |
| set | 2 | +0.38% | `iter_set` +0.1%、`set_new` +0.7% |
| extract | 4 | +0.36% | `decimal_via_extract` +1.4%，其余三点 ±0.0% |
| type / ordered | 3 | +0.27% | `identify_object_type` +0.8%，`ordered_*` ±0.0% |
| lifecycle | 1 | +3.19% | `drop_many_objects_multiple_threads` +3.2% |
| tuple | 3 | −0.51% | `tuple_into_pyobject` ±0.0%、`tuple_nth` −1.8%、`tuple_nth_back` +0.3% |
| **全部 18 点** | 18 | **+0.89%** | 无 ≥5% 改善点；唯一超 ±5% 的点是 `list_get_item_unchecked` +8.9% |

**读数说明（如实记录）**

- 本轮**无接受项**，洁净 A/B 的两棵树源码相同，因此不存在任何可归因于补丁的收益；全表几何平均 +0.89% 是构建布局/噪声本底。
- `list_get_item_unchecked` +8.9% 不是补丁效应：base 三次采样 384414/380444/378285、opt 414312/410581/417802，两目录内各自紧致、跨目录分离，符合确定性布局位移的特征。同一源码（`2aed844b`）在不同构建目录的读数差同样量级：p0 的 `target-lr-base` 中位 415430（`workflow3/baseline/head.txt`），本次全新 `target-lr3-clean-base` 为 380444（**−8.4%**）；即同一源码换目录即可摆动约 8%，与本次对向位移同阶。
- `drop_many_objects_multiple_threads` +3.2% 同样是空对照噪声：同一源码在 p0 `target-lr-base` 为 8069，本次全新基线目录 7468（**−7.4%**）；两棵同源树的 +3.2% 落在该点历史摆动内（R2-04/R2-05/R2-10 分别记录到同一二进制 7.2% 摆动、±10% 以上布局漂移）。
- 其余 15 点全部在 ±3.6% 内，dict/set/extract/type 分组几何平均均 ≤±0.4%，说明全新目录下除 list 组与 lifecycle 点外布局稳定。
- 结论：洁净收口复现了「本轮无接受项」——与 p1 一致，不产生新的接受/拒绝结论；前述各候选的拒绝判定不因洁净重建而改变。
- 收尾：独立工作树已删除（`git worktree remove ../lr-clean-base3`），工作区源码树与 `2aed844b` 一致。

## 汇总

| 候选 | 目标点 | delta（中位数） | 结论 |
|---|---|---:|---|
| R2-03 | `set_new` | +17.7% | REJECT（回归） |
| R2-04 | `drop_many_objects_multiple_threads` | −5.2%（协议）/ −4.9%（同目录对照） | REJECT（低于门槛 + 快路未触发 + 布局漂移） |
| R2-05 | `drop_many_objects_multiple_threads` | +1.9% | REJECT（低于门槛 + 布局漂移） |
| R2-09 | `tuple_nth` / `tuple_nth_back` | `tuple_nth` +7.6%、`tuple_nth_back` +2.8~3.9%（同目录对照同向） | REJECT（回归） |
| R2-10 | `drop_many_objects_multiple_threads` | +1.0% | REJECT（低于门槛） |

## 适用面汇总

本轮**无接受项**，源码与 `P3_BASE`（`2aed844b`）逐字一致，因此不改变任何构建配置或运行时路径；abi3 / limited API / free-threaded / PyPy / GraalPy 的适用性与第二轮保持一致，无新增收益也无新增回归风险。以下为各候选若日后重做的适用条件（均在本轮 bench 粒度下不可观测或为负）：

| 候选 | 潜在适用面 | 本轮不纳入的原因 |
|---|---|---|
| R2-03 | 元素转换开销高、规模中等的 `PySet` 构造 | 本 bench 为整数/借用对象，`PyList` 预收集 + `PySet_New` 反而 +17.7% |
| R2-04 | 同一线程嵌套 `attach` 省一次 TLS 读写 | 目标 bench 忙等循环每轮计数为 0，快路未触发；同目录对照 −4.9% 低于门槛 |
| R2-05 | 多线程持续 detached drop + 热 attach/drain 并发 | 目标点 +1.9%，窗口由 GIL/线程同步主导，效应不可观测 |
| R2-09 | 无性能适用面；仅超大 `n` 回绕的安全性修复 | 正常 `nth/nth_back` 无收益且 `tuple_nth` 回归 +7.6%；如需安全修复应单独以正确性目标评估 |
| R2-10 | 全局池锁竞争激烈时降低 flush 频率 | 目标点 +1.0%，每线程每轮 flush 次数太少，不可观测 |

## 复现

```bash
# p0：基线测试 + 基线三轮（每轮 18 点）
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow3/baseline/head.txt 1   # ×3

# p1：每个候选（以 R2-03 为例；其余把 <id> 换成 R2-04/R2-05/R2-09/R2-10）
# 1) 基线三轮
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-<id>.txt 1   # ×3
# 2) 最小实现后：定向 + 全量测试
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
# 3) 优化树三轮 + 对比
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-<id>.txt 1     # ×3
python workflow/compare.py workflow/ab3/base-<id>.txt workflow/ab3/opt-<id>.txt
# 4) 未达标则回退（补丁快照存 workflow/ab3/patch-<id>.diff）
git checkout -- <改动文件>

# 同目录纯净对照（R2-04 / R2-09）：回退后用同一 target-lr-opt 再测三轮
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/ctl-<id>-pristine-optdir.txt 1   # ×3
python workflow/compare.py workflow/ab3/ctl-<id>-pristine-optdir.txt workflow/ab3/opt-<id>.txt

# p2：洁净收口（独立工作树 @ P3_BASE + 全新 target，交替 3 轮）
git worktree add ../lr-clean-base3 2aed844b
(cd ../lr-clean-base3 && bash workflow/bench.sh C:/myprogram/code/py03/target-lr3-clean-base \
   C:/myprogram/code/py03/longrun-opt/workflow/final3/base.txt 1)      # ×3
bash workflow/bench.sh C:/myprogram/code/py03/target-lr3-clean-opt workflow/final3/opt.txt 1   # ×3
python workflow/compare.py workflow/final3/base.txt workflow/final3/opt.txt
git worktree remove ../lr-clean-base3

# p3：门禁（测试绿 + campaign-done3）
workflow\gate3.cmd
```
