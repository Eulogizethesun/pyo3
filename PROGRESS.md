# PROGRESS

- plan: `PLAN.md`
- Updated: 2026-11-30T16:34:07Z

## Phases

| Phase | 名称 | Wave | 状态 | 验证结果 | 备注 |
|---|---|---|---|---|---|
| p0 | 基线复核 | W0 | done | `CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → 878 passed; 0 failed；`workflow/baseline/head.txt` 18 点位 × 3 轮 = 54 行 | 起点 = perf/report-2026-11 |
| p1 | 候选分诊 | W1 | in-progress | | ≥10 候选，排序 |
| p2 | 实现与单点验证 | W2 | pending | | 每轮一个候选 |
| p3 | 洁净收口 | W3 | pending | | 独立 target 目录 |
| p4 | 报告与收尾 | W4 | pending | | 写 campaign-done |

## Stages

| # | Stage | 状态 | 证据 | Next |
|---|---|---|---|---|
| 1 | p0：测试 + 基线 | done | 测试 878 passed（target-longrun-gate）；基线 `workflow/baseline/head.txt`（`bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/baseline/head.txt 1` × 3 次追加），每点 3 轮 | p1 |
| 2 | p1：候选分诊 | in-progress | | 读 `perf-report/NEXT_OPTIMIZATIONS.md`、`PERF_REPORT.md` 与源码/bencher，产出 `perf-report/CANDIDATES-ROUND2.md`（≥10 条：`文件:行`、税种、bench 点、预期、风险、可测性、优先级；另列不建议做项） |

## 备注

- 本轮修复 `workflow/compare.py`：原正则要求行内带 bench 二进制名前缀（`bench_list test iter_list ...`），与现行 `workflow/bench.sh` 输出的 `test ...` 行不匹配，解析结果为空。改为前缀可选后，`python workflow/compare.py workflow/baseline/head.txt workflow/baseline/head.txt` 正确解析 18 点位、每点 3/3，delta 全部 +0.0%。
- 基线中位（ns/iter，3 轮）：`iter_list` 454964、`list_get_item` 529325、`iter_dict` 1446252、`dict_get_item` 1903386、`iter_set` 1307007、`set_new` 2625403、`identify_object_type` 501、`ordered_dunder_methods` 30、`ordered_richcmp` 31、`drop_many_objects_multiple_threads` 8602、`tuple_nth` 398、`tuple_into_pyobject` 54、`extract_str_extract_success` 9、`extract_int_extract_success` 4、`decimal_via_extract` 74、`extract_bigint_small` 16；另 bench.sh 过滤前缀顺带命中 `list_get_item_unchecked` 405723、`tuple_nth_back` 400。

## 轮次日志

| 轮次 | 时间 | 动作 | 产出 | 结果 |
|---|---|---|---|---|
| 1 | 2026-11-30T16:34:07Z | p0 基线复核：门禁测试 + `target-lr-base` 三轮基线 + 修复 compare.py 解析 | `workflow/baseline/head.txt`（54 行）、`workflow/compare.py` | 878 passed；基线每点 3 轮；compare.py 解析 18 点 × 3/3 |
