# Round 3 方案（契约）

## 目标

判定第二轮候选清单剩下的 5 个候选（R2-03/04/05/09/10），接受有测量支撑的，拒绝无收益或高风险的。

## 用户裁决

- 禁止 `git push` / 改 remote / 访问 GitHub / 开 MR；只允许本地 commit。
- 不改 `PLAN3.md`、`PROMPT3.md`、`perf-report/PERF_REPORT.md`、`METHODOLOGY.md`、`NEXT_OPTIMIZATIONS.md`、`RESULTS-ROUND2.md`、`CANDIDATES-ROUND2.md`。
- 只新增 `perf-report/RESULTS-ROUND3.md`。
- 已有负结果不要重做（`call_method` vectorcall；伪不朽）。
- 测量口径与第二轮一致：`workflow/bench.sh`（每次 1 轮、重复 3 次），`workflow/compare.py`，3 轮中位数。
- 单候选门槛：目标点改善 ≥5%，同 bench 文件独立对照点 ±3%；亚 5 ns/<5% 视为噪声。
- 布局效应必须如实记录，不得把无关点的 ±10% 归因给补丁，也不得隐瞒。

## Phases

| Phase | 名称 | 内容 | 验收 |
|---|---|---|---|
| p0 | 基线确认 | 当前 HEAD 跑 `cargo test --lib`；`workflow/bench.sh target-lr-base workflow3/baseline/head.txt 1` ×3 | 878 passed；基线 54 行；记录 `P3_BASE=HEAD` |
| p1 | 候选判定 | 逐个候选实现/测试/A/B/commit-or-revert；每轮一个 | 5 个候选全部有结论，`RESULTS-ROUND3.md` 逐条记录 |
| p2 | 洁净收口 | 独立工作树 `../lr-clean-base3` at `P3_BASE`，全新 target 目录，交替 3 轮 | `RESULTS-ROUND3.md` 有最终表与分组几何平均 |
| p3 | 收尾 | 补全报告与适用面；`PROGRESS3.md` 全 done；写 `workflow/campaign-done3` | 门禁退出 0 |

## 执行面

- 门禁：`workflow\gate3.cmd`（测试绿 + `campaign-done3`）。
- target：门禁 `target-longrun-gate`；A/B 基线 `target-lr-base`、优化 `target-lr-opt`；洁净 `target-lr3-clean-base` / `target-lr3-clean-opt`（必须全新）。
- 长命令前台执行，Bash timeout 600000ms；不要后台。

## 候选细节（源码位置以当前树为准）

1. **R2-03** `src/types/set.rs:try_new_from_iter`：有精确 size_hint 时先用 `PyList` 快速收集（`PyList_SET_ITEM`），再一次 `PySet_New(list)`；不可哈希元素的 TypeError 文案/时机对账；无界 hint 保留原路径。
2. **R2-04** `src/internal/state.rs`：`try_attach` 已读到的 count 传给 `assume`，省一次 TLS 读改写；负计数/ForbidAttaching 路径不变。
3. **R2-05** `src/internal/state.rs`：`POOL` 改 `static ReferencePool`（`new` 已是 const fn）；`pending_count` 提成独立 `#[repr(align(64))]` 原子；语义不变。
4. **R2-09** `src/types/tuple.rs`：`nth`/`nth_back` 去掉每步 `min(tuple.len())`（元组不可变）；顺带检查 `index+n` 溢出。
5. **R2-10** `src/internal/state.rs`：`TLS_PENDING_DECREFS_CAPACITY` 64→256，作为调参 A/B；若不达标就回退。

## 纪律

- 一个候选一轮；实现失败立即回退并记 deferred。
- 提交只 add 明确文件；不提交 `.omc/`、`workflow3/baseline`、`workflow/ab`、`workflow/final`。
- 证据只认测试输出、bench 原始文件、`compare.py` 输出。
