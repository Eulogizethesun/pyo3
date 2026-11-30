# PyO3 后续优化清单（20 个 PR 之后）

> 扫描对象：`C:\myprogram\code\py03\wt-best` —— PyO3 0.28.2 + 去重后的 13 个优化补丁（878 个 lib 测试全绿，Python 3.14.4 / rustc 1.95）。
> 方法：按 8 类"税"（计数/分配/调用/判定/同步/错误物化/布局/生命周期）+ L0–L8 阶梯，对 bench 覆盖的接口族逐个深挖。详见同目录 `pyo3-perf-methodology.md`。
> 证据标注：**[已复核]** = 我在当前树逐行核对过；**[代理报告]** = 子代理给出、我未逐行复核。所有收益均为估算，未做两树 A/B。

树里**没有**合入的两项（不计入本清单）：MR11 的 `ClassInfo` cast 错误剩余部分、MR14/17 的伪不朽。若目标是"20 项全量"，先把这两项补齐再谈新增。

---

## 0. 结论摘要：先做这 6 件

| # | 优化 | 一句话 | 税种 | 现成 bench |
|---|---|---|---|---|
| 1 | `py_format!` 双次求值 | 非静态格式串把每个参数求值两遍，是正确性缺陷 | 分配+调用 | `format_simple/complex` |
| 2 | 3.14 非 limited 的 `Py_TYPE` 恢复字段直读 | 现在每次类型判定都是一次 DLL 调用；改一行 cfg，并让 L1 快路在 3.14 复活 | 调用+判定 | `identify_object_type`、所有 `*_Check` 密集点 |
| 3 | 一批 `#[inline]` 缺口 | 迭代步/取项/读串每次都多一次跨 crate 调用 | 调用 | `iter_list/dict/set`、`list_get_item`、`extract_str_*`、`bytes_new_small` |
| 4 | set/frozenset 用 `_PySet_NextEntry` 迭代 | 省掉 iterator 对象 + 每项一次 `tp_iternext` + incref | 分配+调用+计数 | `iter_set` |
| 5 | `call_method(.., Some(kwargs))` 走 `PyObject_VectorcallMethod` | 省掉绑定方法对象的 malloc/free + 2 次 refcount | 调用+分配+计数 | `call_method` |
| 6 | 池 drain 复用 `Vec` 容量 | 现在每个 flush→drain 周期固定一次 malloc+free | 分配 | `drop_many_objects_multiple_threads` |

---

## 1. Tier A：结构性、先做

### A1. `py_format!` 对格式参数求值两遍 **[已复核]**
- 位置：`src/fmt.rs:40-52`
  ```rust
  if let Some(static_string) = format_args!($($arg)*).as_str() { ... }
  else { PyString::from_fmt($py, format_args!($($arg)*)) }
  ```
- 成本：非静态格式串（任何带 `{}` 的调用）展开两次 `format_args!`，所有参数表达式执行两遍。`format_complex` 的 `black_box(42)/black_box("foo")/[0;0]` 正是受害者。这是**语义缺陷**（副作用执行两次），不只是性能。
- 改法：`match format_args!($($arg)*) { args => match args.as_str() { ... } }`，让临时量活到 match 结束；两臂都用同一个 `args`。
- 验证：补一条"参数求值恰好一次"的计数单测。
- 收益：`format_simple/complex` 参数轻，估计仅 1–3 ns；用户侧重参数成本直接减半。
- 风险：无版本门；需确认 match 绑定 `Arguments` 的写法通过编译。

### A2. 3.14 非 limited 的 `Py_TYPE` 是字段读，但 pyo3-ffi 走了 extern **[已复核]**
- 位置：`pyo3-ffi/src/object.rs:205-220`
  ```rust
  #[inline] #[cfg(not(Py_3_14))] pub unsafe fn Py_TYPE(..) { (*ob).ob_type }
  #[cfg(Py_3_14)] extern "C" { pub fn Py_TYPE(..); }
  ```
