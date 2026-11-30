# PROGRESS3

- plan: `PLAN3.md`
- Updated: 2026-11-30T22:38:00Z

## Phases

| Phase | 名称 | Wave | 状态 | 验证结果 | 备注 |
|---|---|---|---|---|---|
| p0 | 基线确认 | W0 | done | `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed; 0 failed；`workflow3/baseline/head.txt` 18 点位 × 3 轮 = 54 行；`compare.py` 解析 18 点 × 3/3 | P3_BASE = `2aed844b` |
| p1 | 候选判定 | W1 | done | 5/5 候选已判：R2-03/R2-04/R2-05/R2-09/R2-10 全部 REJECT；各实现态测试 878~879 passed；`perf-report/RESULTS-ROUND3.md` 逐条记录 | 无接受项；源码均已回退 |
| p2 | 洁净收口 | W2 | done | `../lr-clean-base3` @ `2aed844b` + 全新 `target-lr3-clean-base` vs 本树 @ `b1d22927` + 全新 `target-lr3-clean-opt`，交替 3 轮各 54 行；`compare.py` 18 点 × 3/3；全表几何平均 +0.89%，无 ≥5% 改善点 | 两树源码一致（空对照）；`perf-report/RESULTS-ROUND3.md` 有最终表与分组几何平均 |
| p3 | 收尾 | W3 | pending | | campaign-done3 |

## Stages

| # | Stage | 状态 | 证据 | Next |
|---|---|---|---|---|
| 1 | p0：测试 + 基线 | done | `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed（含 `pyo3_runtime.PanicException: new panic` 预期输出）；`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow3/baseline/head.txt 1` × 3 次追加 → 54 行（18 点位 × 3 轮），`python workflow/compare.py workflow3/baseline/head.txt workflow3/baseline/head.txt` → 18 点 × 3/3、delta 全 +0.0%；P3_BASE = `2aed844b`（`2aed844b0e27c374a23dd38961993fa5ded7c6e7`） | p1：取 R2-03 |
| 2 | p1：R2-03 候选判定 | done | 实现（`PyList` 预收集 + 一次 `PySet_New`）后：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 879 passed；A/B `workflow/ab3/base-R2-03.txt` / `opt-R2-03.txt` 各 54 行（18 点 × 3 轮），`python workflow/compare.py ...` → `set_new` 2463038 → 2899572 ns（**+17.7%**），同文件对照 `iter_set` −1.6%（±3% 内）；门槛未达 → REJECT，已 `git checkout -- src/types/set.rs` 回退；详见 `perf-report/RESULTS-ROUND3.md` | p1：取 R2-04 |
| 3 | p1：R2-04 候选判定 | done | 实现（`try_attach` 在单次 TLS 访问内读计数并自增，命中直接返回 `Assumed`）后：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed；A/B `workflow/ab3/base-R2-04.txt` vs `opt-R2-04.txt` / `opt-R2-04b.txt` 各 54 行 → 首测 +2.2%、重测 −5.2%；同目录对照 `ctl-R2-04-pristine-optdir.txt` vs `opt-R2-04b.txt` → **−4.9%**（低于 ≥5% 门槛），无关点位漂移 `list_get_item_unchecked` −13.3%、`tuple_nth_back` +16.7%；机制上目标 bench 忙等循环每轮 attach 计数为 0（`src/marker.rs:414-415` guard 即析构），快路未触发 → REJECT，已 `git checkout -- src/internal/state.rs` 回退；详见 `perf-report/RESULTS-ROUND3.md` | p1：取 R2-05 |
| 4 | p1：R2-05 候选判定 | done | 实现（`static POOL: ReferencePool` 去 `OnceLock`；`pending_count` 提出为独立 `#[repr(align(64))]` 静态量）后：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed；A/B `workflow/ab3/base-R2-05.txt` / `opt-R2-05.txt` 各 54 行（18 点 × 3 轮），`python workflow/compare.py ...` → 目标点 `drop_many_objects_multiple_threads` 7500 → 7643 ns（**+1.9%**，原始采样 7488/7500/8236 vs 7578/8185/7643，分布重叠）；全表无关点布局漂移 `list_get_item_unchecked` −13.3%、`tuple_nth_back` +14.9%、`tuple_nth` +11.5%；`bench_py` 无同文件独立对照点。未达 ≥5% → REJECT，已 `git checkout -- src/internal/state.rs` 回退，补丁快照 `workflow/ab3/patch-R2-05.diff`；详见 `perf-report/RESULTS-ROUND3.md` | p1：取 R2-09 |
| 5 | p1：R2-09 候选判定 | done | 实现（`BoundTupleIterator::nth`/`nth_back` 去掉冗余 `min(tuple.len())`，`index + n` 改 `checked_add`，补 `usize::MAX` 溢出断言）后：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed；A/B `workflow/ab3/base-R2-09.txt` / `opt-R2-09.txt` 各 54 行（18 点 × 3 轮），`python workflow/compare.py ...` → `tuple_nth` 383 → 412 ns（**+7.6%**）、`tuple_nth_back` 383 → 398 ns（+3.9%）；同目录纯净对照 `ctl-R2-09-pristine-optdir.txt`（回退后同 `target-lr-opt` 再测）→ 383 → 412（**+7.6%**）、387 → 398（+2.8%），同 bench 文件对照 `tuple_into_pyobject` ±1.9%，其余点 ≤±3.6%；目标点未改善反而回归 → REJECT，已 `git checkout -- src/types/tuple.rs` 回退，补丁快照 `workflow/ab3/patch-R2-09.diff`；详见 `perf-report/RESULTS-ROUND3.md` | p1：取 R2-10 |
| 6 | p1：R2-10 候选判定 | done | 实现（`src/internal/state.rs:191` `TLS_PENDING_DECREFS_CAPACITY` 64→256）后：定向 `internal::state` 11 passed；`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed；A/B `workflow/ab3/base-R2-10.txt` / `opt-R2-10.txt` 各 54 行（18 点 × 3 轮），`python workflow/compare.py ...` → 目标点 `drop_many_objects_multiple_threads` 7268 → 7343 ns（**+1.0%**），原始采样 base 7421/7268/7077、opt 7343/7531/6767 完全重叠；全表其余 17 点漂移 ≤±1.4%（布局稳定），`bench_py` 无同文件独立对照点；未达 ≥5% → REJECT，已 `git checkout -- src/internal/state.rs` 回退，补丁快照 `workflow/ab3/patch-R2-10.diff`；详见 `perf-report/RESULTS-ROUND3.md` | p2：洁净收口（`../lr-clean-base3` @ `2aed844b` + 全新 target，交替 3 轮） |
| 7 | p2：洁净收口 | done | `git worktree add ../lr-clean-base3 2aed844b`（detached，源码与本树 `b1d22927` 一致：`git diff --stat 2aed844b b1d22927` 仅 PROGRESS3/RESULTS-ROUND3）；全新 `target-lr3-clean-base` / `target-lr3-clean-opt` 交替 3 轮（b1,o1,b2,o2,b3,o3），`workflow/final3/base.txt` / `opt.txt` 各 54 行（18 点 × 3 轮）；`python workflow/compare.py ...` → 全表几何平均 **+0.89%**，无 ≥5% 改善点；`list_get_item_unchecked` +8.9%、`drop_many_objects_multiple_threads` +3.2% 为同源布局/噪声（同源码换目录可摆 −8.4% / −7.4%）；两树源码一致 → 空对照结论「本轮无接受项」复现；`git worktree remove ../lr-clean-base3` 已完成；详见 `perf-report/RESULTS-ROUND3.md` | p3：收尾（补全报告、`PROGRESS3.md` 全 done、写 `workflow/campaign-done3`、门禁退 0） |

## 备注

- 基线中位（`workflow3/baseline/head.txt`，ns/iter，每点 3 轮，HEAD `2aed844b`，target `target-lr-base`）：`iter_list` 425145、`list_get_item` 393203、`list_get_item_unchecked` 415430、`iter_dict` 1358107、`dict_get_item` 1852325、`iter_set` 1294112、`set_new` 2456150、`extract_str_extract_success` 6、`extract_int_extract_success` 4、`decimal_via_extract` 71、`extract_bigint_small` 15、`ordered_dunder_methods` 29、`ordered_richcmp` 30、`identify_object_type` 485、`drop_many_objects_multiple_threads` 8069、`tuple_into_pyobject` 52、`tuple_nth` 384、`tuple_nth_back` 386。
- `workflow/bench.sh` 的点位前缀会顺带命中额外测试：`list_get_item` 命中 `list_get_item_unchecked`，`tuple_nth` 命中 `tuple_nth_back`，故每轮 18 行而非 15 行；与第二轮口径一致。
- 本轮每次以 `bash workflow/bench.sh ... 1` 单独调用三次，每块都标 `r1`；`compare.py` 按 (bench, 点) 聚合、忽略轮次标签，仍得到每点 3 个样本，中位数口径不变。
- R2-03 原始数据在本地 `workflow/ab3/`（不提交）。目标点 `set_new` 三次采样 2.90/2.89/2.90 ms 稳定回归；同文件对照 `iter_set` ±1.6%，排除布局漂移。
- R2-04 原始数据与补丁快照在 `workflow/ab3/`（不提交）：`base-R2-04.txt`、`opt-R2-04.txt`（首测，含 11.9 µs 离群干扰）、`opt-R2-04b.txt`（重测）、`ctl-R2-04-pristine-optdir.txt`（同目录纯净对照）、`patch-R2-04.diff`。补丁二进制两次 3 轮中位 8126 vs 7537（7.2% 摆动）与效应量同阶；同目录对照 −4.9% 未过门槛。源码已回退，当前树干净。
- R2-05 原始数据与补丁快照在 `workflow/ab3/`（不提交）：`base-R2-05.txt`、`opt-R2-05.txt`（各 54 行 = 18 点 × 3 轮）、`patch-R2-05.diff`。目标点 `drop_many_objects_multiple_threads` 中位 7500 → 7643 ns（+1.9%），原始采样两组重叠；实现态 878 passed。源码已回退，`git status --short -- src/` 为空。
- R2-09 原始数据与补丁快照在 `workflow/ab3/`（不提交）：`base-R2-09.txt`、`opt-R2-09.txt`、`ctl-R2-09-pristine-optdir.txt`（各 54 行 = 18 点 × 3 轮）、`patch-R2-09.diff`。目标点 `tuple_nth` 383 → 412 ns（+7.6%）、`tuple_nth_back` 383 → 398 ns（+3.9%）；同目录纯净对照 383 → 412（+7.6%）、387 → 398（+2.8%），排除布局归因；同一源码 target 目录切换不改变结论。实现态 878 passed。源码已回退，`git status --short -- src/` 为空。
- R2-10 原始数据与补丁快照在 `workflow/ab3/`（不提交）：`base-R2-10.txt`、`opt-R2-10.txt`（各 54 行 = 18 点 × 3 轮）、`patch-R2-10.diff`。目标点 `drop_many_objects_multiple_threads` 中位 7268 → 7343 ns（+1.0%），原始采样两组完全重叠；本轮全表其余 17 点漂移 ≤±1.4%，构建布局稳定。实现态 878 passed。源码已回退，`git status --short -- src/` 为空。
- p2 洁净数据在 `workflow/final3/`（不提交）：`base.txt`、`opt.txt`（各 54 行 = 18 点 × 3 轮）。base 树 `../lr-clean-base3` @ `2aed844b`、opt 树本工作区 @ `b1d22927`，两者源码一致（差异仅 PROGRESS3/RESULTS-ROUND3），故为**空对照**。全表几何平均 +0.89%；`list_get_item_unchecked` +8.9%（base 384414/380444/378285 vs opt 414312/410581/417802，各目录内紧致）与 `drop_many_objects_multiple_threads` +3.2% 均属布局/噪声：同一源码在 p0 旧目录与本次全新基线目录之间分别差 −8.4% / −7.4%。独立工作树已删除。

## 轮次日志

| 轮次 | 时间 | 动作 | 产出 | 结果 |
|---|---|---|---|---|
| 1 | 2026-11-30T19:26:32Z | p0 基线确认：门禁测试 + `target-lr-base` 三轮基线（每轮 18 点） | `workflow3/baseline/head.txt`（54 行） | 878 passed；基线每点 3 轮（18 点 × 3/3）；P3_BASE = `2aed844b` |
| 2 | 2026-11-30T19:52:38Z | p1 R2-03：精确 size_hint 走 `PyList` 预收集 + 一次 `PySet_New`；测试后 3 轮 A/B | `workflow/ab3/base-R2-03.txt`、`workflow/ab3/opt-R2-03.txt`；`perf-report/RESULTS-ROUND3.md` | `set_new` +17.7%（回归）→ REJECT，源码已回退；879 passed（实现态） |
| 3 | 2026-11-30T20:43:34Z | p1 R2-04：`try_attach` 单次 TLS 访问内读计数+自增；测试 + 首测（含外部干扰）+ 重测 + 同目录纯净对照 | `workflow/ab3/base-R2-04.txt`、`opt-R2-04.txt`、`opt-R2-04b.txt`、`ctl-R2-04-pristine-optdir.txt`、`patch-R2-04.diff`；`perf-report/RESULTS-ROUND3.md` | 协议 −5.2% / 同目录对照 −4.9%，快路未被目标 bench 触发且无关点漂移 ±13~17% → REJECT，源码已回退；878 passed（实现态） |
| 4 | 2026-11-30T21:12:22Z | p1 R2-05：`POOL` 去 `OnceLock` 改直接 static；`pending_count` 提为独立 `#[repr(align(64))]` 原子；测试后 3 轮 A/B | `workflow/ab3/base-R2-05.txt`、`workflow/ab3/opt-R2-05.txt`、`patch-R2-05.diff`；`perf-report/RESULTS-ROUND3.md` | 目标点 +1.9%（未达 ≥5%）；无关点布局漂移 −13.3%~+14.9% → REJECT，源码已回退；878 passed（实现态） |
| 5 | 2026-11-30T21:49:49Z | p1 R2-09：`nth`/`nth_back` 去冗余 `min(tuple.len())`、`index+n` 改 `checked_add`、补溢出断言；测试后 3 轮 A/B + 同目录纯净对照 3 轮 | `workflow/ab3/base-R2-09.txt`、`opt-R2-09.txt`、`ctl-R2-09-pristine-optdir.txt`、`patch-R2-09.diff`；`perf-report/RESULTS-ROUND3.md` | `tuple_nth` +7.6%（同目录对照同向）、`tuple_nth_back` +2.8~3.9% → REJECT（回归），源码已回退；878 passed（实现态） |
| 6 | 2026-11-30T22:17:14Z | p1 R2-10：`TLS_PENDING_DECREFS_CAPACITY` 64→256；定向 + 全量测试后 3 轮 A/B | `workflow/ab3/base-R2-10.txt`、`opt-R2-10.txt`、`patch-R2-10.diff`；`perf-report/RESULTS-ROUND3.md` | 目标点 +1.0%（未达 ≥5%，采样重叠）；全表漂移 ≤±1.4% → REJECT，源码已回退；878 passed（实现态）。p1 完成：5/5 候选全部 REJECT |
| 7 | 2026-11-30T22:38:00Z | p2 洁净收口：`../lr-clean-base3` @ `2aed844b` + 全新 `target-lr3-clean-base`，本树 + 全新 `target-lr3-clean-opt`，交替 3 轮 | `workflow/final3/base.txt`、`opt.txt`（各 54 行）；`perf-report/RESULTS-ROUND3.md` 洁净收口表 | 两树源码一致（空对照）；全表几何平均 +0.89%、无 ≥5% 改善点；list 组 +3.71%（`list_get_item_unchecked` +8.9% 布局）、lifecycle +3.19%（噪声）；工作树已删除 |
