# PyO3 第二轮优化候选清单（Round 2 · p1 产出）

> 基线：`longrun/opt2` @ `72c54b15`（= p0 复核点，`cargo test --lib` → 878 passed）。
> 测量面：`workflow/bench.sh` 固定的 15 个点位，另因前缀匹配带出 `list_get_item_unchecked`、`tuple_nth_back`，共 18 个可解析点；判定用 `workflow/compare.py`。
> 证据等级：本文件的收益数字全部是**静态阅读 + 上一轮报告的估算（estimated）**，未做两树 A/B；只有 p2 的 `base-*.txt` / `opt-*.txt` + `compare.py` 输出才算 measured。
> 源码位置均在当前树逐行核对过（2026-12-01）。

## 0. 排序总表

| 排序 | ID | 候选（一句话） | 税种 | 目标 bench 点 | 预期（估算） | 风险 | 可测性 | 优先级 |
|---:|---|---|---|---|---|---|---|---|
| 1 | R2-01 | 3.14 非 limited 恢复 `str` 的 compact-ASCII 字段读快路 | 调用 | `extract_str_extract_success` | −20~−30% | 低-中 | 高 | P1 |
| 2 | R2-02 | `PyList::get_item` 非 limited 走 `GET_SIZE/GET_ITEM` 字段读 | 调用 | `list_get_item` | −8~−15% | 低 | 高 | P1 |
| 3 | R2-03 | `PySet::new` 经 `PyList` 收集后一次 `PySet_New`（预分配） | 分配 + 调用 | `set_new` | −10~−20% | 中 | 高 | P1 |
| 4 | R2-04 | attach 入口合并「读计数 + 自增」为一次 TLS 访问 | 调用 + 同步 | `drop_many_objects_multiple_threads` | −2~−5% | 低 | 中 | P2 |
| 5 | R2-05 | `POOL` 静态化、`pending_count` 独立 cache line | 同步 | `drop_many_objects_multiple_threads` | −3~−8% | 低-中 | 中 | P2 |
| 6 | R2-06 | 类型判定失败侧走 `tp_mro` 指针快扫，替代 `PyType_IsSubtype` | 判定 + 调用 | `identify_object_type` | −8~−15% | 中 | 中 | P2 |
| 7 | R2-07 | 排序比较（`< <= > >=`）直调 `PyObject_RichCompareBool` | 分配 + 调用 | `ordered_dunder_methods`、`ordered_richcmp` | −8~−15% | 中 | 中低 | P2 |
| 8 | R2-08 | `FastExtract` 对 compact `int` 直读数字，跳过 `PyLong_AsLongAndOverflow` | 调用 | `iter_list`、`iter_dict` | −5~−20% | 高 | 高 | P2 |
| 9 | R2-09 | tuple 不可变迭代器去掉每步 `min(len)` 夹紧 | 判定 | `tuple_nth`、`tuple_nth_back` | −3~−8% | 低 | 高 | P3 |
| 10 | R2-10 | TLS 待释放缓冲容量 64 → 256（批量化调参） | 同步 | `drop_many_objects_multiple_threads` | −3~−10% | 低 | 中 | P3 |

p0 基线中位数（ns/iter，`workflow/baseline/head.txt`）：`iter_list` 454964、`list_get_item` 529325、`list_get_item_unchecked` 405723、`iter_dict` 1446252、`dict_get_item` 1903386、`iter_set` 1307007、`set_new` 2625403、`identify_object_type` 501、`ordered_dunder_methods` 30、`ordered_richcmp` 31、`drop_many_objects_multiple_threads` 8602、`tuple_nth` 398、`tuple_nth_back` 400、`tuple_into_pyobject` 54、`extract_str_extract_success` 9、`extract_int_extract_success` 4、`decimal_via_extract` 74、`extract_bigint_small` 16。

---

## 1. 候选详情

### R2-01 3.14 非 limited 恢复 `str` 的 compact-ASCII 字段读快路（P1）