- 事实：`C:\Python314\Include\object.h:261-277` 明确——只有 `Py_LIMITED_API >= 0x030e0000` 才把 `Py_TYPE` 做成函数；非 limited 是 `ob->ob_type` 字段读。`PyObject` 在 3.14 仍暴露 `ob_type`（`pyo3-ffi/src/object.rs:119`）。
- 影响面：`Py_IS_TYPE`、`PyObject_TypeCheck`、`PyList_Check`/`PyLong_Check` 等所有 `*_Check` 都经 `Py_TYPE`；bench 里 `identify_object_type` 一轮约 14 次、`iter_list`/`iter_dict` 每项各 1–2 次、`gt` 两次。
- 连带：`src/types/mod.rs:200-218` 的 MR16 精确指针快路被 `#[cfg(not(Py_3_14))]` 关掉，注释的理由（"3.14 是 out-of-line call"）对非 limited 不成立。修完 A2 后应放开该 gate，3.14 上重新拿到 MR16 的收益。
- 改法：`#[cfg(any(not(Py_3_14), not(Py_LIMITED_API)))]` 走字段读，仅 `all(Py_3_14, Py_LIMITED_API)` 走 extern；GraalPy 保留 `_Py_TYPE`。
- 收益量级：每次判定省 1 次 DLL 调用；`identify_object_type` 估计 8–15%（代理估算）。
- 风险：动 ffi 核心，需跑 3.14 全测 + 看 3.15 头文件是否再变；free-threaded 下 `ob_type` 仍是普通字段，可一并放开（保守可先限 GIL 构建）。

### A3. `#[inline]` 缺口批量补齐 **[已复核（位置）/ 收益为估算]**
非泛型、非泛型方法的 MIR 不导出，跨 crate（`pyo3-benches` 无 LTO）不会内联。**一次属性批量，零语义风险**：

| 位置 | 函数 | 受影响 bench |
|---|---|---|
| `src/types/list.rs:292` | `PyListMethods::len` | `iter_list`、`list_nth*` |
| `src/types/list.rs:329` | `get_item` | `list_get_item` |
| `src/types/list.rs:478/482` | `iter` / `iter_extract` | `iter_list`、`list_nth*` |
| `src/types/dict.rs:303` | `PyDictMethods::len` | `iter_dict` |
| `src/types/dict.rs:487` | `dict_len` | `iter_dict` 每步 |
| `src/types/tuple.rs:220` | `PyTupleMethods::len` | `tuple_nth*`、`iter_tuple` |
| `src/types/iterator.rs:107` | `PyIterator::next` | `iter_set`、通用迭代 |
| `src/types/string.rs:314/342/376/393` | `to_str`/`to_cow`/`to_string_lossy` | `extract_str_*` |
| `src/types/bytes.rs:184/193` | `as_bytes`（包装 + `Borrowed::as_bytes`） | `extract_bytes` 类 |
| `src/types/bytes.rs:59` / `string.rs:161` | `PyBytes::new` / `PyString::new` | `bytes_new_*`、`byte_slice_*`、`vec_bytes_*` |
| `src/conversions/std/num.rs:191` 等 | owned 整数 `into_pyobject`（对照 `&T` 版本已有 inline） | `tuple_into_pyobject`、`list_new`、`dict_new` |

- 机制：这些是具体类型的普通函数，不加 `#[inline]` 就不导出 MIR；bench 是独立 crate。`tuple_into_pyobject` 一轮 12 次元素转换就是 12 次额外调用。
- 验证：`cargo asm`/反汇编确认 call 消失，再两树成对测。

### A4. set / frozenset 迭代：`_PySet_NextEntry` 直读，替代 `PyObject_GetIter` **[已复核（声明未使用）/ 的实现未复核]**
- 位置：`src/types/set.rs:225-241`、`frozenset.rs:191-207`——`BoundSetIterator` 只是 `PyIterator` 的包装；`pyo3-ffi/src/setobject.rs:47` 的 `_PySet_NextEntry` **全树零调用者**（符号在 3.14 DLL 中确认导出）。
- 成本：每次 `iter()` 分配一个 Python `set_iterator` 对象；每项一次 `tp_iternext` 间接调用 + `PyIter_Next` extern + `Py_NewRef` + `Bound` drop 的 DECREF。
- 改法：`enum SetIterImpl { Fast { pos, used }, Py(Bound<PyIterator>) }`（镜像 `DictIterImpl`），每步 `PySet_GET_SIZE` 与初始 `used` 比较做守卫，`_PySet_NextEntry` 取借用，再沿用 `fast_or_pin`/`iter_extract` 做零计数；`ExactSizeIterator::len` 由 `used - yielded` 给，省掉现在的 `PyObject_LengthHint`。frozenset 不可变，守卫可省。
- cfg：`all(not(Py_LIMITED_API), not(any(PyPy, GraalPy)), not(Py_GIL_DISABLED))`，其余保留现路径。
- bench：`iter_set`（100k 项），参照 MR09 在 list 上的量级。
- 风险：私有 API + 尺寸守卫语义（现有测试里 `set.del_item` 是 TypeError 被吞，实际靠 `used` 变化触发），需逐字保持 panic 文案。

