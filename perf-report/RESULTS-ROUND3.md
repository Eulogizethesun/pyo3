# Round 3 结果（候选判定与洁净收口）

- 方案：`PLAN3.md`；入口：`PROMPT3.md`
- 基线：`P3_BASE = 2aed844b`（p0）；每轮 A/B 的 base 为当轮 patch 前的 HEAD
- 测量口径：`workflow/bench.sh`（每次 1 轮，重复 3 次追加同一文件）、`workflow/compare.py`、3 轮中位数
- 判定门槛：目标点改善 ≥5%，同 bench 文件独立对照点 ±3%；亚 5% 视为噪声
- 原始数据保留在本地 `workflow/ab3/`（不提交）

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

## 洁净收口

（待 p2）

## 汇总

| 候选 | 目标点 | delta（中位数） | 结论 |
|---|---|---:|---|
| R2-03 | `set_new` | +17.7% | REJECT（回归） |
| R2-04 | `drop_many_objects_multiple_threads` | −5.2%（协议）/ −4.9%（同目录对照） | REJECT（低于门槛 + 快路未触发 + 布局漂移） |
| R2-05 | `drop_many_objects_multiple_threads` | — | 待判定 |
| R2-09 | `tuple_nth` / `tuple_nth_back` | — | 待判定 |
| R2-10 | `drop_many_objects_multiple_threads` | — | 待判定 |
