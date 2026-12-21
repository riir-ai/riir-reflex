#!/usr/bin/env bash
# riir-reflex local CI guard — the same lanes every sibling repo runs.
# Layers (11): (1) clippy default -D warnings, (2) clippy --all-features,
# (3) clippy --no-default-features (the flag-OFF posture must compile),
# (4) cargo test (semantics gates, default features), (5) clippy at each
# lane's own feature set (+ the Issue-150 verifier head-lane gates), (6)
# the G2+G4 decision-set bench (full mode — cargo
# bench is release by construction: a latency gate in a debug build
# measures an unoptimised binary), (7) the G5 laya parity gate (full
# mode; SKIP-LOUD when no weights root resolves — a skip is a deferral,
# never a green zero, and the final line NAMES what was skipped),
# (8) the fetch_datasets resume self-test (Issue 096 — cheap, hermetic
# loopback, always runs), (9) the .docs numbered-book shape gate (cheap
# — always runs), (10) the site-mirror parity check against
# ../reflex-site (cheap — always runs; SKIP-LOUD when the sibling
# checkout is absent), and (11) the fmt gate (Issue 099 — bare rustfmt
# per file with skip_children, NEVER `cargo fmt --all`: it would format
# the path-dep siblings, incl. katgpt-rs's INTENTIONAL pinned drift;
# cheap — always runs).
#
# Steps 6-7 run in full mode only; in quick mode the [n/11] numbering IS
# the partial signal (cargo steps stop at [5/11]; the four cheap layers
# 8-11 still run).
#
# ── layer selection + per-layer timing (issue 137 — the plan-663 fleet
# port of downstream game's sprint!023_guard_serial shape) ────────────────────
# `--layers <ids>` (comma list) narrows the run to those ids; with no
# selection every layer runs (the whole-gate serial run — the pre-137
# posture, byte-identical). scripts/guard_parallel.sh drives lanes of
# selected ids concurrently and reads back this file's VALID_LAYERS line,
# the `if want_layer` wrappers, the ⏱ lines, SELECTED PASS COMPLETE and
# GUARD REDS. The fail-fast law is UNCHANGED: a red aborts the run; the
# EXIT trap names the layer that aborted. Wall-clock census: layer 6
# asserts latency (the G2 p99 bar) — it rides the parallel driver's
# EXCLUSIVE lane, never a parallel lane.
# The positional full/quick mode argument is unchanged (backward compat).
set -euo pipefail

VALID_LAYERS="1 2 3 4 5 6 7 8 9 10 11"
SELECTED_LAYERS=""
CUR_LAYER=""
GUARD_COMPLETED=0
GUARD_REFUSED=0
LAYER="full"
refuse_usage() {
    GUARD_REFUSED=1
    echo "$1" >&2
    exit 2
}
while [ $# -gt 0 ]; do
    case "$1" in
        --layers)
            [ $# -ge 2 ] || refuse_usage "✗ --layers needs an id list (valid: $VALID_LAYERS)"
            SELECTED_LAYERS="$2"
            shift ;;
        --layers=*) SELECTED_LAYERS="${1#--layers=}" ;;
        full|quick) LAYER="$1" ;;
        *) refuse_usage "✗ unknown argument: $1 (supported: [full|quick] [--layers <ids>])" ;;
    esac
    shift