### A5. `call_method` 带 kwargs 仍走 getattr + call **[已复核]**
- 位置：`src/types/any.rs:1335-1340`
  ```rust
  if kwargs.is_none() { self.call_method1(name, args) }
  else { self.getattr(name).and_then(|method| method.call(args, kwargs)) }
  ```
  而 `call_method0/1` 已经用 `PyObject_CallMethodNoArgs/OneArg`（vectorcall）。
- 成本：每次多一个绑定方法对象（Python 函数方法 → `PyMethodObject`；内置方法 → `PyCFunction`）的 malloc/free + `self`/`func` 两次 incref/decref。
- 改法：给 `PyCallArgs` 增加与 `call_method_positional` 对称的 `call_method`，用 `PyObject_VectorcallMethod`，栈布局 `[receiver, pos..., kwvalues...]`（receiver 槽兼任 `args[-1]`，不要照抄 `call_positional` 的 null 前导）；对无 vectorcall 的被调方回退原路。`PyObject_VectorcallMethod` 的 cfg 比 MR13 宽（3.12+ 含 abi3）。
- bench：`call_method`。
- 风险：`tp_getattro != PyObject_GenericGetAttr`、`__getattr__` 钩子、非 exact str 名字必须回退；这些与现有 `call_method0/1` 行为一致，反而让两条路统一。

### A6. 池 drain 丢掉池自己的 `Vec` 容量 **[已复核]**
- 位置：`src/internal/state.rs:315-370`。drain 线程 TLS 为空、全局池非空时，`swap` 把池的带容量 `Vec` 换进 `batch`，池变 cap=0；随后因 `took_from_tls == false` 不还回，`batch` 被 drop → 每个"flush→drain"周期一次 free + 下一次 flush 再 malloc。作者注释也写明了这个选择。
- 改法：最小版 `if took_from_tls || batch.capacity() > 0 { 还回 TLS }`；或 drain 结束后把空 batch 交还池（多一次通常无竞争的 lock，需 A/B）。
- bench：`drop_many_objects_multiple_threads`（5 线程 drop + 主线程反复 attach，正是该路径）。
- 风险：只复用分配，不改 decref 次数/时机；注意现有"重入 refill 不覆盖"测试。

---

## 2. Tier B：高价值但需设计/更多验证

### B1. 惰性 cause：`set_cause` 不再立即物化两层异常 **[已复核]**
- 位置：`src/err/mod.rs:602-612`（`self.value(py)` + `err.into_value(py)`），调用点在派生 enum/struct 的失败包装：`src/impl_/frompyobject.rs:82-93`、`131-141`。
- 成本：每个落选变体/字段都物化"外层 TypeError + 内层异常 + args + PyString"；如果后续变体成功，这些全部丢弃。`enum_from_pyobject`（Int 失败、Bytes 失败、String 成功）每轮白造 4 个异常对象；`not_a_list_via_extract_enum` 同理。
- 改法：新增 `PyErr::with_lazy_cause(self, PyErr)`，用 `LazyState::WithCause(Box<(LazyState, PyErr)>)`，normalize 时才挂接；3.12+ 的 `restore` 用 `PyErr_GetRaisedException/SetCause/SetRaisedException` 补链。或退一步：codegen 里把"包装"推迟到所有变体都失败时，仅冷路径做。
- 收益：estimated（代理）`not_a_list_via_extract_enum` −15~35%。
- 风险：两种 restore 分支 + 丢弃路径语义；消息/cause 链必须逐字对账。

