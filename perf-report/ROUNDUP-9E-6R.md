# PyO3 优化点汇总：9 个有效 + 6 个被拒

> 基线：PyO3 0.28.2 + 上游 20 个待合入 MR 去重后的 13 项（`best-20pr`，878 tests）。
> 本轮工作分支：`longrun/opt2`（含 Round 1 的 4 组优化 + Round 2 的 2 个接受项；Round 3 无源码改动）。
> 详细过程报告：`perf-report/PERF_REPORT.md`、`RESULTS-ROUND2.md`、`RESULTS-ROUND3.md`、`NPU-ARM64-VALIDATION.md`；原始数据在 `perf-report/bench-data/` 与 `perf-report/npu-data/`。

## 0. 口径与测量

- 全部是 **pyo3-benches 微基准（criterion bencher，ns/iter）**，不是应用端到端指标。
- 每点 3 轮交替、取中位数；参数固定 `--sample-size 20 --measurement-time 2 --warm-up-time 1`。
- 两个平台：
  - **x86 本地**：Windows 11，i7-8700，Python 3.14.4，rustc 1.95.0。
  - **aarch64**：openEuler 22.03，640 核共享机（load 40–115），Python 3.14.10（GIL 构建），rustc 1.100.1。
- 已知噪声：同一份源码在不同构建目录编出的二进制，个别微基准可差 10–40%（代码布局/内联差异）；因此只把「目标点 + 同文件对照」作为结论，亚 5 ns 或 <5% 的变化按噪声处理。

---

## 一、9 个有效优化点

### 1. `#[inline]` 审计（容器/迭代器/字符串/bytes/整数构造）

- **问题**：bench 是独立 crate 且无 LTO；`list.len`、`dict_len`、`get_item`、`PyIterator::next`、`to_str`、`as_bytes`、owned 整数 `into_pyobject` 等具体类型函数没有 `#[inline]`，MIR 不导出，跨 crate 每步都多一次真实调用。
- **改动**：给 `src/types/list.rs` 的 `len/get_item/iter/iter_extract`、`src/types/dict.rs` 的 `len/dict_len`、`src/types/tuple.rs` 的 `len`、`src/types/iterator.rs` 的 `next`、`src/types/string.rs` 的 `to_str/to_cow/to_string_lossy` 与 `new`、`src/types/bytes.rs` 的 `as_bytes/new`、`src/conversions/std/num.rs` 的 owned `into_pyobject` 补 `#[inline]`。
- **语义**：纯属性，无行为变化。
- **测量**：
  - x86：`iter_list` −11.5%，`list_get_item` −10.9%，`tuple_into_pyobject` −17.6%，`bytes_new_small` 4→3 ns；洁净构建累计 `iter_list` −19.1%、`list_get_item` −24.5%。
  - aarch64（Round 1 累计）：`iter_list` −32.2%，`list_get_item` −21.8%，`tuple_nth` −10.7%，`tuple_into_pyobject` −7.1%。
- **适用面**：所有构建（含 abi3）。

### 2. 3.14 非 limited 的 `Py_TYPE` 恢复字段直读（并复活 L1 精确类型快路）

- **问题**：CPython 3.14 只在 **limited API** 把 `Py_TYPE` 变成函数；非 limited 仍是 `ob->ob_type` 字段读。但 `pyo3-ffi` 对 `Py_3_14` 一律走 extern，导致 3.14 上所有 `Py_IS_TYPE`、`*_Check`、cast 的类型判定都多一次 DLL 调用；MR16 的精确类型指针快路也被 `#[cfg(not(Py_3_14))]` 关掉。
- **改动**：`pyo3-ffi/src/object.rs` 的 `Py_TYPE` 内联条件改为 `any(not(Py_3_14), not(Py_LIMITED_API))`，extern 只留给 `all(Py_3_14, Py_LIMITED_API)`；`src/types/mod.rs` 的 `is_type_of` 快路改用同一条件。
- **语义**：非 limited 下与 CPython 头文件逐字同构；limited API 保持函数调用。
- **测量**：`identify_object_type` x86 −4.9%~−6.2%，aarch64 −7.7%；连带 `iter_list`/`iter_dict` 等类型判定密集点改善。
- **适用面**：CPython 非 limited + GIL；abi3 不生效。

### 3. set / frozenset 直接迭代（`_PySet_NextEntry`）

- **问题**：`BoundSetIterator` 原来只是 `PyIterator` 的包装：每次 `iter()` 分配一个 Python `set_iterator` 对象，每项一次 `tp_iternext` + `PyIter_Next` + incref。
- **改动**：`src/types/set.rs` / `frozenset.rs` 在 CPython 非 limited、非 free-threaded 下直接走表（`pos`/`remaining`/`used`），保持 CPython 的尺寸守卫与 panic 语义；`ExactSizeIterator::len` 用 `remaining`，不再走 `PyObject_LengthHint`。limited / PyPy / GraalPy / free-threaded 保留原路径。
- **测量**：`iter_set` x86 单批 −7.0%，洁净累计 −17.8%，aarch64 −7.8%。
- **适用面**：非 limited + GIL。

