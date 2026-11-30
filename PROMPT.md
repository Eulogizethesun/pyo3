# 长跑会话入口（每轮由 rb-longrun 调起）

## 轮首必读

1. 读 `PROGRESS.md`，找到第一个未完成的 phase；只做它当前的一个 stage。
2. 若存在 `.rb-plan-update.md` / `RB_PLAN_UPDATE`，先按标记重读 `RB_PLAN_FILE`（本轮预计没有）。
3. 读 `PLAN.md` 的用户裁决与验收；读 `perf-report/METHODOLOGY.md` 的 8 类税与阶梯。

## 硬约束

- **禁止 `git push`、改 remote、访问 GitHub、开 MR**；只允许本地 commit。
- 不改 `PLAN.md`；不改 `perf-report/PERF_REPORT.md`、`METHODOLOGY.md`、`NEXT_OPTIMIZATIONS.md`；只新增 `CANDIDATES-ROUND2.md`、`RESULTS-ROUND2.md`。
- 所有 cargo 命令加 `--offline`；基准必须用 `workflow/bench.sh`（已用 `--manifest-path pyo3-benches/Cargo.toml`；`pyo3-benches` 是独立包）。
- **长命令必须前台执行**：Bash 工具显式设置 `timeout`（例如 600000ms；cargo test 同理），**不要用后台运行**——会话结束会杀掉后台进程，基准会半途截断。基准按「每次 1 轮、追加到同一文件」分三次调用：`bash workflow/bench.sh <TGT> <OUT> 1`（重复 3 次）。
- 不使用共享 target 目录；目标目录在仓库外（见 PLAN）。
- 不许改 bench 定义、不许跳过测试、不许用睡眠代替断言。
- 提交时只 `git add` 明确文件（源码 / `PROGRESS.md` / `perf-report/*ROUND2*`）；不要提交 `.omc/`、`workflow/baseline/`、`workflow/ab/`、`workflow/final/`。

## 当前 phase 的动作

### p0 基线复核
```bash
CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
mkdir -p workflow/baseline
bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/baseline/head.txt 1   # 重复 3 次
```
把测试结果（passed 数）与基线文件路径写进 PROGRESS；commit（含 `workflow/` 脚本与基线文件）。

### p1 候选分诊
- 读 `perf-report/NEXT_OPTIMIZATIONS.md`、`perf-report/PERF_REPORT.md`、相关源码与 bencher 定义；
- 产出 `perf-report/CANDIDATES-ROUND2.md`：≥10 条，每条含 `文件:行`、税种、对应 bench 点、预期、风险、可测性、优先级；
- 单列「不建议做 / 无 bench 覆盖」的候选及理由；
- commit。

### p2 实现与单点验证（每轮只处理一个候选）
1. 从 `CANDIDATES-ROUND2.md` 取优先级最高且未判定的候选；记录当前 `git rev-parse --short HEAD` 为 base。
2. 确认工作区干净；先测基线（当前 HEAD）：
   ```bash
   bash workflow/bench.sh C:/myprogram/code/py03/target-lr-base workflow/ab/base-<id>.txt 1   # 重复 3 次
   ```
3. 做**最小实现**；跑定向测试与全量 lib 测试：
   ```bash
   CARGO_TARGET_DIR=C:/myprogram/code/py03/target-longrun-gate cargo test --lib --offline -q
   ```
4. 测优化树：
   ```bash
   bash workflow/bench.sh C:/myprogram/code/py03/target-lr-opt workflow/ab/opt-<id>.txt 1   # 重复 3 次
   python workflow/compare.py workflow/ab/base-<id>.txt workflow/ab/opt-<id>.txt
   ```
5. 判定（严格按 PLAN）：
   - 目标点中位数改善 ≥5%，且同 bench 文件的 1–2 个对照点在 ±3% 内 → **accept**，commit；
   - 否则 → **reject**：`git checkout -- .`，新文件 `git clean -fd`（不要动 `workflow/` 与 `perf-report/` 里要保留的记录），记录负结果。
6. 把 `base/opt` 中位数、命令、原始文件路径、accept/reject、原因写进 `RESULTS-ROUND2.md` 与 PROGRESS；commit。
7. 若实现无法在本轮内完成：立即回退，把候选标 `deferred` 并写原因，本轮只提交记录。

### p3 洁净收口
- 记录 p2 起始 sha（`P2_BASE`）与最终 HEAD；
- 建独立基线工作树（只读用）：
  ```bash
  git worktree add ../lr-clean-base <P2_BASE>
  ```
- 交替 3 轮：
  ```bash
  cd ../lr-clean-base && bash workflow/bench.sh C:/myprogram/code/py03/target-lr-clean-base workflow/final/base.txt 1   # 重复 3 次 && cd - >/dev/null
  bash workflow/bench.sh C:/myprogram/code/py03/target-lr-clean-opt  workflow/final/opt.txt  1   # 重复 3 次
  ```
- `python workflow/compare.py workflow/final/base.txt workflow/final/opt.txt`，把最终表与分组几何平均写进 `RESULTS-ROUND2.md`；commit。
- 收尾时 `git worktree remove ../lr-clean-base`。

### p4 报告与收尾
- 补全 `RESULTS-ROUND2.md`：背景、候选、逐条 A/B、最终洁净表、接受/拒绝清单、适用面（abi3/3.14/free-threaded）、复现；
- `PROGRESS.md` 全部 phase 标 done（写验证结果），`Updated` 更新时间；
- 写 `workflow/campaign-done`；
- commit；本轮结束后门禁应退出 0。

## 记录要求

- 每轮更新 `PROGRESS.md`：done 写证据（命令 + 结果或 `文件:行`），下一项 `in-progress`，写 `Next`，更新 `Updated` 与轮次日志。
- 证据只认：测试输出、bench 原始文件、`compare.py` 输出。没有这些就不算完成。
- 报告与结论用中文；代码标识符、bench 点名保持英文。
- 如果一轮没做出可验证的进展，如实写「本轮无接受项」，不要伪造。