### B2. ≤3.11 的 lazy restore 少走 Fetch+Normalize **[已复核]**
- 位置：`src/err/err_state.rs:594-611`、`626-642`；3.12+ 分支（`613-623`）已经是 `raise_lazy` 一步。
- 成本：≤3.11 的 `restore` 对 Lazy 先 `raise_lazy`（SetObject），再 `PyErr_Fetch` + `PyErr_NormalizeException` + `PyErr_Restore`，三个多余 FFI；`take` 还会无条件 Normalize。
- 改法：Lazy 分支直接 `raise_lazy(py, lazy); return`（对齐 3.12）；`take` 里仅当 `pvalue` 不是异常实例时才 Normalize（`PyExceptionInstance_Check` 是内联 flags 读）。
- bench：`err_new_restore_and_fetch`（≤3.11）。
- 风险：`#[cfg(not(Py_3_12))]`；错误指示器允许未归一化，行为一致。

### B3. `**kwargs` 的 pyfunction 从 METH_VARARGS 切 METH_FASTCALL|KEYWORDS **[已复核]**
- 位置：`pyo3-macros-backend/src/method.rs:405-417`（注释："based on historical performance testing"）。
- 成本：`METH_VARARGS` 的 PyCFunction 没有 vectorcall → Python 侧每次调用构造 args tuple、走 `tp_call` 第二层；Rust→Python 方向的 kwnames 快路对这类被调方永远不命中，`PyObject_VectorcallDict` 再解包一次成 tuple；`(*args, **kwargs)` 还会在刚建好的 tuple 上再切一片。
- 改法：3.10+/非 abi3 判为 Fastcall；`extract_arguments_fastcall` 已完整支持 kwnames。
- 前置：语义决策——`f(**{})` 现在可能从 `Some(空 dict)` 变 `None`；要么接受并写文档/回归测试，要么显式补空 dict。
- bench：目前**完全没有** pyo3 侧 `**kwargs` 的点，需新增（`bench_trampoline` 加 `noop_kwargs(**kwargs)`）。
- 收益：结构性，可能是本清单最大的一项；风险在语义而非实现。

### B4. attach/TLS 合并 + 嵌套 attach 免本地探测 + POOL 布局 **[已复核（结构）/ 收益未测]**
- 位置：`src/internal/state.rs:87-92`（嵌套走 `assume`）、`151-158`（`assume` 每次 increment + drain）、`254-308`（`POOL: OnceLock<ReferencePool>`，`pending_count` 与 mutex 同行）。
- 现状：每次 `#[pyfunction]`/`#[pymethods]` 入口经 `AttachGuard::assume`，即使线程已附着、TLS 缓冲必空，也要付：`ATTACH_COUNT` TLS 读、increment TLS 改写、`TLS_PENDING_DECREFS` 取址 + `RefCell::borrow` + `Vec::is_empty`、`POOL.get()` 的 OnceLock acquire load、`pending_count` relaxed load。
- 改法（分三小步，可独立落地）：
  1. `increment_attach_count()` 返回 previous，与 `try_attach` 的读合并成一次 TLS 访问；
  2. `POOL` 直接 `static ReferencePool`（`new` 已是 const fn），`pending_count` 提成独立 `#[repr(align(64))] static` 原子，探测不再碰 OnceLock/共享 cache line；
  3. 给 TLS 结构加 `Cell<usize>` 长度镜像，空检查不 borrow；嵌套 `assume` 只查一条全局 relaxed 计数（保留"全局池非空必须排空"的测试语义），把本地 drain 留给 `ForbidAttaching::drop`。
- bench：`trampoline_noargs/one_arg`、`clean_attach`、`dirty_attach`、`drop_many_objects_without_gil`。
- 风险：`__traverse__` 期间 `Py::drop` 进 TLS 的反例必须用回归测试钉住；`AttachGuard::Drop` 的 GIL 释放顺序不能动。

### B5. 提取路径复用零计数迭代（map/set/Vec） **[已复核（dict.iter 每项 incref）]**
- 位置：`src/conversions/std/map.rs:139-149`、`hashbrown.rs:78-88`、`indexmap.rs:139-150`（`HashMap<String,T>` 每对 2 incref+2 decref）；`src/types/dict.rs:564-573`（`dict.iter()` 产出 owned）。
- 改法：把 `iter_extract` 的"纯读钩子"从密封的 `FastExtract` 泛化为 `FromPyObject` 上的隐藏默认方法（仅数值实现覆写，其余返回 None → 退回先钉住再转换），让 map/set/Vec 的 `FromPyObject` 也能走零计数快路。这正是 `sequence_extractor` 特化的既有先例（`src/conversion.rs:440-464`）。
- bench：`extract_hashmap/btreemap/hashbrown_map`。
- 风险：trait 新增隐藏方法（默认实现兼容）；dict 迭代器已有 free-threaded 临界区。

