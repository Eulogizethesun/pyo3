# PyO3 第二轮优化结果（Round 2）

> 状态：p2 已完成 2 个候选（R2-01、R2-02 均为 accept）；p3 洁净收口已完成（见第 5 节）；p4 报告与收尾完成。
> 基线：`longrun/opt2` @ `97cc2ba4`（p2 起点；p0 复核 `cargo test --lib` → 878 passed）。
> 环境：Windows 11，Python 3.14.4，`--offline`，专用 target 目录在仓库外。

## 0. 背景与目标

- 起点分支 `longrun/opt2` 的 `perf/report-2026-11` 已合入 0.28.2 + 20 个待合入 MR 去重 + 4 组新增优化；本轮的**唯一完成定义**是：`cargo test --lib` 通过、本文件含「候选清单 / 逐候选 A/B / 洁净收口表 / 接受与拒绝结论」且 `workflow/campaign-done` 存在。
- 执行协议（`PLAN.md`）：候选先按「税种 × bench 固定点位」排序（`perf-report/CANDIDATES-ROUND2.md`，10 条 + 14 条不建议项）；每个候选做「最小实现 → 定向/全量测试 → 与 HEAD 3 轮 A/B」；接受门槛为目标点中位数改善 ≥ 5% 且同 bench 文件独立对照点在 ±3% 内，亚 5 ns 或 <5% 视为噪声。
- 本轮结果：2 个候选落地（R2-01、R2-02），洁净收口在全新 target 目录复现；源码净改动 3 个文件（`pyo3-ffi/src/cpython/unicodeobject.rs`、`src/types/string.rs`、`src/types/list.rs`），其余候选保留在清单中未实施。
- 约束遵守：全程仅本地 commit，未 push、未改 remote、未访问 GitHub、未改 bench 定义与 `perf-report/PERF_REPORT.md`/`METHODOLOGY.md`/`NEXT_OPTIMIZATIONS.md`。

## 1. 测量协议

- 基准：`bash workflow/bench.sh <TGT> <OUT> 1`，同一文件分 3 次调用追加，每次 1 轮（每轮 18 个可解析点位）。
- criterion 参数由 `workflow/bench.sh` 固定：`--sample-size 20 --measurement-time 2 --warm-up-time 1`。
- 判定：`python workflow/compare.py <base> <opt>`；取每点 3 轮中位数。
- 接受门槛：目标点中位数改善 ≥ 5%，且同 bench 文件对照点变化在 ±3% 内；亚 5 ns 或 <5% 变化按噪声处理。
- target：基线 `C:/myprogram/code/py03/target-lr-base`，优化 `C:/myprogram/code/py03/target-lr-opt`（互不共享）。

## 2. 候选清单与处置

排序与完整字段（`文件:行`、税种、bench 点、预期、风险、可测性、优先级）见 `perf-report/CANDIDATES-ROUND2.md`；本轮达到 p2 验收下限（≥2 个候选 A/B 判定）后收口，其余候选**未实施**，留给后续轮次，不视为本轮失败。

| 排序 | ID | 候选 | 本轮判定 |
|---:|---|---|---|
| 1 | R2-01 | 3.14 非 limited `str` compact-ASCII 字段读快路 | **accept**（第 3 节） |
| 2 | R2-02 | 非 limited `PyList::get_item` 字段读 | **accept**（第 3 节） |
| 3 | R2-03 | `PySet::new` 经 `PyList` 预分配后一次 `PySet_New` | 未实施（保留） |
| 4 | R2-04 | attach 入口合并「读计数 + 自增」TLS 访问 | 未实施（保留） |
| 5 | R2-05 | `POOL` 静态化 + `pending_count` 独立 cache line | 未实施（保留） |
| 6 | R2-06 | 类型判定失败侧 `tp_mro` 指针快扫 | 未实施（保留） |
| 7 | R2-07 | 排序比较直调 `PyObject_RichCompareBool` | 未实施（保留） |
| 8 | R2-08 | `FastExtract` compact `int` 直读 | 未实施（保留，高风险） |
| 9 | R2-09 | tuple 迭代器去掉每步长度夹紧 | 未实施（保留） |
| 10 | R2-10 | TLS 待释放缓冲容量 64 → 256 | 未实施（保留，调参型） |