done
selected() {
    # pure predicate (if-condition context: set -e safe)
    if [ -z "$SELECTED_LAYERS" ]; then return 0; fi
    local id
    for id in $(printf '%s' "$SELECTED_LAYERS" | tr ',' ' '); do
        [ "$id" = "$1" ] && return 0
    done
    return 1
}
want_layer() {
    # the block gate: also marks $1 as the RUNNING layer, so the EXIT trap
    # can name it when the run aborts inside it
    selected "$1" || return 1
    CUR_LAYER="$1"
    return 0
}
validate_selection() {
    [ -z "$SELECTED_LAYERS" ] && return 0
    local id
    for id in $(printf '%s' "$SELECTED_LAYERS" | tr ',' ' '); do
        case " $VALID_LAYERS " in
            *" $id "*) ;;
            *) refuse_usage "✗ --layers: unknown layer id '$id' (valid: $VALID_LAYERS)" ;;
        esac
    done
}
validate_selection
LAYER_T0=0
guard_exit_trap() {
    gt_st=$?
    if [ "$GUARD_REFUSED" = "1" ]; then
        exit "$gt_st"
    fi
    if [ "$GUARD_COMPLETED" != "1" ]; then
        # completion sentinel + reds line (the trap-launder law + the driver's
        # per-lane red readback): an abort never reads as a pass, and the red
        # layer is named even without keep-going.
        if [ "$gt_st" = "0" ]; then
            echo "✗ guard aborted while reporting success — forcing exit 1 (completion-sentinel law)" >&2
            gt_st=1
        fi
        echo "GUARD REDS: ${CUR_LAYER:-<before the first layer>} (ABORTED — fail-fast: layers after it in block order did not run)"
    fi
    exit "$gt_st"
}
trap guard_exit_trap EXIT

SKIPPED=""

echo
if want_layer "1"; then
LAYER_T0=$SECONDS
echo "== [1/11] clippy default (all targets, -D warnings)"
cargo clippy --all-targets -- -D warnings

echo "⏱ layer 1: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 1"
fi

if want_layer "2"; then
LAYER_T0=$SECONDS
echo "== [2/11] clippy --all-features"
cargo clippy --all-targets --all-features -- -D warnings

echo "⏱ layer 2: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 2"
fi

if want_layer "3"; then
LAYER_T0=$SECONDS
echo "== [3/11] clippy --no-default-features (flag-OFF posture)"
cargo clippy --all-targets --no-default-features -- -D warnings

echo "⏱ layer 3: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 3"
fi

if want_layer "4"; then
LAYER_T0=$SECONDS
echo "== [4/11] cargo test (default features)"
cargo test

echo "⏱ layer 4: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 4"
fi

if want_layer "5"; then
LAYER_T0=$SECONDS
echo "== [5/11] clippy at each lane's own feature set (laya-riir, laya-riir-metal, clef-ane, verifier_abstain) + the verifier head-lane gates"
cargo clippy --all-targets --features laya-riir -- -D warnings
cargo clippy --all-targets --features laya-riir-metal -- -D warnings
cargo clippy --all-targets --features clef-ane -- -D warnings
# Issue 150: the verifier-refusal posture — clippy at the armed feature,
# then the game-heads serve gates at the SAME posture (a feature-gated
# test run without its feature prints `ok. 0 passed` and proves nothing;
# `verifier_abstain` implies `modelless` so this row is never a green zero).
cargo clippy --all-targets --features verifier_abstain -- -D warnings
cargo test --features verifier_abstain --test game_heads_serve

echo "⏱ layer 5: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 5"
fi

if want_layer "6"; then
LAYER_T0=$SECONDS
if [ "$LAYER" = "full" ]; then
  echo "== [6/11] decision_set_goat bench (G2 latency + G4 alloc, release)"
  cargo bench --bench decision_set_goat
else
  SKIPPED="decision_set_goat bench"
fi

echo "⏱ layer 6: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 6"
fi

# The G5 parity gate: minutes-long, GEMM-bound, and conditional on a
# weights root. The skip names the env that arms it, and the FINAL LINE
# of this script reports it — a reader who reads only the last line must
# never read an unqualified green over an unrun gate (the full_gate
# PARTIAL lesson).
if want_layer "7"; then
LAYER_T0=$SECONDS
if [ "$LAYER" = "full" ]; then
  if [ -n "${LAYA_WEIGHTS_DIR:-}" ] || [ -n "${LAYA_HOME:-}" ] || [ -d "${HOME}/.cache/huggingface/hub/models--convaiinnovations--laya" ] || [ -d "${HOME}/.cache/riir-reflex/laya" ]; then
    echo "== [7/11] G5 laya parity (the riir lane — candle removed, .issues/006) + the laya-gated lib suite (release)"
    # --lib AND the parity target: the router/lang unit suite (27 tests,
    # incl. the occurrence-counting regression) is laya-riir-gated too — a
    # --test-only run would compile it and never execute it. The lane
    # runs at its default CPU posture here; the METAL posture is a GPU gate
    # (GPU-exclusivity rule) and runs via
    #   LAYA_DEVICE=metal cargo test --release --features laya-riir-metal \
    #     --test laya_riir_parity
    # before any riir-Metal number is published (.issues/005 T4).
    cargo test --release --features laya-riir --lib --test laya_riir_parity
  else
    SKIPPED="${SKIPPED:+$SKIPPED, }G5 laya parity (no weights root — set LAYA_WEIGHTS_DIR/LAYA_HOME)"
  fi
