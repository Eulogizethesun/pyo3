# PyO3 第二轮性能优化长跑方案（契约）

## 目标

在 `perf/report-2026-11`（0.28.2 + 20 个待合入 MR 去重 + 4 组新增优化）之上，继续挖掘并验证新的性能优化，产出一份可复现的**第二轮结果报告**。

**唯一完成定义**：`cargo test --lib` 通过，且 `perf-report/RESULTS-ROUND2.md` 含「候选清单 / 逐候选 A/B / 洁净收口表 / 接受与拒绝结论」，且 `workflow/campaign-done` 存在（由 p4 写入）。

## 用户裁决（优先级最高，违反即失败）

- **禁止 `git push`、禁止改 remote、禁止访问 GitHub、禁止开 MR**。只允许本地 commit。
- 不修改本 `PLAN.md`；不修改 `perf-report/PERF_REPORT.md`、`METHODOLOGY.md`、`NEXT_OPTIMIZATIONS.md`（只允许新增 `RESULTS-ROUND2.md`、`CANDIDATES-ROUND2.md`）。
- 基线固定为当前分支 `longrun/opt2` 的起点（`perf/report-2026-11`）；所有新改动只能在本工作区、当前分支上增量提交。
- 已有负结果不要重做：`call_method` 走 `PyObject_VectorcallMethod` 在 3.14 上 +10.8%~+15.2%，已回退；伪不朽（≤3.11）属上游 MR14/17，不在本轮范围。
- 不许用「先睡够再断言」「跳过失败测试」「改 bench 定义」等方式自欺。

## 执行面

- 工作目录：本仓库根目录（Windows，Git Bash 可用；driver 用 cmd.exe 执行命令）。
- 测试门禁：`workflow\round-gate.cmd`（`cargo test --lib --offline`；campaign 未完成时退出 3）。
- 基准：`pyo3-benches`，criterion bencher 输出；固定 `--sample-size 20 --measurement-time 2 --warm-up-time 1`，每点 3 轮交替取中位数。
- 专用 target 目录（必须在仓库之外）：
  - 门禁：`C:\myprogram\code\py03\target-longrun-gate`
  - 候选 A/B 基线：`C:\myprogram\code\py03\target-lr-base`
  - 候选 A/B 优化：`C:\myprogram\code\py03\target-lr-opt`
  - 洁净收口：`C:\myprogram\code\py03\target-lr-clean-base` 与 `...\target-lr-clean-opt`（全新目录）
- 禁止使用共享 target 目录：同一 target 目录会让不同源码布局互相污染，出现假差异（已实测同一源码可差 40%）。

## Phases

| Phase | 名称 | 内容 | 验收 |
|---|---|---|---|
| p0 | 基线复核 | 在起点上跑 `cargo test --lib`；用 `target-lr-base` 对固定点位跑 3 轮基线并落盘 `workflow/baseline/` | 测试 878 passed；基线文件存在且每点 3 行 |
| p1 | 候选分诊 | 读 `perf-report/NEXT_OPTIMIZATIONS.md` 与代码，产出 `perf-report/CANDIDATES-ROUND2.md`：≥10 个候选，每条含 `文件:行`、税种、对应 bench 点、预期、风险、可测性；排序 | 文件存在，≥10 条，含排序与「不建议做」清单 |
| p2 | 实现与单点验证 | 按排序逐个候选：最小实现 → 定向测试 → 与 HEAD 做 3 轮 A/B（stash 切换）→ 接受或回退；接受项 commit，拒绝项记录 | 至少完成 2 个候选的 A/B 判定；`RESULTS-ROUND2.md` 有逐条记录；测试保持全绿 |
| p3 | 洁净收口 | 用全新 target 目录，基线（p2 起点 commit）vs 最终 HEAD 各跑 3 轮，填最终表 | `RESULTS-ROUND2.md` 含洁净 A/B 表与分组几何平均 |
| p4 | 报告与收尾 | 补全 `RESULTS-ROUND2.md`（接受/拒绝、适用面、复现）；`PROGRESS.md` 全 done；写 `workflow/campaign-done` | 门禁退出 0 |

## 指标口径

- 只报 bench 的 ns/iter 与相对变化；不把 CPU 占用率当性能。
- 单候选接受门槛：目标点中位数改善 ≥ 5%，且对照点（同 bench 文件的 1–2 个未受影响点）变化在 ±3% 内；否则拒绝并回退。
- 亚 5 ns 或 <5% 的变化一律标注「噪声/不确定」，不作为接受依据。
- 每个结论必须写：命令、轮次、中位数、原始输出文件路径。
- 语义等价必须对账：错误消息逐字、迭代顺序/守卫、引用计数平衡、身份契约、异常状态、重入。

## 候选来源优先级

1. `perf-report/NEXT_OPTIMIZATIONS.md` 中「未实施」的项；
2. bench 已覆盖但尚未优化的接口族（attach/TLS、PyErr、call/trampoline、容器、类型判定、字符串/bytes）；
3. 代码扫描发现的同类税种（计数/分配/调用/判定/同步/错误物化/布局/生命周期）。