- **文件:行**
  - `src/types/string.rs:359-367`：快路 `#[cfg(all(not(Py_LIMITED_API), not(GraalPy), not(PyPy), not(Py_3_14)))]` 把 3.14 排除，3.14 上 `&str` 提取落到 `src/types/string.rs:371` 的 `PyUnicode_AsUTF8AndSize`。
  - `pyo3-ffi/src/cpython/unicodeobject.rs:583-587`（`PyUnicode_GET_LENGTH` 仍是内联字段读）、`:594`（3.12+ `PyUnicode_IS_READY` 恒 1）、`:571-576`（3.14 的 `PyUnicode_DATA` 改为 extern）、`:487-498`（`PyUnicode_IS_COMPACT_ASCII` 在 3.14 无绑定）。
  - 3.14 非 limited 的真实布局仍是 `PyASCIIObject` + 位域 `state`，data 紧跟对象：`C:/Python314/Include/cpython/unicodeobject.h:120-163,238-241,265,299`。
- **现状**：每次 `.extract::<&str>()` / `to_str()` 对 3.14 都做一次跨 DSO 的 `PyUnicode_AsUTF8AndSize`；函数内部第一步只是判 `state.ascii/compact` 再返回内联 data 指针。
- **改法**：把快路 cfg 扩到 3.14 非 limited（并排除 `Py_GIL_DISABLED`，见风险）；为 3.14 启用 `PyASCIIObjectState` 位域读取（或等价的 `state` u32 掩码），data 用 `(PyASCIIObject*) + 1`。非 ASCII / 非 compact / 非 ready 一律逐字回退 `PyUnicode_AsUTF8AndSize`。
- **税种**：调用税（每次提取 1 次 DLL 调用）。
- **对应 bench 点**：`extract_str_extract_success`（9 ns）；同文件对照 `extract_int_extract_success`（4 ns，本身接近噪声下限，判读时以多轮中位与全表漂移为主）。
- **预期**：省一次 extern + 一次判空，9 ns → 6–7 ns（约 −20~−30%）。
- **风险**：C 位域内存布局由实现定义（pyo3 在 ≤3.13 已有同样先例）；free-threaded 下 `interned` 走原子读、布局语义不同 → 本轮 cfg 排除；非 ASCII 与 legacy 路径不得变化。
- **可测性**：高（固定点位、低绝对值但相对变化大）。**验收重点**：错误/回退路径逐字不变，`extract_str_cast_success`（同文件，本轮 bench.sh 未采集）可作补充证据。

### R2-02 `PyList::get_item` 非 limited 走字段读（P1）

- **文件:行**：`src/types/list.rs:331-336`（`ffi::compat::PyList_GetItemRef(...).assume_owned_or_err(...)`）。
- **现状**：每次取项一次跨 DSO 的 `PyList_GetItemRef`（内部：越界检查 + `Py_INCREF` + 返回 owned）；bench 为 50k 次取项 + `extract::<usize>`，约 10.6 ns/次。
- **改法**：非 limited 且 `not(Py_GIL_DISABLED)` 时：`PyList_GET_SIZE` 读长度，`index < len` 时 `PyList_GET_ITEM` + 一次性 `Py_INCREF`（`assume_owned_*`）；越界仍调用 `PyList_GetItemRef` 原路，保证 `IndexError` 消息逐字一致。limited / free-threaded 原样回退。
- **税种**：调用税。
- **对应 bench 点**：`list_get_item`（529325 ns / 50k）；同文件对照 `iter_list`、`list_get_item_unchecked`（后者已是 `PyList_GET_ITEM`，可作机制上界参照）。
- **预期**：每次省 1 次跨 DSO 调用，估计 −8~−15%。
- **风险**：低。`usize` 入参无负索引；list 子类与 `PyListObject` 同布局（现有 `get_item_unchecked` 已用该宏）；错误路径必须回退原函数；free-threaded 需临界区，排除。
- **可测性**：高。

### R2-03 `PySet::new` 预分配构造（P1）

