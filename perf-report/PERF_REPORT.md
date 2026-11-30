# PyO3 性能优化实验报告（2026-11）

> 对象：PyO3 0.28.2（gitcode 镜像 `xuanwu/PyO3` 的 `ai_data` 分支 + 20 个待合入 MR）
> 本分支：`perf/report-2026-11`（代码在 `perf/opt-final`，本报告与原始数据在 `perf-report/`）
> 环境：Windows 10/11，i7-8700（6C12T），Python 3.14.4，rustc 1.95.0
> 说明：本仓库是实验 fork，**不代表上游结论**；所有"本轮实测"均在本机完成，上游 20 个 MR 的数字来自其提交信息（作者自述）。

---

## TL;DR

在"0.28.2 + 20 个待合入 MR 去重后的 13 项"之上，本轮又实现并实测了 4 组低/中风险优化，回退了 1 组负收益方案：

- **容器迭代 / 取项：几何平均 −13.5%**
  （`list_get_item −24.5%`、`iter_list −19.1%`、`iter_set −17.8%`、`iter_dict −11.2%`）
- **Decimal / BigInt 提取：−77.7% / −79.5%**
- **类型判定 / 比较：约 −5%**（3.14 `Py_TYPE` 内联 + 精确类型快路复活）
- **`call_method` 的 vectorcall 方案：实测 +10.8% ~ +15.2%，已回退**

实测中确认了一个重要方法学事实：**同一份源码在不同 target 目录编出的二进制，个别微基准可相差 40%（代码布局/内联差异）**，因此只采信洁净构建 + 效果稳定的点。

---

## 1. 背景

`xuanwu/PyO3` 镜像在 0.28.2 上挂着 20 个性能优化 MR。按提交内容去重后是 **12 个独立优化点**（部分分支互为超集：`02⊃01`、`06⊃03`、`08⊃06`、`07⊃05`、`12⊃07`、`17⊃14`、`16` 取 `11` 的旗标子集、`09+10` 共享 `fast_extract.rs`）。

本仓库把去重后的 13 个分支合并成基线（`best-20pr`，37 文件 / +3419 行，`cargo test --lib` 878 passed），再在其上做本轮新增优化（`opt-final`）。

基线中已包含的优化（不再重复）：

1. TLS 缓冲延迟 decref + attach 空池短路
2. PyErr::new 内联参数 + 原子状态机 + 冷代码出线
3. PyDict::new_presized / IntoPyDict 预分配
4. int/float 提取失败惰性化 + C-6 + c_long 直调
5. list/dict `iter_extract`（零引用计数）
6. cast 失败静态 classinfo（仅旗标子集，完整版未合）
7. kwargs 驻留 kwnames 的 vectorcall（3.9–3.12）
8. `FromPyObject for Borrowed`
9. `is_type_of` 精确类型指针快路
10. bytes `as_bytes` 宏读 / str `to_str` 内联 UTF-8（≤3.13）
11. GIL 构建下 BorrowFlag 降为 Cell

---

## 2. 方法

沿用一套"去税"方法论（详见同目录 `METHODOLOGY.md`）：

- **8 类税**：计数 / 分配 / 调用 / 判定 / 同步 / 错误物化 / 布局 / 生命周期；
- **L0–L8 杠杆阶梯**：编译期标记 → 冷热分离 → 直读 → 惰性 → 批量摊薄 → 协议直调 → 零计数借用 → 同步重写 → 对象模型 hack；
- **等价性对账**：错误消息逐字、迭代顺序/守卫、引用计数平衡、身份契约、异常状态、重入；
- **测量协议**：基线/优化两棵树、同窗交替 3 轮、逐点中位数；关键结论要求洁净构建复核。

本轮实测发现并记录：**增量构建会污染微基准**。同一源码的 `format_complex` 在两个 target 目录分别为 281 ns / 405 ns；`diff -r` 与 `md5sum` 确认源码一致。因此：

- 只采信**洁净构建**（全新 `CARGO_TARGET_DIR`）的数字；
- 亚 5 ns 或 <5% 的变化一律标注为噪声/不确定；
- 每个结论都保留原始 bencher 输出（`perf-report/bench-data/`）。

---

## 3. 本轮新增优化（`best-20pr..opt-final`，16 文件 / +294 / −38）

