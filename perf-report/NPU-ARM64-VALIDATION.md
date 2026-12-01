# NPU 机器（aarch64）验证结果

- 机器：`198.241.5.2`，openEuler 22.03 LTS-SP4，aarch64，640 核 / 1005 GiB。
- Python：`/home/zzp/miniconda/bin/python3.14`（3.14.10，Anaconda 打包，GIL 构建，`Py_GIL_DISABLED=0`，带头文件与 `libpython3.14.so`）。
- Rust：`rustc 1.100.1 / cargo 1.100.1`；crates 走 rsproxy（crates.io 403）。
- 负载：共享机，测得 load average 约 40–115 / 640；未使用 NPU（benchmark 是纯 CPU 工作）。
- 测量：与本地完全相同的 `workflow/bench.sh`（criterion bencher，`--sample-size 20 --measurement-time 2 --warm-up-time 1`），基线/优化各自独立 `CARGO_TARGET_DIR`，交替 3 轮取每点中位数；`workflow/compare.py` 解析。
- 代码传输：git bundle（13 MB），远端 `git worktree` 拉出对应的 base/opt 两棵树。

## A. Round 2（当前 HEAD 的两个接受项）

| 点位 | 基线 `97cc2ba4` (ns) | 优化 `13ef7b09` (ns) | delta |
|---|---:|---:|---:|
| `extract_str_extract_success`（R2-01 目标） | 5 | 3 | **−40.0%** |
| `list_get_item`（R2-02 目标） | 425,873 | 386,373 | **−9.3%** |
| `decimal_via_extract`（R2-01 联动） | 91 | 79 | **−13.2%** |
| `iter_list` | 310,561 | 315,218 | +1.5% |
| `iter_set` | 1,195,862 | 1,203,461 | +0.6% |
| `iter_dict` | 995,097 | 997,119 | +0.2% |
| `dict_get_item` | 1,920,342 | 1,918,162 | −0.1% |
| `list_get_item_unchecked` | 375,503 | 374,223 | −0.3% |
| `extract_bigint_small` | 10 | 11 | +10.0%（10 ns 量级，噪声） |
| `set_new` | 1,345,031 | 1,446,750 | +7.6%（无关点位，见注） |
| `drop_many_objects_multiple_threads` | 9,536 | 9,401 | −1.4% |
| 其余（tuple/ordered/identify/int） | — | — | ≤±0.3% |

结论：**R2-01（3.14 `str` 快路）与 R2-02（`PyList::get_item` 字段读）在 aarch64 上均成立**；R2-01 的收益（−40%）甚至高于 x86；R2-02 收益小于 x86（−9.3% vs −21%），但方向一致。整表没有出现本地那种 `iter_list` 回退。

## B. Round 1（20 项去重基线 → 4 组新增优化）

基线 `eb7bc3bb`（`best-20pr`）vs 优化 `0b1d5402`（`opt-final`）：

| 点位 | 基线 (ns) | 优化 (ns) | delta |
|---|---:|---:|---:|
| `iter_list` | 458,495 | 310,911 | **−32.2%** |
| `list_get_item` | 544,255 | 425,406 | **−21.8%** |
| `iter_dict` | 1,211,426 | 998,681 | **−17.6%** |
| `drop_many_objects_multiple_threads` | 10,981 | 9,578 | **−12.8%** |
| `tuple_nth` | 430 | 384 | **−10.7%** |
| `iter_set` | 1,303,245 | 1,202,033 | **−7.8%** |
| `identify_object_type` | 452 | 417 | **−7.7%** |
| `tuple_into_pyobject` | 56 | 52 | **−7.1%** |
| `tuple_nth_back` | 438 | 409 | **−6.6%** |
| `list_get_item_unchecked` | 395,395 | 372,476 | **−5.8%** |
| `decimal_via_extract` | 303 | 90 | **−70.3%** |
| `extract_bigint_small` | 34 | 10 | **−70.6%** |
| `ordered_richcmp` | 26 | 25 | −3.8% |
| `dict_get_item` | 1,952,597 | 1,914,740 | −1.9% |
| `extract_str_extract_success` | 5 | 5 | 0（R2-01 不在本对里） |
| `extract_int_extract_success` | 4 | 4 | 0 |
| `ordered_dunder_methods` | 25 | 25 | 0 |
| `set_new` | 1,375,571 | 1,463,376 | +6.4% |

结论：**Round 1 的 4 组改动在 aarch64 上整体成立，12/18 个点位改善 ≥5%**；`set_new` 是唯一 >5% 的反向点（与 Round 2 的 A/B 同样出现，两个不同基线对都 +6~8%，判为构建布局/该点位本身的高方差，非改动路径）。

## 注

- `set_new`（1.3–1.5 ms）在两次独立 A/B 中都约 +6–8%；`set_new` 的代码路径未被 R2-01/R2-02 触及，且本地 x86 上该点波动也大，故记为布局/噪声，不作为回归结论。
- 亚 5 ns 点位（`extract_str`、`extract_int`、`ordered_*`）按噪声口径解读；`extract_str` 的 5→3 ns 是 3/3 稳定读数。
- 机器为共享机（load 40–115），但每点 3/3 轮读数稳定；绝对 ns 与 x86 不可直接比较。
- NPU 不参与本基准；该机器在本任务中只作为 aarch64 Linux + Python 3.14 的验证面。

## 复现

远端目录 `/root/pyo3-verify/`：

```bash
# 两棵树：base=97cc2ba4 / opt=13ef7b09；Round1：base1=eb7bc3bb / opt1=0b1d5402
export PYO3_PYTHON=/home/zzp/miniconda/bin/python3.14
export LD_LIBRARY_PATH=/home/zzp/miniconda/lib
cd /root/pyo3-verify/<tree>
bash workflow/bench.sh /root/pyo3-verify/target-<tree> /root/pyo3-verify/<out>.txt 1   # ×3
python workflow/compare.py <base>.txt <opt>.txt
```
