# PROGRESS

- plan: `PLAN.md`
- Updated: 2026-11-30T18:55:42Z

## Phases

| Phase | 名称 | Wave | 状态 | 验证结果 | 备注 |
|---|---|---|---|---|---|
| p0 | 基线复核 | W0 | done | `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed; 0 failed；`workflow/baseline/head.txt` 18 点位 × 3 轮 = 54 行 | 起点 = perf/report-2026-11 |
| p1 | 候选分诊 | W1 | done | `perf-report/CANDIDATES-ROUND2.md`：10 条排序候选 + 14 条「不建议做/无 bench 覆盖」；每条含 `文件:行`、税种、bench 点、预期、风险、可测性 | 按 p0 基线排序 |
| p2 | 实现与单点验证 | W2 | done | R2-01 accept（`extract_str_extract_success` −25.0%）；R2-02 accept（`list_get_item` −20.3%，独立对照 `iter_list` +0.3%）；`cargo test --lib` 878 passed | 完成 2 个候选判定（p2 验收下限） |
| p3 | 洁净收口 | W3 | done | `workflow/final/base.txt`（97cc2ba4，独立工作树 `../lr-clean-base`）vs `workflow/final/opt.txt`（300953fb），全新 target 目录交替 3 轮；`compare.py` 18 点 × 3/3：目标 `extract_str_extract_success` −25.0%、`list_get_item` −20.7%；全表几何平均 −1.81% | plan 外布局效应（`iter_list` +13.1%、`unchecked` +9.9%、`iter_set` +7.3%）已交叉验证并记录 |
| p4 | 报告与收尾 | W4 | done | `perf-report/RESULTS-ROUND2.md` 补全背景（第 0 节）、候选清单与处置（第 2 节）、适用面汇总（第 6 节），接受/拒绝与复现齐备；`workflow/campaign-done` 已写；`workflow\round-gate.cmd` → 878 passed, 0 failed, **exit 0** | campaign 收口 |

## Stages

| # | Stage | 状态 | 证据 | Next |
|---|---|---|---|---|
| 1 | p0：测试 + 基线 | done | 测试 878 passed（target-longrun-gate）；基线 `workflow/baseline/head.txt`（`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/baseline/head.txt 1` × 3 次追加），每点 3 轮 | p1 |
| 2 | p1：候选分诊 | done | `perf-report/CANDIDATES-ROUND2.md`（10 条：R2-01…R2-10，含 `文件:行`/税种/bench 点/预期/风险/可测性/优先级；另 14 条不建议项） | p2：取 R2-01 |
| 3 | p2：实现与单点验证 | done | R2-01 **accept**：`workflow/ab/base-R2-01.txt`（8/8/8 ns）vs `workflow/ab/opt-R2-01.txt`（6/6/6 ns）→ −25.0%；对照 `extract_int_extract_success` 4→4 ns（±0.0%）；R2-02 **accept**：`workflow/ab/base-R2-02.txt` vs `opt-R2-02b.txt` → `list_get_item` 492624→392743 ns（−20.3%，3/3），独立对照 `iter_list` 422150→423265（+0.3%）；同目录纯净对照 `ctl-R2-02-pristine-optdir.txt` 复现目标 −20.7%；`cargo test --lib` 878 passed（含 `test_list_get_item_invalid_index`） | p3 |
| 4 | p3：洁净收口 | done | `P2_BASE=97cc2ba4`，`HEAD=300953fb`；`git worktree add ../lr-clean-base 97cc2ba4`；`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-clean-base .../workflow/final/base.txt 1` 与 `bash workflow/bench.sh C:/myprogram/code/py03/target-lr-clean-opt workflow/final/opt.txt 1` 交替 3 对 → 各 54 行；`python workflow/compare.py` → 18 点 × 3/3；目标 −25.0% / −20.7%，全部 18 点几何平均 −1.81%；`git worktree remove ../lr-clean-base` | p4 |
| 5 | p4：报告与收尾 | done | `perf-report/RESULTS-ROUND2.md` 新增第 0 节背景、第 2 节 10 条候选处置表（2 accept / 8 保留）、第 6 节适用面汇总（abi3 / 3.14 / free-threaded），更新状态与第 5 节提交口径；`workflow/campaign-done` 写入；`cmd /c workflow\round-gate.cmd` → 878 passed, 0 failed, `GATE_EXIT=0` | 本轮结束，campaign 完成 |

## 备注

- 本轮修复 `workflow/compare.py`：原正则要求行内带 bench 二进制名前缀（`bench_list test iter_list ...`），与现行 `workflow/bench.sh` 输出的 `test ...` 行不匹配，解析结果为空。改为前缀可选后，`python workflow/compare.py workflow/baseline/head.txt workflow/baseline/head.txt` 正确解析 18 点位、每点 3/3，delta 全部 +0.0%。
- 基线中位（ns/iter，3 轮）：`iter_list` 454964、`list_get_item` 529325、`iter_dict` 1446252、`dict_get_item` 1903386、`iter_set` 1307007、`set_new` 2625403、`identify_object_type` 501、`ordered_dunder_methods` 30、`ordered_richcmp` 31、`drop_many_objects_multiple_threads` 8602、`tuple_nth` 398、`tuple_into_pyobject` 54、`extract_str_extract_success` 9、`extract_int_extract_success` 4、`decimal_via_extract` 74、`extract_bigint_small` 16；另 bench.sh 过滤前缀顺带命中 `list_get_item_unchecked` 405723、`tuple_nth_back` 400。
- R2-02 测量说明：同文件独立对照 `iter_list` +0.3%（达标）；机制参照点 `list_get_item_unchecked` +8.9% 经同目录纯净对照（380573→414445 复现）与变体 c（同点 −14.9%）确认为**代码布局效应**，非语义变化，已在 RESULTS 如实记录。`iter_set` +5.2% 与 list 代码无调用关系，属构建布局漂移（同目录对照亦 +6.4%）。长会话存在 5–7% 热/布局漂移，故补充了同窗交替 A/B 与同目录对照两类交叉验证。
- p3 洁净收口（`workflow/final/{base,opt}.txt`，各 18 点 × 3/3）：目标点复现 `extract_str_extract_success` 8→6 ns（−25.0%）、`list_get_item` 496943→394284 ns（−20.7%）；分组几何平均 list −0.46%、dict +2.31%、set +4.50%、extract −8.58%、type/ordered +1.48%、lifecycle −4.37%、tuple −2.97%，全部 18 点 **−1.81%**（目标点 **−22.86%**，其余 16 点 **+1.19%**）。`iter_list` +13.1%、`unchecked` +9.9%、`iter_set` +7.3% 为全新构建目录下的布局效应：同一源码 `97cc2ba4` 在旧目录 `target-lr-base` 测得 `iter_list` 中位 425925 vs 新目录 379319（≈−11%），且 p2 的 R2-01 同源 A/B（+0.8%）与 R2-02 同目录纯净对照（−0.7%）均表明单项改动不搬动该点。基线数据来自独立工作树 `../lr-clean-base`（已 `git worktree remove` 清理）。

## 轮次日志

| 轮次 | 时间 | 动作 | 产出 | 结果 |
|---|---|---|---|---|
| 1 | 2026-11-30T16:34:07Z | p0 基线复核：门禁测试 + `target-lr-base` 三轮基线 + 修复 compare.py 解析 | `workflow/baseline/head.txt`（54 行）、`workflow/compare.py` | 878 passed；基线每点 3 轮；compare.py 解析 18 点 × 3/3 |
| 2 | 2026-11-30T16:40:29Z | p1 候选分诊：核对 NEXT_OPTIMIZATIONS/PERF_REPORT、当前源码 `文件:行`、bencher 定义与 bench.sh 固定点位 | `perf-report/CANDIDATES-ROUND2.md` | 10 条排序候选（R2-01…R2-10）+ 14 条不建议/无覆盖；每条含税种、bench 点、预期、风险、可测性；p2 起始候选 = R2-01 |
| 3 | 2026-11-30T17:05:26Z | p2 R2-01：3.14 非 limited `str` compact-ASCII 快路（放宽 `PyASCIIObject` state 位域 cfg 至 3.14 非 free-threaded；`to_str` 快路用 `_PyUnicode_COMPACT_DATA`） | 源码 `pyo3-ffi/src/cpython/unicodeobject.rs`、`src/types/string.rs`；`perf-report/RESULTS-ROUND2.md`；`workflow/ab/base-R2-01.txt`、`workflow/ab/opt-R2-01.txt` | 878 passed；`extract_str_extract_success` 8→6 ns（−25.0%，3/3），对照 ±0.0% → **accept** |
| 4 | 2026-11-30T18:32:17Z | p2 R2-02：非 limited `PyList::get_item` 字段读（`PyList_GET_SIZE` + `PyList_GET_ITEM` + `to_owned`），越界冷回退原 `PyList_GetItemRef`；同目录对照 + 交替 A/B 交叉验证 | 源码 `src/types/list.rs`；`perf-report/RESULTS-ROUND2.md`；`workflow/ab/base-R2-02.txt`、`opt-R2-02b.txt`、`ctl-R2-02-pristine-optdir.txt`、`ab-R2-02c-{base,opt}.txt` | 878 passed；`list_get_item` 492624→392743 ns（−20.3%，3/3），独立对照 `iter_list` +0.3% → **accept**；机制参照点 +8.9% 记为布局效应 |
| 5 | 2026-11-30T18:53:27Z | p3 洁净收口：从 `97cc2ba4` 建独立工作树 `../lr-clean-base`，全新 target 目录 `target-lr-clean-base`/`target-lr-clean-opt` 交替 3 对；`compare.py` + 分组几何平均写入 RESULTS；清理工作树 | `perf-report/RESULTS-ROUND2.md` 第 5 节；`workflow/final/base.txt`、`workflow/final/opt.txt` | 18 点 × 3/3；目标 −25.0% / −20.7%；全表几何平均 −1.81%；`iter_list` +13.1% 等三处记为布局效应并交叉验证 |
| 6 | 2026-11-30T18:55:42Z | p4 报告与收尾：补全 RESULTS-ROUND2.md（背景、候选处置、适用面、提交口径），PROGRESS 全部标 done，写 `workflow/campaign-done`，运行门禁 | `perf-report/RESULTS-ROUND2.md`、`PROGRESS.md`、`workflow/campaign-done` | `workflow\round-gate.cmd` → 878 passed, 0 failed, exit 0；campaign 完成 |