### Batch 1：零语义风险的小改

| 改动 | 位置 | 说明 |
|---|---|---|
| `py_format!` 单次求值 | `src/fmt.rs` | 原来两个分支各展开一次 `format_args!`，非静态格式串的参数会被**求值两遍**（正确性缺陷）。改为 `match format_args!(..) { args => ... }` |
| `#[inline]` 审计 | `list/dict/tuple/iterator/string/bytes/num` | 给 `len`、`dict_len`、`get_item`、`iter`、`iter_extract`、`PyIterator::next`、`to_str/to_cow/to_string_lossy`、`as_bytes`、`PyBytes::new`/`PyString::new`、owned 整数 `into_pyobject` 补 `#[inline]`（bench 是独立 crate 且无 LTO） |
| 引用池容量复用 | `src/internal/state.rs` | drain 时把 swap 来的空 `Vec` 还回池，消除每轮 flush/drain 的一次 malloc+free |
| `is_truthy` 单例快路 | `src/types/any.rs` | `True/False/None` 指针比较直接返回 |
| bytes 写侧宏读 | `src/types/bytes.rs` | `new_with` 的 `PyBytes_AsString` → `PyBytes_AS_STRING` |
| set/frozenset `len` | `set.rs`/`frozenset.rs` | `PySet_Size` → `PySet_GET_SIZE` 字段读 |

### Batch 2：3.14 的 `Py_TYPE` 恢复内联

CPython 3.14 只在 **limited API** 把 `Py_TYPE` 变成函数（`Include/object.h`）；非 limited 仍是 `ob->ob_type` 字段读。而 `pyo3-ffi` 对 `Py_3_14` 一律走 extern，导致 3.14 上所有 `Py_IS_TYPE` / `*_Check` / cast 的类型判定都多一次 DLL 调用。

- `pyo3-ffi/src/object.rs`：cfg 改为 `any(not(Py_3_14), not(Py_LIMITED_API))`，extern 只留给 `all(Py_3_14, Py_LIMITED_API)`；
- `src/types/mod.rs`：MR16 的精确类型指针快路原被 `not(Py_3_14)` 关闭，改为同一条件后在 3.14 非 limited 复活。

### Batch 3：set/frozenset 直接迭代

`BoundSetIterator` 原来只是 `PyIterator` 的包装：每次 `iter()` 分配一个 Python `set_iterator`，每项一次 `tp_iternext` + incref。

改为 `_PySet_NextEntry` 直接走表（`pos`/`remaining`/`used`），保持 CPython 的尺寸守卫与 panic 语义；`ExactSizeIterator::len` 用 `remaining`，不再走 `PyObject_LengthHint`。limited API / PyPy / GraalPy / free-threaded 保留原路径。

### Batch 4：`call_method` vectorcall（**已回退，负结果**）

尝试让 `call_method(.., Some(kwargs))` 走 `PyObject_VectorcallMethod`，避免 getattr 产生的绑定方法对象。结果：

- 不驻留 kwnames：**+10.8%**；
- 补上 kwnames 驻留（镜像 MR13）：**+15.2%**，更慢。

原因：每次仍要建 stack `Vec` + kwnames tuple、做 5 对 refcount；驻留本身还要查 intern 表。收益抵不过开销。已回退，仅保留在本报告作为负结果。

### Batch 5：Decimal / BigInt 提取

| 改动 | 位置 | 说明 |
|---|---|---|
| Decimal 跳过不可能的 int 探测 | `src/conversions/rust_decimal.rs` | `Decimal` 没有 `__index__`；原来先 `extract::<i64>()` 会让 CPython 造一个 TypeError 再被冷路径清掉。先用 `is_not_indexable` 判掉，直接走字符串路径 |
| BigInt 小值直构 | `src/conversions/num_bigint.rs` | 先 `PyLong_AsLongLongAndOverflow`；不溢出时直接 `BigInt::from(i64)`，跳过 bit-count + `_PyLong_AsByteArray` + 字节缓冲 + endian 回写 |
| BigUint 小值直构 | 同上 | 非负且不溢出时 `BigUint::from(u64)`；负数/大数保持原路径与错误语义 |

所有批次落地后 `cargo test --lib` 均为 **878 passed, 0 failed**。

---

## 4. 实测结果

