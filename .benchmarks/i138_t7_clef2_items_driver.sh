#!/bin/sh
# i138 T7 — the clef-2 per-row re-run (5 suites, --dump-items) for the paired read.
# Hosted lane on m3 (overnight): the forwarder is REDEPLOYED here (bench 124's
# teardown killed it); bearer = CLOUDFLARE_OPS_API_TOKEN (Workers AI Run scope,
# verified by the 12-18 probe in rethink 072's custody note).
# Spend: ~$2 projected — the bench-124 full pass measured $1.94; the lane's
# pre-registered ceiling is $10 absolute (117 §2), this re-run keeps the total ~$4.
# Sanity at assembly: each suite's aggregate must reproduce bench 124 within
# sampling noise (the hosted answers are deterministic per bench 124 §4 except
# clinc150's one flagged divergence) — a mismatch is a harness drift, resolve
# before any paired verdict reads these rows.
set -e
cd /Users/kat/git/riir-reflex

# forwarder: up if anything answers on 8792; else start one (idempotent).
# ⚠ 8791 is SQUATTED on this box (a seal-tactics static_serve.py since 12-21 19:50 —
# PID 68237, another lane's dev server, not killed): our forwarder moves to 8792.
if ! curl -s --max-time 2 -o /dev/null http://127.0.0.1:8792/ 2>/dev/null; then
  echo "[t7clef2] starting forwarder on 8792"
  set -a; . /Users/kat/git/riir-refine/.env; set +a
  FWD_PORT=8792 CLEF_BEARER="$CLOUDFLARE_OPS_API_TOKEN" nohup node .raw/clef_fwd/forwarder.mjs \
    > .raw/clef_fwd/fwd_t7.log 2>&1 &
  sleep 2
fi
curl -s --max-time 2 -o /dev/null http://127.0.0.1:8792/ || { echo "forwarder down — refuse"; exit 2; }

# ⚠ build with the bench-124 posture (laya feature TRUE — the corpus-optional
# machinery suites when2call/bfcl are LLM-lane-only and SKIP without it; a
# default-features build silently skips them as absences):
cargo build --release --features laya-riir --bin harness

export CLEF_MODEL=clef-2
export CLEF_ACCOUNT_ID=7e11517c4dd4f6e9cede7da9b60d66eb
export CLEF_SERVE_URL=http://127.0.0.1:8792
export CLEF_SMOKE_MAX_CASES=20000
export SEAL_OPTIONS_FILE=""

OUT=.benchmarks/i138_t7_clef2_items
mkdir -p "$OUT"

lane() {
  tag="$1"; shift
  for s in "$@"; do
    echo "[lane$tag $(date -u +%H:%M:%SZ)] starting $s"
    target/release/harness --skip-laya --clef --dump-items --suites "$s" \
      --out "$OUT/$s" >> "$OUT/lane$tag.log" 2>&1 \
      && echo "[lane$tag $(date -u +%H:%M:%SZ)] $s OK" \
      || echo "[lane$tag $(date -u +%H:%M:%SZ)] $s FAILED (see lane$tag.log)"
  done
}
lane A api_bank banking77 &
PA=$!
lane B when2call &
PB=$!
lane C bfcl clinc150 &
PC=$!
wait $PA $PB $PC

# land the artifacts
git add "$OUT"
git commit -m "bench(i138 T7): the clef-2 per-row re-run (--dump-items, 5 suites, 3 lanes) — the pairing substrate for the our-stack cells [m3]"
git pull --rebase origin develop 2>/dev/null || true
git push origin HEAD:develop
echo "T7_CLEF2_ITEMS_DONE"