### 4. Decimal 跳过不可能的 int 探测

- **问题**：`Decimal::extract` 先 `extract::<i64>()`；`Decimal` 没有 `__index__`，即使最终成功，也让 CPython 在内部构造一个 TypeError 再被 pyo3 的冷路径清掉。
- **改动**：`src/conversions/rust_decimal.rs` 先用 `is_not_indexable`（`num.rs` 的 slot 探测）判断；不可索引就直接走字符串路径。
- **测量**：`decimal_via_extract` x86 −77.7%~−80.6%，aarch64 −70.3%。
- **适用面**：所有构建。

### 5. BigInt / BigUint 小值直接构造

- **问题**：`BigInt/BigUint` 提取即使是很小的整数，也走 `_PyLong_NumBits` + `_PyLong_AsByteArray` + `Vec` 分配 + endian 回写。
- **改动**：`src/conversions/num_bigint.rs` 先 `PyLong_AsLongLongAndOverflow`；不溢出时 `BigInt::from(i64)`；BigUint 对非负值 `BigUint::from(u64)`；大数/负数保持原路径与错误语义。
- **测量**：`extract_bigint_small` x86 −79.5%~−82.4%，aarch64 −70.6%；big/huge 点 −2~−4%。
- **适用面**：非 limited（cfg `not(Py_LIMITED_API)`）。

### 6. R2-01：3.14 非 limited 的 `str` compact-ASCII 快路

- **问题**：MR19 的 `to_str` 快路在 3.14 被 `not(Py_3_14)` 关闭，3.14 上每次 ASCII 提取都走一次跨 DSO 的 `PyUnicode_AsUTF8AndSize`。
- **改动**：`pyo3-ffi/src/cpython/unicodeobject.rs` 把 `PyASCIIObject` 位域读取/访问器的 cfg 从「排除全部 3.14」放宽为「仅排除 3.14 free-threaded」；`src/types/string.rs` 的快路在 3.14 GIL 构建生效，data 用 `_PyUnicode_COMPACT_DATA`（`PyASCIIObject* + 1`）。
- **依据**：`Python314/Include/cpython/unicodeobject.h` 中非 free-threaded 的 `state` 位域布局与 3.12/3.13 相同，访问器仍是内联宏；free-threaded 下 `interned` 布局不同，保持排除。
- **测量**：`extract_str_extract_success` x86 长跑 −25.0%、独立复核 −33.3%，aarch64 **−40.0%**；`decimal_via_extract` 联动 −6.8%~−13.2%。
- **适用面**：CPython 3.12–3.14 非 limited + GIL；abi3 / free-threaded 不生效。

### 7. R2-02：非 limited `PyList::get_item` 字段读

- **问题**：每次取项一次跨 DSO 的 `PyList_GetItemRef`（内部越界检查 + incref + 返回 owned）。
- **改动**：`src/types/list.rs` 在非 limited、非 free-threaded、非 PyPy/GraalPy 下先 `PyList_GET_SIZE` 读长度，`index < len` 时 `PyList_GET_ITEM` + `to_owned()`（补一次 `Py_INCREF`）；越界走 `#[cold]` 回退到原 `PyList_GetItemRef`，错误文本与引用计数逐字不变。
- **测量**：`list_get_item` x86 长跑 −20.3%、独立复核 −21.0%，aarch64 −9.3%；同文件对照 `iter_list` x86 独立复核 −8.9%（长跑另一构建 +13.1%，属布局噪声）、aarch64 +1.5%。
- **适用面**：非 limited + GIL；abi3 / free-threaded 不生效。

### 8. `is_truthy` 的 True/False/None 指针快路

- **问题**：比较结果的真值化每次都调一次 `PyObject_IsTrue`，而结果绝大多数就是 `True`/`False`/`None`。
- **改动**：`src/types/any.rs` 在 FFI 之前先做 `ptr == Py_True()/Py_False()/Py_None()` 判断。
- **语义**：与 `PyObject_IsTrue` 的三条前置分支逐字一致。
- **测量**：`ordered_dunder_methods` / `ordered_richcmp` x86 −5.9% / −5.9%（洁净构建 −5.9% / −2.9%），aarch64 `ordered_richcmp` −3.8%。
- **适用面**：所有构建。

### 9. 引用池 drain 复用 `Vec` 容量（`restore_spare`）

