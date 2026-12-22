#!/usr/bin/env bash
# Issue 148 task 3 — the full Cyborg-LM cell on a rig (exclusive, the ops
# note's law: the engine's sandbox worker pool holds ~4 cores + ~8 GB hot
# for the whole cell; never bare on m3 in the day window).
#
# What it does, idempotently, from a bare rig:
#   1. clones the public repos beside each other (riir-reflex + its three
#      path-dep siblings; anonymous HTTPS — all four are public);
#   2. brings the engine up at reflex/.raw/cyborg-language-models (clone at
#      the pinned sha, uv venv 3.13 + uv sync, wasmtime 51.0.2 at
#      ~/.wasmtime/bin, the 4.7 GB published dataset at revision 5ae88d77);
#   3. stages the committed bring-up config (scripts/cyborg/m3-bringup.toml
#      — the m3 posture: cpu, workers 8/8/4);
#   4. builds the harness (release, default features = the modelless lane);
#   5. records bench_preflight's PROVENANCE line;
#   6. runs the cell: 6 published checkpoints x the default 9 suites, one
#      harness invocation per checkpoint (--out per checkpoint; the spend
#      ceiling cuts each suite to 50 questions, the disclosed posture; the
#      determinism rerun doubles every batch, the lane's law);
#   7. aggregates a RESULTS.md (per checkpoint x suite: cyborg acc, the
#      clean-Gemma cyborg-plain reference acc, the modelless floor acc).
#
# Env: CYBORG_CELL_SHA (optional — defaults to the clone's develop tip;
#      pin it from the rig-run command so the cell reproduces),
#      HF_TOKEN (optional — falls back to riir-train/.env beside the clones;
#      needed for the gated gemma-3-270m base model + dataset rate limits).
set -euo pipefail

CELL_SHA="${CYBORG_CELL_SHA:-}"
WORK="${CYBORG_CELL_WORK:-/tmp/i148cell}"
OUT_ROOT=".benchmarks/148_cyborg_full_cell"
ENGINE_SHA="7228fff942788148da6064c39a54459b390f84f4"
DATASET_REV="5ae88d77e0ca43171a683b65f284d077baca7198"
WASMTIME_VER="51.0.2"

mkdir -p "$WORK"
cd "$WORK"

# ── 1. the repos (idempotent; the script's own checkout is riir-reflex) ──
if [ ! -e riir-reflex/.git ]; then
    git clone https://github.com/riir-ai/riir-reflex.git riir-reflex
fi
if [ -z "$CELL_SHA" ]; then
    CELL_SHA="$(git -C riir-reflex rev-parse origin/develop)"
fi
echo "[cell] CELL_SHA=$CELL_SHA"
git -C riir-reflex fetch origin "$CELL_SHA"
git -C riir-reflex checkout -q --detach "$CELL_SHA"
# The path-dep siblings must sit beside the checkout (cargo reads their
# manifests for every command — riir-reflex's Cargo.toml workspace loads
# them via the root package's path deps).
for r in katgpt-rs riir-infer riir-reflexer; do
    if [ ! -e "$r/.git" ]; then
        git clone "https://github.com/katopz/$r.git" "$r" 2>/dev/null ||
            git clone "https://github.com/riir-ai/$r.git" "$r"
    fi
    git -C "$r" fetch origin develop
    git -C "$r" checkout -q --detach origin/develop
done

cd riir-reflex

# ── 2. the engine (GPL-3.0, external process only — the lane's wall) ──
ENG=".raw/cyborg-language-models"
if [ ! -e "$ENG/cyborg_lm" ]; then
    mkdir -p .raw
    git clone https://github.com/mivanit/cyborg-language-models.git "$ENG"
fi
git -C "$ENG" fetch origin "$ENGINE_SHA" || true
git -C "$ENG" checkout -q --detach "$ENGINE_SHA"

command -v uv >/dev/null 2>&1 || {
    curl -LsSf https://astral.sh/uv/install.sh | sh
    export PATH="$HOME/.local/bin:$PATH"
}
if [ ! -x "$ENG/.venv/bin/python" ]; then
    (cd "$ENG" && uv venv --python 3.13 && uv sync)
fi

if [ ! -x "$HOME/.wasmtime/bin/wasmtime" ]; then
    case "$(uname -m)" in
        arm64) wt_arch="aarch64-macos" ;;
        x86_64) wt_arch="x86_64-macos" ;;
        *) echo "[cell] REFUSAL: no wasmtime prebuilt for $(uname -m)" >&2; exit 2 ;;
    esac
    wt_url="https://github.com/bytecodealliance/wasmtime/releases/download/v${WASMTIME_VER}/wasmtime-v${WASMTIME_VER}-${wt_arch}.tar.xz"
    mkdir -p "$HOME/.wasmtime/bin"
    curl -LsS "$wt_url" | tar -xJ -C /tmp
    install -m 0755 "/tmp/wasmtime-v${WASMTIME_VER}-${wt_arch}/wasmtime" "$HOME/.wasmtime/bin/wasmtime"