fi

echo "⏱ layer 7: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 7"
fi

# ── The three cheap layers run in BOTH modes (a loopback self-test, a
# directory walk and a file compare cost nothing against the cargo lanes
# above). Layer 8 fails the guard if the resume predicate regresses;
# layer 9 fails the guard on any shape finding; layer 10 is the
# site-mirror parity check — exit 2 (sibling checkout absent) is a LOUD
# skip and a deferral, never a green (the required_features_touched.sh
# precedent).

if want_layer "8"; then
LAYER_T0=$SECONDS
echo "== [8/11] fetch_datasets resume self-test (Issue 096 — hermetic loopback)"
sh scripts/fetch_datasets.sh --self-test

echo "⏱ layer 8: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 8"
fi

if want_layer "9"; then
LAYER_T0=$SECONDS
echo "== [9/11] .docs numbered-book shape (scripts/docs_shape_gate.py)"
python3 scripts/docs_shape_gate.py

echo "⏱ layer 9: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 9"
fi

if want_layer "10"; then
LAYER_T0=$SECONDS
echo "== [10/11] site-mirror parity (.docs/ ↔ ../reflex-site, sync_mirror.py --check)"
if [ ! -f "../reflex-site/scripts/sync_mirror.py" ]; then
  echo "⚠ SKIPPED — ../reflex-site not checked out (or sync_mirror.py not landed there yet), so this layer verified NOTHING."
  echo "  (the site mirror at reflex.riir.ai serves .docs/03_decision_flow/decision_flow.svg + .docs/04_agent_skill/SKILL.md;"
  echo "   the sibling checkout arms this layer)"
  SKIPPED="${SKIPPED:+$SKIPPED, }site-mirror parity (no ../reflex-site sibling checkout)"
else
  set +e
  python3 ../reflex-site/scripts/sync_mirror.py --check
  MIRROR_RC=$?
  set -e
  if [ "$MIRROR_RC" -eq 2 ]; then
    echo "⚠ SKIPPED (rc=2) — the sibling named its own absence; the site-mirror layer is DEFERRED, not green."
    SKIPPED="${SKIPPED:+$SKIPPED, }site-mirror parity (sync_mirror.py reported no sibling)"
  elif [ "$MIRROR_RC" -ne 0 ]; then
    echo "✗ mirror DRIFT — run: python3 ../reflex-site/scripts/sync_mirror.py  (then commit BOTH repos)"
    exit 1
  else
    echo "   mirror parity holds (.docs/ is the source of truth)"
  fi
fi

echo "⏱ layer 10: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 10"
fi

if want_layer "11"; then
LAYER_T0=$SECONDS
echo "== [11/11] fmt gate (Issue 099 — scripts/fmt_gate.py; drain list scripts/fmt_pending_expected.txt)"
python3 scripts/fmt_gate.py

echo "⏱ layer 11: $(( SECONDS - LAYER_T0 ))s"
else
echo "·· skip layer 11"
fi

echo
GUARD_COMPLETED=1
if [ -n "$SELECTED_LAYERS" ]; then
    echo "SELECTED PASS COMPLETE (layers: $SELECTED_LAYERS${SKIPPED:+; skipped: $SKIPPED})"
elif [ -n "$SKIPPED" ]; then
    echo "== guard PASSED (PARTIAL — skipped: $SKIPPED)"
else
    echo "== guard PASSED (full)"
fi