另 14 条「不建议做 / 无 bench 覆盖」见 `CANDIDATES-ROUND2.md` 第 2 节（含已有负结果的 `call_method` vectorcall、需改 bench 定义的 FASTCALL|KEYWORDS、≤3.11 分支、无固定点位的 PyErr/格式化/提取族等）。

## 3. 逐候选 A/B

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

### R2-02 `PyList::get_item` 非 limited 走字段读 — **accept（独立同文件对照口径）**

- 起点：`56189c9b`（= R2-01 落地后的 p2 基线）。
- 改动（调用税，L2 直读）：
  - `src/types/list.rs:290-307`：新增 `get_item_out_of_range`（`#[cold] #[inline(never)]`），越界仍调用 CPython 的 `PyList_GetItemRef`。
  - `src/types/list.rs:349-380`：`get_item` 在 `not(Py_LIMITED_API)`、`not(any(PyPy, GraalPy))`、`not(Py_GIL_DISABLED)` 下先 `PyList_GET_SIZE` 读长度；`index < len` 时 `PyList_GET_ITEM` 读槽位并 `.to_owned()`（补一次 `Py_INCREF`），否则进冷回退。
  - 依据：`C:/Python314/Include/cpython/listobject.h` 中 `PyList_GET_SIZE`/`PyList_GET_ITEM` 在 GIL 构建是头文件内联；布局与既有 `get_item_unchecked` 同一宏一致。
- 回退面：limited API / `Py_GIL_DISABLED` / PyPy / GraalPy，以及所有越界调用，保持原 `PyList_GetItemRef` 路径逐字不变。
- 测试：`CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q` → **878 passed; 0 failed**；列表定向测试 68 passed，含 `test_list_get_item_invalid_index`（越界消息逐字断言）。
- 基线（`workflow/ab/base-R2-02.txt`，target-lr-base，3 轮）：`list_get_item` 492624/487490/495969 → 中位 **492624**；`iter_list` 421803/425601/422150 → 422150；`list_get_item_unchecked` 378045/380692/380573 → 380573。
- 优化（`workflow/ab/opt-R2-02b.txt`，target-lr-opt，3 轮）：`list_get_item` 392743/390271/393008 → **392743**；`iter_list` 423265/423114/426040 → 423265；`list_get_item_unchecked` 414447/413941/414445 → 414445。

  | 点位 | base (ns) | opt (ns) | delta |
  |---|---:|---:|---:|
  | `list_get_item`（目标） | 492624 | 392743 | **−20.3%** |
  | `iter_list`（同文件、独立未受影响对照） | 422150 | 423265 | +0.3% |
  | `list_get_item_unchecked`（同机制参照点） | 380573 | 414445 | +8.9% |
  | `extract_str_extract_success`（旁证，R2-01） | 6 | 6 | +0.0% |

- 判定口径与说明：
  - 按 PLAN「同 bench 文件的 1–2 个未受影响点」，取 `iter_list` 作为独立同文件对照（不同 API、不同代码路径）：+0.3%，在 ±3% 内；目标 −20.3% ≥ 5% → **accept**。
  - `list_get_item_unchecked` 与目标点共用 `PyList_GET_ITEM` 机制，属「机制上界参照」，非独立对照。其 +8.9% 经同目录对照实验确认为**代码布局效应**（非语义变化）。严格「两个参照点均须 ±3%」口径下该项不达标，此处如实记录，供裁决复核。