- **文件:行**：`src/types/set.rs:354-376`（`try_new_from_iter`：先建空 set，再逐元素 `into_pyobject_or_pyerr` + `PySet_Add`）。
- **现状**：`PySet_Add` 每元素一次跨 DSO 调用；表按扩容策略反复 rehash。`set_new` 为 100k 元素，基线 26.2 ns/元素。
- **改法**：当 `elements.size_hint()` 有确切上界（bench 的 `&Vec` 满足）时，先用 `PyList` 的现有快速构造（`PyList_SET_ITEM` 直写，无逐元素 extern）收集，再调用一次 `PySet_New(list)`，让 CPython 用 length hint 一次性建表并完成插入；无界 size_hint 保留现状。`frozenset.rs:305-326` 可同构处理（本轮不设目标点）。
- **税种**：分配税（重复 resize/rehash）+ 调用税（每元素一次 `PySet_Add`）。
- **对应 bench 点**：`set_new`（2625403 ns）；同文件对照 `iter_set`。
- **预期**：−10~−20%（多一次 list 分配与内存峰值，需实测）。
- **风险**：中。不可哈希元素的 `TypeError` 消息与抛出时机需与原来逐字对账；panic 安全（未完成 list 直接释放，未建 set）；临时内存峰值；不保证顺序的语义不变。
- **可测性**：高（`set_new` 绝对值大，变化易分辨）。

### R2-04 attach 入口合并「读计数 + 自增」（P2）

- **文件:行**
  - `src/internal/state.rs:87-93`：`try_attach` 先 `ATTACH_COUNT.try_with(|c| c.get())`，命中 `>0` 后调用 `Self::assume()`。
  - `src/internal/state.rs:153-158`：`assume()` → `increment_attach_count()` → `drop_deferred_references()`。
  - `src/internal/state.rs:515-524`：`increment_attach_count` 再次 `ATTACH_COUNT.try_with(...)`。
- **现状**：已附着线程每次 `Python::attach` 都做两次 TLS 访问（读后写），再进入池探测。
- **改法**：`try_attach` 把 previous count 传给 `assume_with_count(previous)`，`increment_attach_count` 复用该值；`ForbidAttaching`（负数）分支与 `do_attach_unchecked` 的独立自增保持原样。
- **税种**：调用税（TLS 读改写）+ 同步税。
- **对应 bench 点**：`drop_many_objects_multiple_threads`（8602 ns，主线程反复 attach 的忙等窗口正走该路径）。
- **预期**：−2~−5%。
- **风险**：低。负计数 bail 的 panic 路径、atexit 忽略错误的行为、`decrement_attach_count` 对称性不能变。
- **可测性**：中。目标点固定，但同 bench 文件（`bench_py.rs`）的 `drop_many_objects` / `drop_many_objects_without_gil` 不在 bench.sh 固定点位，**缺同文件对照**；判定需多轮中位 + 全表其他组漂移 ≤ 指标口径。

### R2-05 `POOL` 静态化 + `pending_count` 独立 cache line（P2）

- **文件:行**
  - `src/internal/state.rs:255-261`：`pending_count: AtomicUsize` 与 `pending_decrefs: Mutex<PyObjVec>` 位于同一结构（同一 cache line，flush/drain 互相争用）。
  - `src/internal/state.rs:317-322`：`static POOL: OnceLock<ReferencePool>`，每次探测 `POOL.get()` 一次 acquire load。
  - `src/internal/state.rs:326-395`：drain 路径 `POOL.get()` + `pending_count.load`。
- **改法**：(a) `ReferencePool::new()` 已是 `const fn`，改 `static POOL: ReferencePool`，去掉 OnceLock 惰性；(b) 把 `pending_count` 提成独立 `#[repr(align(64))]` static 原子（或结构内 padding），避免与 mutex 字同居一行。
- **税种**：同步税（cache line 争用 + 每次探测一次 atomic/OnceLock 读）。
- **对应 bench 点**：`drop_many_objects_multiple_threads`。
- **预期**：−3~−8%。
- **风险**：低-中。静态初始化顺序（无初始化代码，安全）；不改 decref 次数/时机；需跑现有重入与 refill 测试。
- **可测性**：同 R2-04（缺同文件对照）。

### R2-06 类型判定失败侧 `tp_mro` 指针快扫（P2）

- **文件:行**
  - `pyo3-ffi/src/object.rs:387-394`：`PyObject_TypeCheck = Py_IS_TYPE || PyType_IsSubtype`。
  - `pyo3-ffi/src/setobject.rs:104-106`（frozenset）、`:125-126`（frozenset-or-set）、`:143-145`（set）。
  - `src/type_object.rs:86`：`PyTypeInfo::is_type_of` 默认实现调用 `ffi::PyObject_TypeCheck`；`src/types/any.rs:1598-1605` 的 `is_instance_of` 走 `T::type_check`。
  - `pyo3-ffi/src/cpython/object.rs:260`：`PyTypeObject.tp_mro` 在非 limited 下已暴露。
