#!/bin/sh
# i138 T7 (cont.) — the our-stack cells bmo could NOT run: bmo's .raw/datasets pool
# carries only banking77 (clinc150/when2call/bfcl/api_bank all absent — the groupB
# run was 0 suites / 3 absences, recorded at reflex c4f2149). This driver runs the
# SAME bench-111 postures on AMO (the bench-111 box: full .raw/datasets pool,
# laya-riir-metal, LAYA_DEVICE=metal) + --dump-items:
#   groupA2 (cascade posture): clinc150
#   groupB2 (laya-only):       when2call, bfcl, api_bank
# banking77 is DONE (groupA at c4f2149; the incumbent hybrid rides bench 087's
# per-row predictions). Accuracy rows are load-invariant (bench 111 law); latency
# stays disclosed, never quoted. Runs on amo --shared; bench_preflight gates the
# launch honestly (a refusal = exit 3, re-book in a quieter window).
set -e
GH=https://github.com/riir-ai/riir-reflex.git
cd "$HOME/git/riir-reflex" || exit 2
git fetch "$GH" develop
git merge --ff-only FETCH_HEAD 2>/dev/null || git checkout --detach FETCH_HEAD
if git status --porcelain | grep -v '^??' >/dev/null 2>&1; then
  echo "T7 AMO DRIVER: tracked dirt in the checkout — refuse"; exit 2
fi
echo "[t7amo] datasets pool:"; ls .raw/datasets | head -12
for s in clinc150 when2call bfcl api_bank; do
  [ -d ".raw/datasets/$s" ] || { echo "MISSING dataset pool $s on amo — refuse"; exit 2; }
done
echo "[t7amo] building harness (release, laya-riir-metal)"
cargo build --release --features laya-riir-metal --bin harness
sh scripts/bench_preflight.sh || { echo "T7 AMO DRIVER: bench_preflight refused — honest stop"; exit 3; }

OUT=.benchmarks/i138_t7_stack_cells_amo
mkdir -p "$OUT"

echo "[t7amo $(date -u +%H:%M:%SZ)] groupA2: cascade posture, clinc150"
LAYA_DEVICE=metal target/release/harness \
  --datasets-dir .raw/datasets \
  --cascade --cascade-worthiness --cascade-worthiness-margin 0.16 \
  --nb-select --oc-select --ridge-select --gate-fit-selection --gate-distance-only \
  --dump-items --suites clinc150 \
  --out "$OUT/groupA2" >> "$OUT/groupA2.log" 2>&1 \
  && echo "[t7amo] groupA2 OK" || { echo "[t7amo] groupA2 FAILED (see groupA2.log)"; exit 1; }

echo "[t7amo $(date -u +%H:%M:%SZ)] groupB2: laya-only, when2call+bfcl+api_bank"
LAYA_DEVICE=metal target/release/harness \
  --datasets-dir .raw/datasets \
  --dump-items --suites when2call,bfcl,api_bank \
  --out "$OUT/groupB2" >> "$OUT/groupB2.log" 2>&1 \
  && echo "[t7amo] groupB2 OK" || { echo "[t7amo] groupB2 FAILED (see groupB2.log)"; exit 1; }

git add "$OUT"
git commit -m "bench(i138 T7): the our-stack cells on amo (clinc150 cascade + when2call/bfcl/api_bank laya, --dump-items) [amo]"
git pull --rebase "$GH" develop 2>/dev/null || true
git push "$GH" HEAD:develop || { echo 'GitHub push FAILED — side-branch fallback'; git push origin HEAD:refs/heads/i138-t7-artifacts2; }
echo "T7_STACK_AMO_DONE"