### 4.1 洁净构建 A/B（基线 `best-20pr` vs 优化 `opt-final`，3 轮中位）

| bench 点 | 基线 ns | 优化 ns | 变化 |
|---|---:|---:|---:|
| `list_get_item` | 649,403 | 490,269 | **−24.5%** |
| `list_get_item_unchecked` | 455,742 | 356,331 | **−21.8%** |
| `iter_list` | 559,042 | 452,076 | **−19.1%** |
| `tuple_into_pyobject` | 67 | 55 | **−17.9%** |
| `iter_set` | 1,601,384 | 1,316,198 | **−17.8%** |
| `extract_bigint_small` | 78 | 16 | **−79.5%** |
| `decimal_via_extract` | 395 | 88 | **−77.7%** |
| `list_nth` | 319 | 278 | **−12.9%** |
| `iter_dict` | 1,657,324 | 1,471,462 | **−11.2%** |
| `list_nth_back` | 275 | 245 | **−10.9%** |
| `dict_get_item` | 2,135,447 | 1,969,742 | **−7.8%** |
| `identify_object_type` | 529 | 496 | **−6.2%** |
| `ordered_dunder_methods` | 34 | 32 | **−5.9%** |
| `dirty_attach` | 101 | 98 | −3.0% |
| `ordered_richcmp` | 35 | 34 | −2.9% |
| `drop_many_objects_multiple_threads` | 10,202 | 9,930 | −2.7% |
| `drop_many_objects_without_gil` | 7,480 | 7,348 | −1.8% |
| `bytes_new_small` | 4 | 3 | −25%（绝对值 1 ns） |
| `format_complex` | 285 | 282 | −1.1%（噪声内） |
| `tuple_nth` / `tuple_nth_back` | 446 / 443 | 441 / 445 | −1.1% / +0.5%（噪声） |
| `extract_str_extract_success` | 9 | 9 | 0（亚 ns 分辨率） |
| `extract_int_extract_success` | 4 | 4 | 0 |
| `clean_attach` | 92 | 92 | 0 |
| `set_new`（对照） | 2,620,756 | 2,626,929 | +0.2% |
| `drop_many_objects`（对照） | 1,573 | 1,679 | +6.7%（无代码路径改动，判为噪声） |

### 4.2 分组几何平均

| 分组 | 点数 | 几何平均 |
|---|---:|---:|
| 容器迭代 / 取项 | 11 | **−13.5%** |
| 提取 / 转换（含 Decimal/BigInt） | 5 | **−49.1%** |
| 类型判定 / 比较 | 3 | **−5.0%** |
| 线程 / 附着 | 5 | −0.2%（噪声内） |
| 格式化 | 1 | −1.1%（噪声内） |

### 4.3 必须解释的三个现象

1. **`format_complex` 早先的 +44% 是构建布局伪影**：同一源码（`diff -r` 无差异、`fmt.rs` md5 相同）在两个 target 目录编出的二进制约 281 ns / 405 ns；洁净构建下为 −1.1%。Batch 1 的 `py_format!` 双求值修复是**正确性收益**，不是性能数字。
2. **`drop_many_objects` 的 +6.7% 判为噪声**：该 bench 是已附着线程上的 `Py::drop`，本轮没有任何批次改动这条路径（`Py_DECREF` 未变、TLS 池不参与）；绝对值只有 1.57→1.68 ns/drop。
3. **线程/附着组基本没赚到**：池容量复用（`restore_spare`）在本机负载下收益被多一次锁抵消，`multiple_threads` 仅 −2.7%。这与上游 MR01 在其机器上的 −96% 不矛盾——负载形态不同（本 bench 的 flush/drain 频率低于其压测）。

---

## 5. 适用面（重要）

本轮收益里有多项**只在特定构建生效**：

| 改动 | abi3 (`Py_LIMITED_API`) | 备注 |
|---|---|---|
| `#[inline]` 审计 / fmt 修复 / Decimal 路径 | ✅ | 全构建生效 |
| 3.14 `Py_TYPE` 内联 + L1 快路 | ❌（limited 下仍是函数调用） | 仅非 limited |
| set/frozenset 直接迭代 | ❌（回退 `PyIterator`） | 仅非 limited 且非 free-threaded |
| BigInt 小值直构 | ❌（cfg `not(Py_LIMITED_API)`） | 仅非 limited |
| 池容量复用 / `is_truthy` 快路 | ✅ | 全构建生效 |