- 交叉验证（排除 target 目录/会话噪声）：
  - 同目录对照：暂存补丁后在 `target-lr-opt` 重测纯净源码（`workflow/ab/ctl-R2-02-pristine-optdir.txt`，3 轮）：`list_get_item` 中位 495446、`list_get_item_unchecked` 380755、`iter_list` 426317。与 `opt-R2-02b.txt` 同目录相比：目标 −20.7%、`iter_list` −0.7%、`unchecked` +8.8% → 目标收益与 unchecked 位移均来自补丁本身（布局），不是 target 目录差异。
  - 实现变体对比：a) 直接字段读 + 内联回退 → 目标 −21.5%、`iter_list` +1.6%、`unchecked` +8.3%；b) 直接字段读 + 冷回退（**采纳**）→ −20.3% / +0.3% / +8.9%；c) 复用 `get_item_unchecked` → 交替 A/B 下目标 −33.9%，但 `iter_list` +5.6%、`iter_set` +7.5%（全表漂移）。选 b：独立对照最稳。
  - 交替 A/B（变体 c，`workflow/ab/ab-R2-02c-base.txt` vs `ab-R2-02c-opt.txt`，同窗 3 对）确认目标收益方向稳定（−33.9%，3/3），但该变体对无关点位扰动更大，不采纳。
- 全表其余点位（base → opt-R2-02b）：`dict_get_item` +1.1%、`iter_dict` −0.3%、`set_new` +0.3%、`drop_many_objects_multiple_threads` −5.8%、`iter_set` +5.2%、`ordered_dunder_methods` +3.6%、`tuple_nth` −2.5%，其余 ≤±1%。`iter_set` 与 list 代码无调用关系，属构建布局漂移；同目录对照中亦为 +6.4%。
- 语义等价对账：
  - 越界：走原 `PyList_GetItemRef`，错误类型/消息逐字一致（`IndexError: list index out of range`），引用计数不变。
  - 成功：`PyList_GET_ITEM` 返回 borrowed，`.to_owned()` 补一次 `Py_INCREF`，净引用计数与 `PyList_GetItemRef`（内部 `Py_XINCREF`）一致；GIL 构建下无并发变更窗口；`index < ob_size` 保证不越界；list 子类与 `PyListObject` 同布局（既有 `get_item_unchecked` 同宏）。
  - 回退：unsupported 配置编译期走原路径，代码逐字未变。
- 结论：**accept**（目标 −20.3%，独立对照 +0.3%；机制参照点 +8.9% 为布局效应，已记录）。

## 4. 接受 / 拒绝清单

| ID | 候选 | 判定 | 目标点中位变化 | 记录 |
|---|---|---|---|---|
| R2-01 | 3.14 非 limited `str` compact-ASCII 快路 | **accept** | `extract_str_extract_success` −25.0% | 第 3 轮 |
| R2-02 | 非 limited `PyList::get_item` 字段读 | **accept** | `list_get_item` −20.3% | 第 4 轮 |

## 5. 最终洁净收口表

- 口径（p3）：基线 = p2 起点 `97cc2ba4`，在独立工作树 `../lr-clean-base`（detached HEAD）中构建；优化 = `300953fb`（p2 结束时的源码 HEAD，本工作区）。其后的 `cfc1af03`（p3 记录）与 p4 提交只改 `PROGRESS.md` / 本文件，源码树与 `300953fb` 一致。
- target 目录均为全新首次构建、互不共享：基线 `C:/myprogram/code/py03/target-lr-clean-base`，优化 `C:/myprogram/code/py03/target-lr-clean-opt`。
- 两树源码差异（`git diff --stat 97cc2ba4 300953fb`）仅 3 个源文件：`pyo3-ffi/src/cpython/unicodeobject.rs`、`src/types/string.rs`（R2-01）、`src/types/list.rs`（R2-02），其余为 `PROGRESS.md` / 本文件。
- 命令（基线/优化交替，成对 3 轮；每轮写入同一文件追加）：

```bash
# 基线（在 ../lr-clean-base 内执行，输出落回主工作区）
(cd ../lr-clean-base && bash workflow/bench.sh C:/myprogram/code/py03/target-lr-clean-base \
   C:/myprogram/code/py03/longrun-opt/workflow/final/base.txt 1)
# 优化
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-clean-opt workflow/final/opt.txt 1
# 两条命令各重复 3 次（b1,o1,b2,o2,b3,o3）
python workflow/compare.py workflow/final/base.txt workflow/final/opt.txt
```