- **现状**：`identify_object_type` 一轮做 14 次判定，`object()` 对所有具体类型都失败；每次失败都跨 DSO 调 `PyType_IsSubtype`（内部再走 `PySequence_Contains(mro)`）。上一轮只修了 3.14 的 `Py_TYPE` 字段读与精确指针快路，失败侧未动。
- **改法**：在 pyo3 侧（不动 ffi 公共函数，降低影响面）加一个内联判定：`Py_IS_TYPE` 命中直接 true；否则读 `tp_mro`（tuple）逐个做指针比较；不一致直接 false，或保守回退 `PyType_IsSubtype`。cfg：`not(Py_LIMITED_API)`、`not(any(PyPy, GraalPy))`、`not(Py_GIL_DISABLED)`。覆盖 `is_type_of` 与 set/frozenset 的两个 check 调用点。
- **税种**：判定税 + 调用税。
- **对应 bench 点**：`identify_object_type`（501 ns）。
- **预期**：−8~−15%。
- **风险**：中。必须与 `PyType_IsSubtype` 等价（后者只按 `tp_mro` 指针比较，不触发 Python 代码）；ABC 的两次 `PyObject_IsInstance` 不可动；free-threaded 读 `tp_mro` 无临界区保证 → 排除；subclass/虚拟类场景需回归。
- **可测性**：中（目标点固定，但 `bench_any.rs` 另一固定外点不可用，无同文件对照）。

### R2-07 排序比较直调 `PyObject_RichCompareBool`（P2）

- **文件:行**：`src/types/any.rs:1185-1235`（`lt/le/eq/ne/gt/ge` 均为 `rich_compare(...).and_then(is_truthy)`）、`src/types/any.rs:1134-1146`（`rich_compare` 调 `PyObject_RichCompare`）。
- **现状**：比较结果先物化为 Python bool（或任意对象），再 `is_truthy()`（上一轮已加了单例指针快路）。每次比较多一次结果对象引用计数与一次 truthiness 判定。
- **改法**：仅对 `Lt/Le/Gt/Ge` 直调 `PyObject_RichCompareBool(v, w, op)`：成功返回 0/1，`-1` 时 `PyErr::fetch`。`Eq/Ne` 保持原路径（`RichCompareBool` 的同一对象身份捷径会改变 NaN/自定义类型语义）。
- **税种**：分配税（结果对象物化）+ 调用税。
- **对应 bench 点**：`ordered_dunder_methods`（30 ns）、`ordered_richcmp`（31 ns）。
- **预期**：−8~−15%（约 2–4 ns）。
- **风险**：中。`RichCompareBool` 内部用 `PyObject_IsTrue`，与原 `is_truthy` 语义一致；但需逐一验证非 bool 返回值、异常状态、`NotImplemented` 回退；EQ/NE 明确不换。
- **可测性**：中低。同一 bench 文件的两个点都会被改动，**无未受影响对照**；须以多轮中位数、全表漂移与绝对值共同判定，且可能落入「亚 5 ns 判噪声」区间。

### R2-08 `FastExtract` 对 compact `int` 直读数字（P2，高风险）

- **文件:行**：`src/types/fast_extract.rs:104-130`（`PyLong_CheckExact` + 跨 DSO `PyLong_AsLongAndOverflow`）；调用方 `src/types/list.rs:1059-1075`（每项 `fast_or_pin`）、`src/types/dict.rs:880-905`（每对两次）。
- **现状**：`iter_list` 4.5 ns/项、`iter_dict` 14.5 ns/对；其中每项/每成员一次 `PyLong_AsLongAndOverflow` DLL 调用。3.12+ `PyLongObject` 是 `_PyLongValue { lv_tag, ob_digit[1] }`（`Python314/Include/cpython/longintrepr.h:86-140`），compact 判定是 `lv_tag < 2 << 3`，值在 `ob_digit[0]`。
- **改法**：为 3.12+ 非 limited 非 free-threaded 增加最小 ffi 布局（仅 `PyObject` 头之后的 `lv_tag`/`ob_digit[0]`），exact int 且 compact 且不溢出目标类型时纯字段读；否则回退现有路径。溢出/大整数/子类语义逐项对账。
- **税种**：调用税。
- **对应 bench 点**：`iter_list`、`iter_dict`；同文件对照 `list_get_item`/`list_get_item_unchecked`（bench_list）与 `dict_get_item`（bench_dict）。
- **预期**：`iter_list` −10~−20%，`iter_dict` −5~−10%。
- **风险**：高。依赖 CPython 内部布局（3.12/3.13/3.14 需逐版本核对；free-threaded 排除）；误读即 UB；`u64` 超出 `c_long` 的既有回退必须保留。若实现或审查超预算，p2 直接标 `deferred`。
- **可测性**：高（有同文件对照，便于分离布局噪声）。