### B6. Decimal / BigInt 提取的错误与调用税 **[已复核]**
- Decimal：`src/conversions/rust_decimal.rs:65-75` 先 `obj.extract::<i64>()`；`Decimal` 没有 `__index__`，即使最终成功也让 CPython 构造一个 TypeError 再被冷路径 `PyErr_Clear`。改法：探测前先 `is_not_indexable`（`num.rs:698-726` 已按 cfg 矩阵处理），不可索引就跳过 int 探测。bench：`decimal_via_extract`。
- BigInt：`src/conversions/num_bigint.rs:131-173` 小整数也走 `int_to_u32_vec`（`_PyLong_NumBits` + `_PyLong_AsByteArray` + Vec 分配 + endian 回写）；失败走 `nb_index` → fetch 真异常。改法：先 `PyLong_AsLongLongAndOverflow` 无溢出直接 `BigInt::from`；失败用 `is_not_indexable` 惰性 TypeError；little-endian 目标跳过 `from_le` 回写。bench：`extract_bigint_small`、`extract_bigint_extract_fail`。

### B7. 3.14 的 str 快路 + format 中间缓冲 **[已复核]**
- `to_str`：MR19 的快路是 `not(Py_3_14)`，3.14 上每次 ASCII 提取仍走 `PyUnicode_AsUTF8AndSize`。CPython 3.14 非 limited 的 `state.compact/ascii` 仍是位域，可补一个 3.14 专用内联（排除 free-threaded，布局不同），data 用 `(op as *mut PyASCIIObject).add(1)`。bench：`extract_str_extract_success`、`extract_str_cast_success`。
- `PyString::from_fmt`（`src/types/string.rs:238-262`）：<3.14 是 `format!` → Rust `String`（8→16 两次扩容）→ `PyString::new`（再分配+拷贝），每次 3 次分配、2 次拷贝。改法：TLS scratch `String`（take/put，重入时退化为新建），`PyString::new` 后再归还；4KiB 上限防长驻。3.14 的 writer 也 `Create(0)` 起步（`src/fmt.rs:66-68`），可给保守初始容量或与 scratch 做 A/B。
- bench：`format_simple`、`extract_str_*`。

### B8. `identify_object_type` 的失败侧判定 **[代理报告，未复核 mro 等价性]**
- 位置：`pyo3-ffi/src/object.rs:387-395`（`PyType_IsSubtype`），`setobject.rs:104-107,143-146`。
- 现状：bench 顺序跑 14 个判定，其中 bytearray/float/frozenset/set 四个失败判定各调一次 `PyType_IsSubtype`（内部 `PySequence_Contains(mro)` + rich compare）；MR16 只优化了命中的第一次指针比较。
- 改法：只替换 `PyObject_TypeCheck` 与两个 set check 的调用点，用内联 mro 指针扫描（`tp_mro` + `PyTuple_GET_ITEM`），不一致再回退；cfg `not(any(Py_LIMITED_API, PyPy, GraalPy, Py_GIL_DISABLED))`。
- bench：`identify_object_type`。ABC 的两次 `PyObject_IsInstance` 是不可约成本，不要重写。

### B9. 调用协议的其余两处 **[已复核]**
- `call_method1(name, tuple)`：`Borrowed<PyTuple>` 只 override 了 `call`/`call_positional`，没有 override `call_method_positional`（`src/call.rs:69-79`），仍 getattr + call1。补一个 0/1/n 的 `VectorcallMethod` 实现即可（栈 `[receiver, items...]`）。
- `call`/`call_method` 的 0/1 参 tuple 形状：`Borrowed<PyTuple>::call_positional`（`src/call.rs:378-388`）不分派长度；可对 0/1 走 `CallNoArgs`/`CallOneArg`（`()` 的 `call` 同理），收益很小但零风险。
- bench：需新增 `call_method_one_arg_tuple` 等点。