fi

# HF_TOKEN: the gated base model + dataset rate limits. Env wins; else the
# riir-train .env beside the clones (the fleet law: every rig keeps the
# read token there).
if [ -z "${HF_TOKEN:-}" ]; then
    for envf in "$WORK/riir-train/.env" "$HOME/git/riir-train/.env" "/Users/katopz/git/riir-train/.env"; do
        if [ -f "$envf" ]; then
            HF_TOKEN="$(sed -n 's/^HF_TOKEN=//p' "$envf" | head -1 | tr -d '\"' | tr -d "'")"
            [ -n "$HF_TOKEN" ] && echo "[cell] HF_TOKEN from $envf" && break
        fi
    done
fi
export HF_TOKEN
[ -n "${HF_TOKEN:-}" ] || echo "[cell] WARN: no HF_TOKEN found — the gated base model will refuse (pre-registered ENVIRONMENT exit)" >&2

if [ ! -d "$ENG/data/clm-data-v1" ] || [ -z "$(ls -A "$ENG/data/clm-data-v1" 2>/dev/null)" ]; then
    (cd "$ENG" && uv run hf download mivanitskiy/clm-data-v1 --repo-type dataset \
        --revision "$DATASET_REV" --local-dir data/clm-data-v1)
fi

# The programs map: the engine's own `import` builds runs/<run>/programs.jsonl
# (16,192 members + 7,365 extras) from the published dataset — the rollouts
# path reads it for EVERY replaced-model batch (open_chat →
# read_saved_programs; the m3 bring-up's proof-ladder step 1). A fresh rig
# without it dies on FileNotFoundError (retry5 measured 2026-12-22
# 18:06Z). Idempotent on the file's existence.
if [ ! -f "$ENG/runs/m3-bringup/programs.jsonl" ]; then
    echo "[cell] engine import: building runs/m3-bringup/programs.jsonl (minutes)"
    (cd "$ENG" && uv run cyborg-clm import m3-bringup.toml)
    [ -f "$ENG/runs/m3-bringup/programs.jsonl" ] || {
        echo "REFUSAL: engine import produced no programs.jsonl" >&2; exit 3;
    }
fi

# The modelless floor's datasets (the harness data home). SUITES filter =
# ONLY the dataset-bearing default suites (semantic_defects is synthetic;
# the named-only suites the cell never runs stay OUT — their fetches have
# their own prerequisites, e.g. home_appliance's decision-index clone, and
# one unfiltered FAIL aborted the first cell attempt 2026-12-22). The fetch
# is idempotent (existing pages skip by row count) — always run it, never
# gate on the dir's existence (a partial prior fetch must still complete).
CELL_DATASETS="typed_decisions,ag_news,emotion,sst5,prompt_injections,xnli_en,massive_intent_en,banking77"
# SLEEP 3 s/page: the datasets-server 429s around ~130 rapid UNAUTHENTICATED
# requests and this fetch script carries no HF_TOKEN (plain curl) — the first
# rig attempt tripped the wall mid-run (retry2, 2026-12-22 00:08Z: 44 files
# landed, 14 requests 429'd). 3 s spacing + the script's own per-page 5 s
# backoff stays under it; the fetch is resumable, so the rerun completes
# exactly the pages the 429 wall ate.
SLEEP="${CYBORG_CELL_FETCH_SLEEP:-3}" SUITES="$CELL_DATASETS" ./scripts/fetch_datasets.sh

# ── 3. the committed bring-up posture at the engine root ──
cp scripts/cyborg/m3-bringup.toml "$ENG/m3-bringup.toml"

# ── 3b. the warm-up: force the gated model download + the first sandbox
# program definition OUTSIDE the harness, loud, in the retained log tail.
# The engine's own [chat] timeout governs each batch (an overrun ENDS THE
# SESSION — the shipped 60 s is the m3-warm budget; a cold first definition
# on a fresh rig can exceed it, the retry4-class instant per-suite error),
# and a missing HF_TOKEN fails HERE with the hub's own message instead of
# as per-suite errors the run-end summary truncates. The warm-up config is
# the staged posture with the lane's two [chat] raises applied (python,
# census-checked; [sandbox]'s own timeout stays verbatim).
python3 - <<'PY'
import pathlib
root = pathlib.Path(".raw/cyborg-language-models")
text = (root / "m3-bringup.toml").read_text()
out, section, n_mt, n_to = [], "", 0, 0
for line in text.splitlines():
    s = line.strip()
    if s.startswith("[") and s.endswith("]"):
        section = s
    if section == "[chat]" and s.startswith("max_tokens"):
        out.append("max_tokens = 2048  # raised by the cell warm-up (the lane's own patch)")
        n_mt += 1
    elif section == "[chat]" and s.startswith("timeout"):
        out.append("timeout = 600.0  # raised by the cell warm-up (the lane's own patch)")
        n_to += 1
    else:
        out.append(line)
