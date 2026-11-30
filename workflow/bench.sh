#!/usr/bin/env bash
# Usage: bash workflow/bench.sh <CARGO_TARGET_DIR> <output-file> [rounds]
# Runs the fixed campaign bench points, appending bencher lines tagged with the round.
set -u
TGT=$1
OUT=$2
ROUNDS=${3:-3}
cd "$(dirname "$0")/.." || exit 1
mkdir -p "$(dirname "$OUT")"

POINTS=(
  "bench_list iter_list"
  "bench_list list_get_item"
  "bench_dict iter_dict"
  "bench_dict dict_get_item"
  "bench_set iter_set"
  "bench_set set_new"
  "bench_extract extract_str_extract_success"
  "bench_extract extract_int_extract_success"
  "bench_decimal decimal_via_extract"
  "bench_bigint extract_bigint_small"
  "bench_comparisons ordered_"
  "bench_any identify_object_type"
  "bench_py drop_many_objects_multiple_threads"
  "bench_tuple tuple_into_pyobject"
  "bench_tuple tuple_nth"
)

for r in $(seq 1 "$ROUNDS"); do
  for p in "${POINTS[@]}"; do
    set -- $p
    CARGO_TARGET_DIR="$TGT" cargo bench --offline -q --manifest-path pyo3-benches/Cargo.toml --bench "$1" -- \
      --output-format bencher --sample-size 20 --measurement-time 2 --warm-up-time 1 "$2" \
      2>/dev/null | grep '^test ' | sed "s/^/r$r /" >> "$OUT"
  done
done
echo "bench done: $OUT"