### B10. 错误/属性匹配的物化税 **[已复核（is_instance 代码）/ 3.13 绑定已确认存在]**
- `hasattr`（`src/types/any.rs:984-991`）：先 getattr，失败再构造 AttributeError → fetch → 匹配类型。3.13+ 可直接 `PyObject_HasAttrWithError`（绑定在 `pyo3-ffi/src/object.rs:480`），`-1` 才 fetch。
- `PyErr::is_instance/of`（`src/err/mod.rs:435-449`）：`get_type()` 每次 incref、`T::type_object(py)` 再 incref；改为裸指针 `ptype_ptr()`（≤3.11 读 `ptype`；3.12+ 读 `Py_TYPE(pvalue)`）+ `type_object_raw`。
- `is_exact_instance`（`any.rs:1582-1584`）：`get_type().is(ty)` 有 incref/decref 往返，可 `ptr::eq(get_type_ptr(), ty.as_ptr())`；`is_subclass_of` 同理用 `type_object_raw`。
- 收益：Miss 路径/每次判定省 2–4 次 RMW 与一次异常物化；无现成 bench，建议加 `getattr_opt_miss`/`is_exact_instance` 点。

---

## 3. Tier C：微优化积压（有依据，但先测再做）

| 优化 | 位置 | 动作 | 备注 |
|---|---|---|---|
| `PoisonOnPanic` 成功路径 disarm | `src/err/err_state.rs:258-268` | 成功 store NORMALIZED 后 `mem::forget(guard)`/置空，避免必然失败的 locked CAS | 每次 normalize 省 1 条 `lock cmpxchg` |
| 去掉每次 normalize 的 `Accept` 屏障？ | `err_state.rs:120-143` | GIL 构建 fast-path `load` 可 Relaxed（需正式内存模型论证） | free-threaded 保持 Acquire |
| `PyErrState` 尺寸/字段 | `err_state.rs:31-49` | 线程 key 编码进 `state` 高位，删 `normalizing_thread`（−8B/次少一写） | 需全面复核等待/毒化 |
| set `len`/`pop` | `src/types/set.rs:127-129,186-189` | `PySet_GET_SIZE` 直读；`pop` 先判空避免空集合物化 KeyError | 随 A4 一起做 |
| `PyBytes::new_with` | `src/types/bytes.rs:99-108` | `PyBytes_AsString` → `PyBytes_AS_STRING`（MR18 同形） | 每次省 1 次调用 |
| `char` 转换 | `src/conversions/std/string.rs:89-100` | `PyUnicode_FromOrdinal` 命中 latin-1 单例，零分配 | 身份从"新建"变单例，需确认可接受 |
| tuple `nth` 冗余长度 | `src/types/tuple.rs:391-403` | 元组不可变，去掉 `min(tuple.len())`；顺带修 `index+n` 溢出 | 与 A3 叠加后 ≈0 |
| `LazyTypeObject` 重入锁 | `src/impl_/pyclass/lazy_type_object.rs:36,138-160,220` | `Mutex<Vec<ThreadId>>` → TLS 重入栈（每次 init 3 对 lock/unlock + Vec 分配） | `first_time_init` 冷路径 |
| 类型构建分配 | `src/pyclass/create_type_object.rs:118-122,184-238,542-548` | Vec 预留、sentinel `reserve_exact`、类名单次 CString 拼接 | `first_time_init` |
| getset `HashMap` | `create_type_object.rs:122,194-238` | 属性数 ≤8 时换 `Vec` 线性查找，免 SipHash+建表 | `first_time_init` |
| `PyDict` 公开借用迭代 | `src/types/dict.rs:476-485` | 已有 `pub(crate) unsafe iter_borrowed`，可公开（unsafe 契约） | 需 API owner 拍板 |
| 3.14 writer `WriteASCII` | `src/fmt.rs:118-128` | ASCII 片段走 `PyUnicodeWriter_WriteASCII`，免 UTF-8 重解码 | 需补 ffi 绑定，先看 profile |
| `METH_O` 单参位置限定 | `pyo3-macros-backend/src/method.rs:826-849` | 恰好 1 个位置限定参数时用 `METH_O`，跳过 output 数组/缺失检查 | 错误文案会变，需对账/opt-in |

---

## 4. 不在本清单 / 已知项