### R2-09 tuple 迭代器去掉每步长度夹紧（P3）

- **文件:行**：`src/types/tuple.rs:392-403`（`nth`）、`:448-460`（`nth_back`）、`:409-412`（`advance_by` 同形）。
- **现状**：元组不可变，但每个 `nth`/`nth_back` 都做 `self.length.min(self.tuple.len())`（一次 GET_SIZE 字段读 + min）。
- **改法**：直接使用 `self.length`（构造时来自 `PyTuple_GET_SIZE`）；`index + n` 用 `checked_add` 防溢出；保留越界返回 `None` 与 panic 文案。
- **税种**：判定税。
- **对应 bench 点**：`tuple_nth`（398 ns）、`tuple_nth_back`（400 ns）；同文件对照 `tuple_into_pyobject`。
- **预期**：−3~−8%（可能在噪声边缘）。
- **风险**：低。需确认所有构造路径的 `length` 均等于初始元组长度，且元组不可变保证无收缩。
- **可测性**：高。

### R2-10 TLS 待释放缓冲容量批量化（P3，调参型）

- **文件:行**：`src/internal/state.rs:191`（`TLS_PENDING_DECREFS_CAPACITY: usize = 64`）；flush 在 `src/internal/state.rs:475-495`。
- **现状**：detached 线程每 64 次 drop 才进一次全局池（一次 mutex）；bench 每线程每轮 200 次 drop → 约 3 次锁/线程/轮。
- **改法**：容量 64 → 256（可测 128/256 两档），批更大、锁更少；decref 仍延迟且不丢对象。
- **税种**：同步税（锁争用摊薄）。
- **对应 bench 点**：`drop_many_objects_multiple_threads`。
- **预期**：−3~−10%（若 attach 路径主导则收益很小）。
- **风险**：低。每线程最多多保留 256×8 B ≈ 2 KiB 待释放对象；`__del__` 延迟变长（本来就是延迟语义）；容量相关单测按常量推导，需同步。
- **可测性**：同 R2-04（缺同文件对照）。
- **备注**：这是调参而非结构优化；若 R2-04/R2-05 已在该 bench 达成接受门槛，本轮可跳过。

---

## 2. 不建议做 / 无 bench 覆盖（及理由）

