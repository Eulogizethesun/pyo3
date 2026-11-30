# 第二轮 PyO3 性能优化

目标：在 `perf/report-2026-11` 基线上继续挖掘并验证新的优化，产出可复现的 `perf-report/RESULTS-ROUND2.md`。

约束：

- 禁止 `git push` / 改 remote / 访问 GitHub / 开 MR；只允许本地 commit。
- 不改 `PLAN.md` 与 `perf-report/PERF_REPORT.md` / `METHODOLOGY.md` / `NEXT_OPTIMIZATIONS.md`。
- 已回退的 `call_method` vectorcall 方案不要重做；MR14/17 伪不朽不在范围。
- 只接受能被 bench 点 + 3 轮 A/B 支撑的改动；没有测量就不算完成。
