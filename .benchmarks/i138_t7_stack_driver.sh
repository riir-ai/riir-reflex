#!/bin/sh
# i138 T7 — the our-stack paired-read cells (rethink 072 T3 / reflex 138 T7).
# Mirrors bench 111's postures (amo, reflex 5c57038, laya-riir-metal, LAYA_DEVICE=metal,
# datasets .raw/datasets) restricted to the bench-124 panel suites, plus --dump-items
# so the paired per-row bootstrap has a substrate on our side:
#   group A (Bench-066 canonical cascade posture): banking77, clinc150
#     -> A0 + ENC + cascade per-row dumps (A0 rides where the corpus exists)
#   group B (laya-only): when2call, bfcl, api_bank
#     -> ENC per-row dumps (modelless refused by the corpus-optional suites, disclosed)
# banking77's incumbent hybrid (ESC-composed) does NOT rerun here: bench 087's
# results.json carries per-row predictions [case_idx, q_idx, gate, cheap_ok, think_ok,
# cheap_pick, think_pick, cheap_us] on the SAME test digest (fnv1a64-dd8ab35333abb82a)
# the clef-2 row pairs against; the assembly step derives composed picks from it.
# Accuracy rows are load-invariant (bench 111 record law); latency stays disclosed,
# never quoted. Runs EXCLUSIVE on bmo (queued behind the sheriff via rig run).
set -e
GH=https://github.com/riir-ai/riir-reflex.git
# bmo's origin may point at the amo clone, not GitHub — fetch/push the GitHub URL explicitly
cd "$HOME/git/riir-reflex" || exit 2
git fetch "$GH" develop
git merge --ff-only FETCH_HEAD 2>/dev/null || git checkout --detach FETCH_HEAD
if git status --porcelain | grep -v '^??' >/dev/null 2>&1; then
  echo "T7 STACK DRIVER: tracked dirt in the checkout — refuse (another lane's tree)"; exit 2
fi
echo "[t7stack] building harness (release, laya-riir-metal)"
cargo build --release --features laya-riir-metal --bin harness
echo "[t7stack] datasets pool:"; ls .raw/datasets 2>/dev/null | head -5 || { echo "MISSING .raw/datasets — refuse"; exit 2; }
sh scripts/bench_preflight.sh || { echo "T7 STACK DRIVER: bench_preflight refused the box — honest stop"; exit 3; }

OUT=.benchmarks/i138_t7_stack_cells
mkdir -p "$OUT"

echo "[t7stack $(date -u +%H:%M:%SZ)] group A: cascade posture, banking77+clinc150"
LAYA_DEVICE=metal target/release/harness \
  --datasets-dir .raw/datasets \
  --cascade --cascade-worthiness --cascade-worthiness-margin 0.16 \
  --nb-select --oc-select --ridge-select --gate-fit-selection --gate-distance-only \
  --dump-items --suites banking77,clinc150 \
  --out "$OUT/groupA" >> "$OUT/groupA.log" 2>&1 \
  && echo "[t7stack] groupA OK" || { echo "[t7stack] groupA FAILED (see groupA.log)"; exit 1; }

echo "[t7stack $(date -u +%H:%M:%SZ)] group B: laya-only, when2call+bfcl+api_bank"
LAYA_DEVICE=metal target/release/harness \
  --datasets-dir .raw/datasets \
  --dump-items --suites when2call,bfcl,api_bank \
  --out "$OUT/groupB" >> "$OUT/groupB.log" 2>&1 \
  && echo "[t7stack] groupB OK" || { echo "[t7stack] groupB FAILED (see groupB.log)"; exit 1; }

# land the artifacts (the pairing substrate must be fetchable by the assembly lane)
git add "$OUT"
git commit -m "bench(i138 T7): the our-stack paired-read cells (--dump-items; groupA cascade banking77+clinc150, groupB laya when2call+bfcl+api_bank) [bmo]"
git pull --rebase "$GH" develop 2>/dev/null || true
git push "$GH" HEAD:develop || { echo 'GitHub push FAILED — falling back to origin (may be the amo hub)'; git push origin HEAD:develop; }
echo "T7_STACK_CELLS_DONE"