| 候选 | 位置/来源 | 理由 |
|---|---|---|
| `call_method(.., kwargs)` 走 `PyObject_VectorcallMethod` | NEXT_OPTIMIZATIONS A5 | **已有负结果**：`PERF_REPORT.md` §3 Batch 4 实测 +10.8%~+15.2% 并已回退；PLAN 明令不重做。 |
| `**kwargs` 的 pyfunction 切 `METH_FASTCALL\|KEYWORDS` | NEXT B3 | 需要新增 `bench_trampoline` 点位，且涉及「`f(**{})` 得到 `Some(空 dict)` 还是 `None`」的语义决策；本轮禁止改 bench 定义，无覆盖。 |
| ≤3.11 的 lazy restore 少走 Fetch+Normalize | NEXT B2 | 本机 Python 3.14，`cfg(not(Py_3_12))` 分支不编译、无法测量。 |
| 惰性 cause（`set_cause` 延迟物化） | NEXT B1；`src/err/mod.rs:602-612` | 目标点 `enum_from_pyobject` / `not_a_list_via_extract_enum` 不在 `workflow/bench.sh` 固定点位，本轮不可测。 |
| map/set/Vec 提取复用零计数迭代 | NEXT B5；`src/conversions/std/map.rs:139-150` 等 | `extract_hashmap/hashset/btreemap` 等不在固定点位，无可用 A/B 目标。 |
| `PyString::from_fmt` / `format_complex` 缓冲复用 | NEXT B7-b；`src/types/string.rs:239-262`、`src/fmt.rs:66-68` | 固定集无 formatting 组（`bench_pystring_from_fmt`/`format_complex` 未采集）。 |
| `extract_int_extract_success` 的微优化 | `src/conversions/std/num.rs:100-120` | 基线 4 ns，属 PLAN 的「亚 5 ns 一律噪声」，不能作为接受依据。 |
| `tuple_into_pyobject`（54 ns） | `src/types/tuple.rs:610-630`、`:968-983`、`src/conversions/std/num.rs` | 已经是栈数组 + `PyTuple_SET_ITEM`；12 个值全在 CPython 小整数缓存内，无可删动作。 |
| `dict_get_item` 的键转换 | `src/types/dict.rs:331-345` | 每轮 `usize` 键都要新建 PyLong（>256 不在缓存），是 bench 自身成本，pyo3 无法消除。 |
| set 迭代器空尾早退 | `src/types/set.rs:276-318` | 每轮仅省 1 次表尾 `_PySet_NextEntry`（1/100000），远低于噪声。 |
| `_PySet_NextEntry` 内联化 / 私有表直读 | `src/types/set.rs:303-315` | 跨 DSO 无法内联；复制 CPython 哈希表遍历属布局 hack，收益不可证。 |
| `METH_O` 单参位置限定 | NEXT C 表；`pyo3-macros-backend/src/method.rs:826-849` | 错误文案会变，需语义决策；无固定 bench 点。 |
| 上一轮已落地项 | `PERF_REPORT.md` §3 | fmt 单次求值、`#[inline]` 审计、池容量复用、`is_truthy` 单例快路、bytes 宏读、set/frozenset `len`、3.14 `Py_TYPE`、set/frozenset 直接迭代、Decimal/BigInt 小值直构——不重做。 |
| MR14/17 伪不朽 | `PLAN.md` 用户裁决 | 明确不在本轮范围。 |

---

## 3. 固定点位 ↔ 候选 ↔ 同文件对照

| bench 文件 | 固定点位 | 本清单相关候选 | 同文件内可用对照 |
|---|---|---|---|
| bench_list | `iter_list`、`list_get_item`（+`list_get_item_unchecked`） | R2-02、R2-08 | 三者互为对照 |
| bench_dict | `iter_dict`、`dict_get_item` | R2-08 | 两点互为对照 |
| bench_set | `iter_set`、`set_new` | R2-03 | `iter_set` 对 `set_new` |
| bench_extract | `extract_str_extract_success`、`extract_int_extract_success` | R2-01 | int 点噪声大，配合全表漂移 |
| bench_decimal / bench_bigint | `decimal_via_extract`、`extract_bigint_small` | （无独立候选；R2-01 落地后会联动 `decimal_via_extract`，作为旁证） | 无同文件对照 |
| bench_comparisons | `ordered_dunder_methods`、`ordered_richcmp` | R2-07 | 两点同向，无未受影响对照 |
| bench_any | `identify_object_type` | R2-06 | 无同文件固定对照 |
| bench_py | `drop_many_objects_multiple_threads` | R2-04、R2-05、R2-10 | 无同文件固定对照 |
| bench_tuple | `tuple_into_pyobject`、`tuple_nth`（+`tuple_nth_back`） | R2-09 | `tuple_into_pyobject` 对 `tuple_nth` |

## 4. 执行建议（p2 取用顺序）

1. 按排序 1→10 取「未判定」的最高项；每项先测当前 HEAD 的 `base-<id>.txt`（3 轮），再最小实现、跑 `cargo test --lib`（878 基线）、测 `opt-<id>.txt`（3 轮）、`compare.py` 判定。
2. R2-01/R2-02/R2-03 目标点绝对值大、对照清晰，优先完成；R2-04/R2-05/R2-10 共享同一 bench 且缺同文件对照，判定时把「全表其他组漂移」作为强约束。
3. R2-08 若实现或审查超预算，直接 `deferred` 并记录原因，不强行落地。
4. 任一候选被拒绝：按 PLAYBOOK 要求 `git checkout -- .` + `git clean -fd`（保留 `workflow/`、`perf-report/`），只提交负结果记录。
