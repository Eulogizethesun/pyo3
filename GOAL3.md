# Round 3：消化第二轮剩余候选

在 `longrun/opt2` 当前 HEAD（已含 R2-01/R2-02 与第二轮报告）之上，判定第二轮候选清单里剩余 5 个候选：

- R2-03 `PySet::new` 预分配构造（目标 `set_new`）
- R2-04 attach 入口合并 TLS 读+自增（目标 `drop_many_objects_multiple_threads`）
- R2-05 `POOL` 静态化 + `pending_count` 独立 cache line（同上）
- R2-09 tuple 迭代器去掉每步长度夹紧（`tuple_nth` / `tuple_nth_back`）
- R2-10 TLS 待释放缓冲容量 64 → 256（`drop_many_objects_multiple_threads`）

每个候选：最小实现 → 测试 → 与当前 HEAD 做 3 轮 A/B → accept 或 revert；记录到 `perf-report/RESULTS-ROUND3.md`。

完成定义：5 个候选全部有 accept/reject 结论；`cargo test --lib` 绿；`RESULTS-ROUND3.md` 含最终洁净 A/B；`workflow/campaign-done3` 存在。

约束：禁止 push/改 remote/访问 GitHub；不改 `PLAN3.md`、`PROMPT3.md` 与第二轮报告文件；只本地 commit。