assert n_mt == 1 and n_to == 1, f"warmup config census: max_tokens={n_mt} timeout={n_to}"
(root / "m3-warmup-config.toml").write_text("\n".join(out) + "\n")
(root / "runs").mkdir(exist_ok=True)
(root / "runs/cyborg-warmup.toml").write_text(
    'new_tokens = 4\nseeds = [0]\nprompts = [\n\t"walk on the moon",\n]\n\n[settings.greedy]\ntemperature = 0.0\ntop_k = 0\ntop_p = 1.0\ndry = 0.0\n'
)
print(f"[cell] warmup config patched (max_tokens={n_mt}, timeout={n_to})")
PY
echo "[cell] warm-up: the gated model + the first program definition (loud failure aborts the cell)"
(cd "$ENG" && uv run cyborg-clm rollouts m3-warmup-config.toml runs/cyborg-warmup.toml pair-mlp-programs-extras)
echo "[cell] warm-up OK"

# ── 4. the harness (release; default features = the modelless floor) ──
# UNCONDITIONAL: cargo's own freshness check IS the cache — the checkout
# changes every retry while a surviving target/ pins a stale binary (the
# existence check ran retry5-7 on retry4's 94b9c140 binary; the
# identical panic signature across retries was the stale code, not the
# landed fixes — never gate a rebuild on artifact existence here).
cargo build --release --bin harness

# ── 5. the box-state provenance line (the Issue-021 law) ──
mkdir -p "$OUT_ROOT"
if [ -x scripts/bench_preflight.sh ]; then
    scripts/bench_preflight.sh > "$OUT_ROOT/provenance.txt" 2>&1 || \
        echo "[cell] bench_preflight refused (disclosed; the line rides provenance.txt)"
    grep -h 'PROVENANCE:' "$OUT_ROOT/provenance.txt" || true
fi

# ── 6. the cell: 6 checkpoints x the default 9 suites ──
# The checkpoint names come from the committed config (never hardcoded
# here); the lane's own spend ceiling + determinism rerun govern the batch.
CKS="$(sed -n '/^\[published.checkpoints\]/,/^\[/{/^\[/!p;}' "$ENG/m3-bringup.toml" \
    | grep -oE '^[a-z0-9-]+ =' | sed 's/ =//')"
echo "[cell] checkpoints: $CKS"
for ck in $CKS; do
    out="$OUT_ROOT/$ck"
    mkdir -p "$out"
    echo "[cell] === checkpoint $ck → $out ==="
    CYBORG_CHECKPOINT="$ck" ./target/release/harness --cyborg --out "$out" \
        2>&1 | tee "$out/harness.log"
done

# ── 7. the aggregate (per checkpoint x suite; python3, no jq dependency) ──
python3 - "$OUT_ROOT" <<'PY' | tee "$OUT_ROOT/RESULTS.md"
import json, sys, pathlib
root = pathlib.Path(sys.argv[1])
rows = ["| suite | " + " | ".join(sorted(p.name for p in root.iterdir() if p.is_dir())) + " |",
        "|---|" + "---|" * len([p for p in root.iterdir() if p.is_dir()])]
cks = sorted(p.name for p in root.iterdir() if p.is_dir())
data = {ck: {} for ck in cks}
suites = []
for ck in cks:
    res = root / ck / "results.json"
    if not res.is_file():
        continue
    d = json.loads(res.read_text())
    for s in d.get("suites", []):
        name = s.get("name")
        if name not in suites:
            suites.append(name)
        for lane, key in (("cyborg", ck), ("cyborg-plain", "plain:" + ck), ("modelless", "modelless")):
            r = s.get(lane)
            if r:
                data.setdefault(key, {})[name] = r["hard"]["accuracy"]
def fmt(v):
    return f"{v:.4f}" if isinstance(v, float) else "—"
for name in suites:
    cells = []
    for ck in cks:
        cells.append(fmt(data.get(ck, {}).get(name)) + " / " + fmt(data.get("plain:" + ck, {}).get(name)))
    cells.append(fmt(data.get("modelless", {}).get(name)))
    rows.append(f"| {name} | " + " | ".join(cells) + " |")
print("# Issue 148 — the full cell (cyborg acc / cyborg-plain ref acc per checkpoint; modelless floor last column)\n")
print("\n".join(rows))
print("\n(refusals scored wrong; the spend ceiling cut every suite to 50 questions;")
print(" the determinism rerun doubled every batch; latency columns characterization-only.")
print(" MEASUREMENT-ONLY: engine GPL-3.0 external process, checkpoints = Gemma Model Derivatives — adoption fail-closed.)")
PY

echo "[cell] DONE — results under $OUT_ROOT"
