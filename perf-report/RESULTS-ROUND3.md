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

## 洁净收口

（待 p2）

## 汇总

| 候选 | 目标点 | delta（中位数） | 结论 |
|---|---|---:|---|
| R2-03 | `set_new` | +17.7% | REJECT（回归） |
| R2-04 | `drop_many_objects_multiple_threads` | — | 待判定 |
| R2-05 | `drop_many_objects_multiple_threads` | — | 待判定 |
| R2-09 | `tuple_nth` / `tuple_nth_back` | — | 待判定 |
| R2-10 | `drop_many_objects_multiple_threads` | — | 待判定 |
