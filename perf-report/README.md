# perf-report

本目录是 2026-11 的 PyO3 性能优化实验报告与原始数据。

- `PERF_REPORT.md` —— 主报告（背景、方法、本轮改动、洁净构建 A/B 结果、适用面、复现）
- `METHODOLOGY.md` —— "去税"方法论（8 类税、七步法、L0–L8 阶梯）
- `NEXT_OPTIMIZATIONS.md` —— 未实施/待验证的后续优化候选
- `bench-data/` —— criterion bencher 原始输出（`fin5_*` 为洁净 A/B；`b1_*`/`b2_*`/`b3_*`/`b5_*` 为分批）
- `additional-optimizations.patch` —— `best-20pr..opt-final` 的完整新增改动
- `additional-optimizations.stat.txt` —— 改动统计（16 files, +294/−38）

代码分支：`perf/opt-final`；基线分支：`best-20pr`。