因此对 `abi3-py310` 用户（例如 Daft / Lance 这类），实际能吃到的主要是 inline 审计、Decimal 路径、fmt 修复与容器 `iter_extract` 的既有收益；**容器迭代 −13~−24% 与 BigInt −80% 会缩水**。

---

## 6. 复现

```bash
# 基线（0.28.2 + 20 项去重合入）
git checkout best-20pr
cd pyo3-benches
CARGO_TARGET_DIR=/tmp/pyo3-base \
  cargo bench --offline --bench bench_list -- \
  --output-format bencher --sample-size 20 --measurement-time 2 --warm-up-time 1 iter_list

# 本轮优化
git checkout opt-final
CARGO_TARGET_DIR=/tmp/pyo3-opt \
  cargo bench --offline --bench bench_list -- \
  --output-format bencher --sample-size 20 --measurement-time 2 --warm-up-time 1 iter_list
```

- 两次都要用**全新的 `CARGO_TARGET_DIR`**（本报告的核心教训之一）；
- 数据文件：`perf-report/bench-data/fin5_{base,opt}.txt`（洁净 A/B），`b1_*`、`b2_*`、`b3_*`、`b5_*`（分批）；
- 本轮新增改动的完整 patch：`perf-report/additional-optimizations.patch`；
- 变更统计：`perf-report/additional-optimizations.stat.txt`。

---

## 7. 结论

1. 在已经过多轮优化的 0.28.2 树上，**仍然存在可测的结构性收益**，主要集中在容器迭代/取项（−11~−24%）和 Decimal/BigInt 提取（−78~−80%）。
2. **并非所有"看起来更直接"的 C-API 都更快**：`call_method` 的 vectorcall 方案在 3.14 上明确回归，已回退。
3. **微基准对构建布局极其敏感**；没有洁净构建与多轮配对，40% 的差异可能只是编译器摆放代码的结果。
4. 后续候选（惰性 cause、`**kwargs` 切 FASTCALL、3.14 `to_str` 快路、`PyType_IsSubtype` 内联等）需要单独的语义决策或额外 bench 点，未在本轮实施。

---

## 附录 A：上游 20 个 MR 的分批自述数据（未复测）

| MR | 机制 | 提交信息中的数据（作者自述） |
|---|---|---|
| 01 | TLS 缓冲延迟 decref | 950 A/B：multiple_threads −96.4%、without_gil −81.0%、93 点几何平均 −6.33% |
| 02 | attach 空池短路 | trampoline noargs 11.55→10.48 ns（−9.3% 上界） |
| 03 | PyErr::new 内联参数 | 未单独 A/B；estimated −40~−60% |
| 04 | dict presized | dict_new −11.9~−13.2%（跨会话） |
| 05 | int/float 失败惰性化 | int 失败 −82.1%、float 失败 −70.2% |
| 06 | PyErr 原子状态机 | enum_from −45.3%、not_a_list −47.4% |
| 07 | C-6 改形 | float 成功 −49%、int 成功 +2.8% |
| 08 | 冷代码出线 | str +29%→+0.8%、造纸条 −76.6% |
| 09/10 | list/dict iter_extract | 本地 x64 list −19.0%、dict −13.8% |
| 11 | cast 静态 classinfo | 950 预期 −30~−44% |
| 12 | c_long 直调 | 本地 x86 −0.8%；950 预期 −13~−22% |
| 13 | kwargs vectorcall | 本地 call −2.9% |
| 14/17 | 伪不朽 | 预期 −55~−70%（未测） |
| 15 | Borrowed 提取 | 950 借用族 −70.6% |
| 16 | 精确类型快路 | 950 −23~−25% |
| 18/19 | bytes/str 直读 | 无 A/B |
| 20 | BorrowFlag Cell | 950 ordered −58% |

## 附录 B：原始数据

见 `perf-report/bench-data/`：

- `fin5_base.txt` / `fin5_opt.txt`：洁净构建、3 轮完整 A/B；
- `b1_*`：Batch 1；`b2_*`：Batch 1+2；`b3_*`：Batch 3；`b5_*`：Batch 5；
- 每行格式：`<bench_target> test <point> ... bench: <N> ns/iter`。