1. **MR11 的剩余部分**（`ClassInfo` 静态/Owned 双形态、cast 失败免引用计数）：当前 best 树只合了旗标子集，属"20 项未合完"，不是新发现。
2. **MR14/17 伪不朽**：当前树没有；若要 ≤3.11 的 `py_format!`/None 计数税，先把它们补上。B7 的"驻留分支省 incref"是**不碰对象模型**的替代，但需要改 `py_format!` 返回类型（breaking，已评估收益在 3.12+ 只有 1–2 ns）。
3. **`collect_generic_iterator`**：入口侧无可删动作（`PyObject_GetIter` + 每项 `PyIter_Next` + incref 是 API 语义），结论为负。
4. **ABC（`Sequence`/`Mapping`）判定**：`PyObject_IsInstance` 走 `ABCMeta.__instancecheck__`，不可退化成 `issubclass(Py_TYPE(o), abc)`（`__class__` 代理可改写），不要动。
5. **`Py_TYPE` 3.14 之外**：`Py_SIZE`/`Py_SET_SIZE` 已是字段读，无同类问题。

---

## 5. 建议执行批次

| 批次 | 内容 | 风险 | 测量 |
|---|---|---|---|
| B0 | A1（fmt 双求值）、A3（inline 批量）、A6（池容量）、C 表里的 `PyBytes::new_with`/set len/pop | 零语义 | 现成 bench 全覆盖 |
| B1 | A2（3.14 Py_TYPE）+ 放开 MR16 的 3.14 gate | 低（动 ffi，需全测） | `identify_object_type`、`iter_list/dict`、comparisons |
| B2 | A4（set 迭代）→ 接 `iter_extract`；A5（call_method kwargs） | 中 | `iter_set`、`call_method` |
| B3 | B1（惰性 cause）、B2（3.11 restore） | 中 | `not_a_list_via_extract_enum`、`err_new_restore_and_fetch` |
| B4 | B4（TLS/attach/POOL） | 中高（需不变量测试） | `trampoline_*`、`clean/dirty_attach`、`drop_many_objects_*` |
| B5 | B5（map/set/Vec 零计数）、B6（Decimal/BigInt） | 中 | `extract_hashmap`、`decimal_via_extract`、`extract_bigint_*` |
| B6 | B3（`**kwargs` 约定） | 语义决策 | 需先补 bench 点 |

---

## 6. 验证记录

- best 树构建/测试：`cargo test --lib` → **878 passed, 0 failed**（Python 3.14.4，rustc 1.95）。
- 我逐行复核过的关键事实：
  - `py_format!` 两个分支各展开一次 `format_args!`（`src/fmt.rs:41,50`）；
  - 3.14 非 limited 的 `Py_TYPE` 在 CPython 头文件是字段读、pyo3-ffi 却走 extern（`object.h:261-277` vs `object.rs:205-220`），且 `PyObject.ob_type` 字段存在；
  - `call_method` kwargs 分支确实是 getattr+call，`call_method0/1` 已是 `VectorcallMethod`；
  - `_PySet_NextEntry` 在 ffi 声明但全树无调用；符号在 3.14 DLL 中导出；
  - 池 drain 在 `took_from_tls == false` 时丢弃 swap 进来的容量（注释亦承认）；
  - `set_cause` 立即 `value()`/`into_value()` 物化两层异常；派生 enum/struct 失败包装确实调用它；
  - ≤3.11 `restore` 的 Lazy 分支走 `raise_lazy` + `Fetch` + `Normalize`，3.12 分支只 `raise_lazy`；
  - Decimal 先 probe i64、BigInt 小值走字节缓冲、map `IntoPyObject` 未 presize、`PyBytes::new_with` 用 `PyBytes_AsString`、L1 快路被 `not(Py_3_14)` 关闭、`assume()` 每次 drain；
  - 若干 `#[inline]` 缺失（list `len`/`get_item`、`dict_len`、`PyBytes::new`、num owned `into_pyobject` 等）。
- 仅代理报告、未逐行复核：`PyType_IsSubtype` 的 mro 等价性、`LazyTypeObject` 三对锁的具体次数、`PyUnicodeWriter` 3.14 位域细节、`METH_O` 错误文案差异、`HashMap` getset 的实际热点占比。
- 所有"预计/估算"数字来自子代理，未做两树 A/B；落地前按方法论第 6 步测量。
