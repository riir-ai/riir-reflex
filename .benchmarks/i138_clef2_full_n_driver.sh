#!/bin/sh
# i138 T4 — the clef-2 full-N hosted panel-subset run (5 suites, 2 parallel lanes).
# Lane A: api_bank -> banking77 -> clinc150   (~15.6 h)
# Lane B: when2call -> bfcl                    (~11.6 h)
# Each suite = one harness invocation -> its own out dir (durable progress,
# per-suite records). The lane's own census gates each invocation at the $10
# ceiling; CLEF_SMOKE_MAX_CASES is raised above each suite's N (the clef-2
# dollar ceiling is the real gate; CLEF_ALLOW_UNCAPPED is never set).
set -e
cd /Users/kat/git/riir-reflex
export CLEF_MODEL=clef-2
export CLEF_ACCOUNT_ID=7e11517c4dd4f6e9cede7da9b60d66eb
export CLEF_SERVE_URL=http://127.0.0.1:8791
export CLEF_SMOKE_MAX_CASES=20000
export SEAL_OPTIONS_FILE=""

OUT=.benchmarks/i138_clef2_full_n
mkdir -p "$OUT"

lane_a() {
  for suite in api_bank banking77 clinc150; do
    echo "[laneA $(date -u +%H:%M:%SZ)] starting $suite"
    target/release/harness --skip-laya --clef --suites "$suite" \
      --out "$OUT/$suite" >> "$OUT/laneA.log" 2>&1 \
      && echo "[laneA $(date -u +%H:%M:%SZ)] $suite OK" \
      || echo "[laneA $(date -u +%H:%M:%SZ)] $suite FAILED (see laneA.log)"
  done
  echo "[laneA $(date -u +%H:%M:%SZ)] lane A complete"
}

lane_b() {
  for suite in when2call bfcl; do
    echo "[laneB $(date -u +%H:%M:%SZ)] starting $suite"
    target/release/harness --skip-laya --clef --suites "$suite" \
      --out "$OUT/$suite" >> "$OUT/laneB.log" 2>&1 \
      && echo "[laneB $(date -u +%H:%M:%SZ)] $suite OK" \
      || echo "[laneB $(date -u +%H:%M:%SZ)] $suite FAILED (see laneB.log)"
  done
  echo "[laneB $(date -u +%H:%M:%SZ)] lane B complete"
}

lane_a &
A_PID=$!
lane_b &
B_PID=$!
wait $A_PID $B_PID
echo "[driver $(date -u +%H:%M:%SZ)] ALL SUITES COMPLETE"