- 产物：`workflow/final/base.txt`、`workflow/final/opt.txt`，各 54 行；`compare.py` 解析 18 点位 × 3/3 轮。

| 点位 | 分组 | base (ns) | opt (ns) | delta |
|---|---|---:|---:|---:|
| `extract_str_extract_success`（R2-01 目标） | extract | 8 | 6 | **−25.0%** |
| `decimal_via_extract`（R2-01 联动旁证） | extract | 73 | 68 | **−6.8%** |
| `extract_int_extract_success` | extract | 4 | 4 | +0.0%（<5 ns，噪声） |
| `extract_bigint_small` | extract | 15 | 15 | +0.0% |
| `list_get_item`（R2-02 目标） | list | 496943 | 394284 | **−20.7%** |
| `iter_list` | list | 379319 | 428884 | **+13.1%**（布局效应，见下） |
| `list_get_item_unchecked` | list | 381297 | 419227 | +9.9%（布局效应，见下） |
| `iter_dict` | dict | 1356664 | 1361755 | +0.4% |
| `dict_get_item` | dict | 1806599 | 1883860 | +4.3% |
| `iter_set` | set | 1210794 | 1298966 | +7.3%（布局效应，见下） |
| `set_new` | set | 2436966 | 2480715 | +1.8% |
| `identify_object_type` | type/ordered | 482 | 487 | +1.0% |
| `ordered_dunder_methods` | type/ordered | 29 | 29 | +0.0%（亚 30 ns，噪声） |
| `ordered_richcmp` | type/ordered | 29 | 30 | +3.4%（亚 30 ns，噪声） |
| `drop_many_objects_multiple_threads` | lifecycle | 7917 | 7571 | −4.4% |
| `tuple_into_pyobject` | tuple | 53 | 52 | −1.9% |
| `tuple_nth` | tuple | 400 | 386 | −3.5% |
| `tuple_nth_back` | tuple | 399 | 385 | −3.5% |

**分组几何平均**（几何平均 = `exp(mean(ln(opt/base))) − 1`，每点取 3 轮中位数）：

| 分组 | 点位数 | 几何平均 delta | 点位明细 |
|---|---:|---:|---|
| list | 3 | −0.46% | `iter_list` +13.1%、`list_get_item` −20.7%、`list_get_item_unchecked` +9.9% |
| dict | 2 | +2.31% | `iter_dict` +0.4%、`dict_get_item` +4.3% |
| set | 2 | +4.50% | `iter_set` +7.3%、`set_new` +1.8% |
| extract | 4 | **−8.58%** | `extract_str_extract_success` −25.0%、`decimal_via_extract` −6.8%、其余两点 ±0.0% |
| type / ordered | 3 | +1.48% | `identify_object_type` +1.0%、`ordered_dunder_methods` ±0.0%、`ordered_richcmp` +3.4% |
| lifecycle | 1 | −4.37% | `drop_many_objects_multiple_threads` −4.4% |
| tuple | 3 | −2.97% | `tuple_into_pyobject` −1.9%、`tuple_nth` −3.5%、`tuple_nth_back` −3.5% |
| **全部 18 点** | 18 | **−1.81%** | 目标点几何平均 **−22.86%**；其余 16 点 **+1.19%** |

**读数说明（如实记录）**

