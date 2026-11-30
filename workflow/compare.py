#!/usr/bin/env python3
"""Compare two workflow/bench.sh outputs (medians per bench point).

Usage: python workflow/compare.py <base.txt> <opt.txt>
"""
import collections
import re
import statistics
import sys

# bench.sh 输出的行可能带 bench 二进制名（如 `bench_list test iter_list ...`），
# 也可能只有 libtest 行（如 `test iter_list ...`），前缀名可选。
LINE = re.compile(
    r"^r(\d+)\s+(?:(\S+)\s+)?test\s+(\S+)\s+\.\.\.\s+bench:\s+(\d+)\s+ns/iter"
)


def load(path):
    data = collections.defaultdict(list)
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            m = LINE.match(line.strip())
            if m:
                data[(m.group(2) or "", m.group(3))].append(int(m.group(4)))
    return data


def main():
    base = load(sys.argv[1])
    opt = load(sys.argv[2])
    print(f"{'bench point':52s} {'base ns':>10s} {'opt ns':>10s} {'delta':>8s}  n")
    rows = []
    for key in sorted(set(base) & set(opt)):
        mb, mo = statistics.median(base[key]), statistics.median(opt[key])
        delta = 100.0 * (mo - mb) / mb if mb else 0.0
        rows.append((key[0], key[1], mb, mo, delta))
        print(f"{key[0] + '::' + key[1]:52s} {mb:10.0f} {mo:10.0f} {delta:+7.1f}%  "
              f"{len(base[key])}/{len(opt[key])}")
    if rows:
        improved = [r for r in rows if r[4] <= -5.0]
        print(f"\nimproved >=5%: {len(improved)}/{len(rows)}")
        for r in improved:
            print(f"  {r[0]}::{r[1]} {r[4]:+.1f}%")


if __name__ == "__main__":
    main()
