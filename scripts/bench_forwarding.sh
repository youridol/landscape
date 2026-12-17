#!/usr/bin/env bash
# 转发延迟基线参考记录 —— 阶段 4 参考记录，不阻塞（用户 2026-12-18 选 2A）。
#
# 用法：
#   ./scripts/bench_forwarding.sh --record-baseline  [baseline.json]
#   ./scripts/bench_forwarding.sh --compare-baseline [baseline.json]
#
# --record-baseline  跑既有 eBPF 数据面微基准（BPF_PROG_TEST_RUN，repeat=256），
#                    把每项的 med 值（ns）记成基线 JSON：
#                    {commit, kernel, cpu, p50_us, p99_us, date}
# --compare-baseline 再跑一遍并逐项对比 med 值；退化超过 BASELINE_TOLERANCE_PCT
#                    （默认 20）只记 WARN，不再非零退出（2A：不阻塞参考记录）。
#
# 口径：这里是 per-lookup 的微基准（min/med ns），不是端到端 P99 转发延迟。
# 端到端 P99 需要真实转发路径，由阶段 4 门禁（E4.4）补；未采到就不填数字。
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DEFAULT_BASELINE="$SCRIPT_DIR/bench_forwarding_baseline.json"
TOLERANCE_PCT="${BASELINE_TOLERANCE_PCT:-20}"

usage() {
    sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'
}

run_bench() {
    (cd "$ROOT" && cargo test -p landscape-ebpf --lib --features bpf-test bench:: -- --ignored --nocapture 2>&1)
}

case "${1:---usage}" in
    --record-baseline|--compare-baseline)
        BASELINE="${2:-$DEFAULT_BASELINE}"
        RAW="$(run_bench)"
        printf '%s\n' "$RAW" | tail -3 >&2
        printf '%s\n' "$RAW" | grep -q 'test result: ok' || { echo "bench 未通过" >&2; exit 1; }
        RAW_FILE="$(mktemp)"
        trap 'rm -f "$RAW_FILE"' EXIT
        printf '%s\n' "$RAW" > "$RAW_FILE"
        ;;
    -h|--help|--usage) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
esac

if [ "$1" = "--record-baseline" ]; then
    COMMIT="$(git -C "$ROOT" rev-parse --short HEAD)"
    KERNEL="$(uname -r)"
    CPU="$(awk -F': ' '/^model name/{print $2; exit}' /proc/cpuinfo)"
    DATE="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    python3 - "$BASELINE" "$COMMIT" "$KERNEL" "$CPU" "$DATE" "$RAW_FILE" <<'PY'
import json, re, sys
out, commit, kernel, cpu, date, rawfile = sys.argv[1:7]
med = {}
for line in open(rawfile):
    m = re.search(r'^(\S+)\s+per-run\(min/med\)\s+([0-9.]+)/\s*([0-9.]+) ns', line)
    if m:
        med[m.group(1)] = float(m.group(3))
json.dump(
    {"commit": commit, "kernel": kernel, "cpu": cpu, "date": date,
     "p50_us": None, "p99_us": None,
     "note": "per-lookup bench med ns; end-to-end P99 not measured",
     "med_ns": med},
    open(out, "w"), ensure_ascii=False, indent=2)
print("baseline written:", out)
PY
    exit 0
fi

[ -f "$BASELINE" ] || { echo "baseline 不存在: $BASELINE" >&2; exit 1; }
python3 - "$BASELINE" "$TOLERANCE_PCT" "$RAW_FILE" <<'PY'
import json, re, sys
base = json.load(open(sys.argv[1])); tol = float(sys.argv[2]); rawfile = sys.argv[3]
now = {}
for line in open(rawfile):
    m = re.search(r'^(\S+)\s+per-run\(min/med\)\s+[0-9.]+/\s*([0-9.]+) ns', line)
    if m:
        now[m.group(1)] = float(m.group(2))
fail = False
for name, b in base.get("med_ns", {}).items():
    n = now.get(name)
    if n is None:
        print(f"{name:44} missing in current run"); continue
    pct = (n - b) / b * 100 if b else 0
    bad = pct > tol
    print(f"{name:44} base={b:<8} now={n:<8} {pct:+.1f}% {'WARN' if bad else 'ok'}")
    fail = fail or bad
if fail:
    print(f"基线对比：退化超过 {tol}%（仅为参考，不阻塞；用户 2026-12-18 选 2A）")
else:
    print("baseline compare: ok")
PY