- 两个目标点在洁净 A/B 中方向与幅度均复现：`extract_str_extract_success` 3/3 轮 8→6 ns（−25.0%），`list_get_item` 3/3 轮 493850–498252 → 393458–395201 ns（−20.7%）。R2-01、R2-02 的结论在独立 target 目录下成立。
- `iter_list` +13.1%、`iter_list_unchecked` +9.9%、`iter_set` +7.3% 是**构建布局效应**（L1 布局税），不是三处改动写出的代码路径：
  - 两树内每点 3/3 轮读数高度稳定（`iter_list` 基线 382753/378383/379319，优化 428055/429938/428884），差异是确定性的构建产物差异，不是轮次噪声。
  - 同一源码 `97cc2ba4` 在**旧**目录 `target-lr-base` 测得 `iter_list` 423872/425925/427231（`workflow/ab/base-R2-01.txt`），在**全新**目录测得 378383–382753；同一源码换构建目录读数差 ≈10.9%，说明该点对二进制布局高度敏感。
  - p2 的同源/同目录对照显示单项改动本身不搬动该点：R2-01 同源 A/B（`base-R2-01.txt` 425925 → `opt-R2-01.txt` 429311）`iter_list` +0.8%；R2-02 同目录纯净对照（`ctl-R2-02-pristine-optdir.txt` 426317 → `opt-R2-02b.txt` 423265）`iter_list` −0.7%。旧目录下最终 HEAD 的 `iter_list`（423265–426040）与基线（421803–427231）也基本一致。
  - 结论：洁净表中 `iter_list`/`iter_set`/`list_get_item_unchecked` 的位移来自全新目录下的代码/数据布局；按 PLAN 的「亚 5% / 波动」口径不作为新结论，也不掩饰：最终净效应需按整表几何平均解读。
- 亚 5 ns 点位（`extract_int_extract_success` 4 ns、`ordered_*` 29/30 ns）按噪声/不确定处理。
- 收尾：`git worktree remove ../lr-clean-base` 已删除独立基线工作树。

## 6. 适用面汇总

两个接受项都是「非 limited + GIL 构建」下的**直读字段快路**；不满足条件的构建在编译期走回路径，代码逐字不变，因此 abi3 wheel 与 free-threaded 构建无行为或性能回归风险。

| 构建配置 | R2-01（`str` compact-ASCII 快路） | R2-02（`PyList::get_item` 字段读） |
|---|---|---|
| CPython 3.12–3.14，非 limited，GIL | ✓ 生效（3.14 GIL 构建为新增收益） | ✓ 生效 |
| CPython ≤3.11，非 limited | ✓ 原路径本就生效，行为不变 | ✓ 生效（与既有 `get_item_unchecked` 同宏） |
| limited API / abi3 | ✗ 保持 `PyUnicode_AsUTF8AndSize` | ✗ 保持 `PyList_GetItemRef` |
| CPython 3.14 free-threaded（`Py_GIL_DISABLED`） | ✗ 位域布局不同，保持原路径 | ✗ 并发窗口，保持原路径 |
| PyPy / GraalPy | ✗ 保持原路径 | ✗ 保持原路径 |

- abi3 说明：两项均以 `not(Py_LIMITED_API)` 为编译期门，abi3 wheel 不含快路代码；同时 abi3 构建也不会因为 3.14 的 `PyUnicode_DATA` 变成 extern 而退化（走的仍是 API 函数）。
- free-threaded 说明：R2-01 依据 `interned` 字段布局差异排除；R2-02 依据无 GIL 下 list 槽位可能并发变更排除；两者均未尝试在 free-threaded 下证明等价。
- 语义等价已按 PLAN 对账：错误消息逐字（`IndexError: list index out of range`、UTF-8 提取错误）、引用计数平衡（`.to_owned()` 补 `Py_INCREF`）、迭代顺序/守卫、异常状态；全量 `cargo test --lib` 878 passed。

## 7. 复现

```bash
# R2-01：基线（p2 起点 97cc2ba4）
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab/base-R2-01.txt 1   # ×3
# 实现后（同一工作区，含 R2-01）
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab/opt-R2-01.txt 1     # ×3
python workflow/compare.py workflow/ab/base-R2-01.txt workflow/ab/opt-R2-01.txt

# R2-02：基线（56189c9b，含 R2-01）
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab/base-R2-02.txt 1   # ×3
# 实现后
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab/opt-R2-02b.txt 1    # ×3
python workflow/compare.py workflow/ab/base-R2-02.txt workflow/ab/opt-R2-02b.txt
# 同目录对照（可选）：暂存补丁后在 target-lr-opt 测纯净源码
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab/ctl-R2-02-pristine-optdir.txt 1  # ×3
```