- **问题**：drain 时 TLS 为空、全局池非空，`swap` 把池的带容量 `Vec` 换进 batch，池变 cap=0；若 `took_from_tls=false`，batch 直接 drop，导致每个 flush→drain 周期一次 malloc+free。
- **改动**：`src/internal/state.rs` 在池 drain 后把空 batch 还回池（`restore_spare`），下一轮 flush 复用容量。
- **测量**：`drop_many_objects_multiple_threads` x86 单批 −16.9%、洁净构建 −2.7%；aarch64 Round 1 累计 −12.8%。**归因较弱**：不同构建/负载下波动大，不作为硬结论。
- **适用面**：所有构建。

---

## 二、6 个被拒候选（实测无效或负收益）

| 候选 | 机制 | 实测 | 结论/原因 |
|---|---|---|---|
| `call_method(.., Some(kwargs))` 走 `PyObject_VectorcallMethod` | 避免 getattr 产生绑定方法对象 | x86 **+10.8%**；补 kwnames 驻留后 **+15.2%** | 回退。每次仍要建 stack `Vec` + kwnames tuple、5 对 refcount；驻留还要查 intern 表，收益抵不过 |
| R2-03 `PySet::new` 预分配 | 先 `PyList` 收集再一次 `PySet_New` | x86 **+17.7%**（`set_new`） | 拒绝。多一次 10 万元素 list 分配 + 10 万次 incref/decref + 二次遍历 |
| R2-04 attach 合并 TLS 读+自增 | `try_attach` 读到的 count 传给 `assume` | −5.2%（协议）/ −4.9%（同目录对照），低于 5% 门槛；该 bench 忙等循环计数为 0，快路未触发 | 拒绝，无源码改动 |
| R2-05 `POOL` 静态化 + `pending_count` 独立 cache line | 去掉 OnceLock、避免同线竞争 | +1.9% | 拒绝。窗口由 GIL/线程同步主导，效应不可观测 |
| R2-09 tuple 迭代去每步长度夹紧 | 元组不可变，去掉 `min(len)` | `tuple_nth` **+7.6%**、`nth_back` +2.8~3.9% | 拒绝（回归）。如需 `index+n` 回绕的正确性修复，应单独以正确性目标评估 |
| R2-10 TLS 待释放缓冲 64 → 256 | 调大批量阈值 | +1.0% | 拒绝，低于门槛 |

---

## 三、其他产出

- **1 个正确性修复**：`py_format!` 两个分支各展开一次 `format_args!`，非静态格式串的参数会被求值两遍；已改为只求值一次。性能持平，不计入上面的 9 个。
- **2 个已并入但未单独量化**：`PyBytes::new_with` 写侧改 `PyBytes_AS_STRING` 宏读；set/frozenset `len` 改 `PySet_GET_SIZE` 字段读。
- **3 个尚未判定的候选**（中高风险，未实施）：R2-06 `PyType_IsSubtype` 失败侧 `tp_mro` 快扫；R2-07 排序比较直调 `PyObject_RichCompareBool`；R2-08 `FastExtract` 对 compact int 直读数字。
- **更早的候选清单**：`perf-report/NEXT_OPTIMIZATIONS.md`（Tier A/B/C，约 20 条），以及第二轮分诊的 10 条 + 14 条不建议项（`CANDIDATES-ROUND2.md`）。

## 四、适用面总表

| 构建配置 | 1 inline | 2 Py_TYPE | 3 set 迭代 | 4 Decimal | 5 BigInt | 6 R2-01 | 7 R2-02 | 8 is_truthy | 9 池容量 |
|---|---|---|---|---|---|---|---|---|---|
| CPython 3.12–3.14 非 limited GIL | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| CPython ≤3.11 非 limited | ✓ | ✓（3.14 才需要） | ✓ | ✓ | ✓ | ✓（原路径） | ✓ | ✓ | ✓ |
| abi3 / limited API | ✓ | ✗ | ✗ | ✓ | ✗ | ✗ | ✗ | ✓ | ✓ |
| 3.14 free-threaded | ✓ | ✓（字段读） | ✗ | ✓ | ✓ | ✗ | ✗ | ✓ | ✓ |
| PyPy / GraalPy | ✓ | ✗ | ✗ | ✓ | ✓ | ✗ | ✗ | ✓ | ✓ |

## 五、复现

```bash
# x86 本地（两棵树各自全新 CARGO_TARGET_DIR）
cd pyo3-benches
cargo bench --offline --manifest-path Cargo.toml --bench bench_list -- \
  --output-format bencher --sample-size 20 --measurement-time 2 --warm-up-time 1 iter_list

# aarch64（NPU 机）
export PYO3_PYTHON=/home/zzp/miniconda/bin/python3.14
export LD_LIBRARY_PATH=/home/zzp/miniconda/lib
cd /root/pyo3-verify/<tree>
bash workflow/bench.sh /root/pyo3-verify/target-<tree> <out>.txt 1   # ×3
python workflow/compare.py <base>.txt <opt>.txt
```

> 关键教训：**不要共用 `CARGO_TARGET_DIR`**；同一 target 目录会串用 `pyo3-ffi` 产物并放大布局差异，制造假编译错误与假性能差异。
