# PyO3 第二轮优化结果（Round 2）

> 状态：p2 进行中（每轮一个候选；本文随轮次增量记录）。
> 基线：`longrun/opt2` @ `97cc2ba4`（p2 起点；p0 复核 `cargo test --lib` → 878 passed）。
> 环境：Windows 11，Python 3.14.4，`--offline`，专用 target 目录在仓库外。

## 0. 测量协议

- 基准：`bash workflow/bench.sh <TGT> <OUT> 1`，同一文件分 3 次调用追加，每次 1 轮（每轮 18 个可解析点位）。
- criterion 参数由 `workflow/bench.sh` 固定：`--sample-size 20 --measurement-time 2 --warm-up-time 1`。
- 判定：`python workflow/compare.py <base> <opt>`；取每点 3 轮中位数。
- 接受门槛：目标点中位数改善 ≥ 5%，且同 bench 文件对照点变化在 ±3% 内；亚 5 ns 或 <5% 变化按噪声处理。
- target：基线 `C:/myprogram/code/py03/target-lr-base`，优化 `C:/myprogram/code/py03/target-lr-opt`（互不共享）。

## 1. 逐候选 A/B

### R2-01 3.14 非 limited 恢复 `str` compact-ASCII 字段读快路 — **accept**

- 起点：`97cc2ba4`；实现 commit 紧随本文件同轮提交。
- 改动（调用税，L2 直读）：
  - `pyo3-ffi/src/cpython/unicodeobject.rs`：把 `PyASCIIObject` 的 `state` 位域读取（`PyASCIIObjectState`/`BitfieldUnit` 及 `PyUnicode_IS_ASCII`/`PyUnicode_IS_COMPACT`/`PyUnicode_IS_COMPACT_ASCII`/`_PyUnicode_COMPACT_DATA`）的 cfg 从「排除全部 3.14」放宽为「仅排除 3.14 free-threaded（`Py_GIL_DISABLED`）」。
  - `src/types/string.rs:356-378`：`to_str` 的 compact-ASCII 快路 cfg 同步放宽；data 指针改用 `_PyUnicode_COMPACT_DATA`（`(PyASCIIObject*)+1`），避免 3.14 上 `PyUnicode_DATA` 的跨 DSO 调用。
  - 依据：`C:/Python314/Include/cpython/unicodeobject.h:219-243,280-286,298-301` 显示 3.14 非 free-threaded 的 `state` 位域布局与 3.12/3.13 相同，且这些访问器仍是头文件内联宏；free-threaded 下 `interned` 改为独立字节、布局不同 → 保持排除。
  - 回退：非 ASCII / 非 compact / legacy / limited API / GraalPy / PyPy / 3.14 free-threaded 仍走 `PyUnicode_AsUTF8AndSize`，代码路径未变。
- 测试：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → **878 passed; 0 failed**（与 p0 基线同数）。
- 基线（`workflow/ab/base-R2-01.txt`，3 轮）：`extract_str_extract_success` 8/8/8 ns；`extract_int_extract_success` 4/4/4 ns。
- 优化（`workflow/ab/opt-R2-01.txt`，3 轮）：`extract_str_extract_success` 6/6/6 ns；`extract_int_extract_success` 4/4/4 ns。
- 中位数与判定：

  | 点位 | base (ns) | opt (ns) | delta |
  |---|---:|---:|---:|
  | `extract_str_extract_success`（目标） | 8 | 6 | **−25.0%** |
  | `extract_int_extract_success`（同文件对照） | 4 | 4 | +0.0% |
  | `decimal_via_extract`（旁证，走同一 `&str` 提取） | 73 | 68 | −6.8% |

- 全表其余点位漂移：最大 +2.9%（`dict_get_item`），`tuple_nth` +2.8%、`tuple_nth_back` +1.6%，其余 ≤±4.5%；均在对照口径内。`decimal_via_extract` 的 −6.8% 是快路联动的正向旁证。
- 结论：**accept**。目标点 3/3 轮稳定 8→6 ns（−25.0%），同 bench 对照零漂移。
- 适用面：
  - ✓ CPython 3.12–3.14 非 limited 构建（≤3.13 行为不变，3.14 GIL 构建新增收益）；
  - ✗ limited API（`Py_LIMITED_API`）——保持 `PyUnicode_AsUTF8AndSize`；
  - ✗ 3.14 free-threaded（`Py_GIL_DISABLED`）——位域布局不同，保持原路径；
  - ✗ PyPy / GraalPy——保持原路径。
- 语义等价：快路条件与 CPython 3.14 头文件内联实现同构（`PyUnicode_IS_READY && PyUnicode_IS_COMPACT_ASCII`），`str` 的 ASCII compact 表示满足「字符数 == UTF-8 字节数、数据紧邻对象头」；非 ASCII/异常/非就绪路径不进入快路。`test_py_to_str_utf8` / `test_py_to_str_surrogate` 及全量 878 测试通过。

## 2. 接受 / 拒绝清单（截至目前）

| ID | 候选 | 判定 | 目标点中位变化 | 记录 |
|---|---|---|---|---|
| R2-01 | 3.14 非 limited `str` compact-ASCII 快路 | **accept** | `extract_str_extract_success` −25.0% | 本轮 |

## 3. 最终洁净收口表

（p3 阶段填写：独立 target 交替 3 轮，`workflow/final/base.txt` vs `workflow/final/opt.txt`，含分组几何平均。）

## 4. 复现

```bash
# 基线（p2 起点 97cc2ba4）
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab/base-R2-01.txt 1   # ×3
# 实现后（同一工作区，含 R2-01）
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab/opt-R2-01.txt 1     # ×3
python workflow/compare.py workflow/ab/base-R2-01.txt workflow/ab/opt-R2-01.txt
```
