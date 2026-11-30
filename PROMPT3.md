# Round 3 长跑会话入口（每轮由 rb-longrun 调起）

## 轮首必读

1. 读 `PROGRESS3.md`，找到第一个未完成的 phase；只做它当前的一个 stage。
2. 读 `PLAN3.md` 的候选细节与门槛；测量口径与第二轮一致。
3. 若存在 `.rb-plan-update.md`，按标记重读 `RB_PLAN_FILE`（预计没有）。

## 硬约束

- **禁止 `git push` / 改 remote / 访问 GitHub / 开 MR**；只允许本地 commit。
- 不改 `PLAN3.md`、`PROMPT3.md`、`perf-report/PERF_REPORT.md`、`METHODOLOGY.md`、`NEXT_OPTIMIZATIONS.md`、`RESULTS-ROUND2.md`、`CANDIDATES-ROUND2.md`；只新增 `perf-report/RESULTS-ROUND3.md`。
- 所有 cargo 命令加 `--offline`；基准必须用 `workflow/bench.sh`（已用 `--manifest-path pyo3-benches/Cargo.toml`）。
- **长命令前台执行**：Bash 工具 timeout 设 600000ms，不要后台；基准每次 1 轮、重复 3 次追加到同一文件。
- 不使用共享 target 目录；目标目录在仓库外（见 PLAN3）。
- 不提交 `.omc/`、`workflow3/baseline`、`workflow/ab3`、`workflow/final3`。

## 当前 phase 的动作

### p0 基线确认
```bash
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
mkdir -p workflow3/baseline
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow3/baseline/head.txt 1   # 重复 3 次
```
记录 `P3_BASE=$(git rev-parse --short HEAD)`、测试结果与基线路径；commit（含 PLAN3/PROMPT3/PROGRESS3/gate3/session3/token3 与本文件）。

### p1 候选判定（每轮一个候选，按 R2-03 → R2-04 → R2-05 → R2-09 → R2-10）
1. 确认工作区干净、HEAD 为当前基线；先测基线 3 轮：
   ```bash
   bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab3/base-<id>.txt 1   # ×3
   ```
2. 做最小实现；跑定向测试与全量测试（timeout 600000）：
   ```bash
   CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
   ```
3. 测优化树 3 轮：
   ```bash
   bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab3/opt-<id>.txt 1   # ×3
   python workflow/compare.py workflow/ab3/base-<id>.txt workflow/ab3/opt-<id>.txt
   ```
4. 判定：目标点 ≥5% 且同文件独立对照点 ±3% → accept 并 commit；否则 revert（`git checkout -- .`；新文件 `git clean -fd` 但保留记录），记录负结果。
5. 更新 `RESULTS-ROUND3.md`（候选、实现、命令、中位数、判定、适用面）与 `PROGRESS3.md`；commit。
6. 若实现无法在本轮完成：回退并标 deferred，提交记录。

### p2 洁净收口
```bash
git worktree add ../lr-clean-base3 <P3_BASE>
# 交替 3 轮（每轮在对应树内执行）
(cd ../lr-clean-base3 && bash workflow/bench.sh C:/myprogram/code/py03/target-lr3-clean-base \
   C:/myprogram/code/py03/longrun-opt/workflow/final3/base.txt 1)
bash workflow/bench.sh C:/myprogram/code/py03/target-lr3-clean-opt workflow/final3/opt.txt 1
python workflow/compare.py workflow/final3/base.txt workflow/final3/opt.txt
git worktree remove ../lr-clean-base3
```
把最终表与分组几何平均写进 `RESULTS-ROUND3.md`；commit。

### p3 收尾
- 补全报告（背景、逐候选、最终表、接受/拒绝、适用面、复现）；
- `PROGRESS3.md` 全部 done 并写证据；写 `workflow/campaign-done3`；commit；门禁应退 0。

## 记录要求

- 每轮更新 `PROGRESS3.md`：done 写证据（命令 + 结果或 `文件:行`），下一项 `in-progress`，写 `Next`，更新 `Updated` 与轮次日志。
- 布局效应如实记录：同一源码不同构建目录的差异不得归因给补丁，也不得隐瞒。
- 没有可验证进展就写「本轮无接受项」，不要伪造。
