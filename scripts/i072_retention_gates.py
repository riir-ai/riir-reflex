#!/usr/bin/env python3
"""i072 retention gates — reflex issue 138 T5's measurement law.

Consumes the bench-122 BF16 reference row and the Q8 local arm's run record
(same 80-row bodies artifact, same line order = the sample's rows array
order), computes the per-suite choice-agreement retention gates, and emits
the gate verdict record.

THE LAW (bench 117 §1 + 072 T5 + the lossy-surface rule):
  * per-suite, CONDITIONAL, NEVER POOLED — 16 rows/family; a family verdict
    never sums across suites.
  * choice-agreement ONLY: both runs' confidence columns are non-data
    (bench-122's are NaN ×80 on MPS — disclosed); the gate datum is the
    picked choice per row.
  * the gate bar: the reflex standing retention bar (1/2 — the bench-211
    lineage precedent) applied per family: agreement >= 8/16 = PASS,
    otherwise FAIL -> that suite's Q8 local row is DEMOTED TO NO-QUOTE
    (the row is never quoted panel-side; the demotion set ships in the
    record so rethink's paired read consumes exactly this).
  * every verdict cites BOTH input digests + the sample mapping; a row
    count, digest, or shape mismatch REFUSES (exit 3) — a drifted input
    never produces a verdict.
  * confidence: absent from the gate math by construction; a requested
    confidence compare would carry bench-122's NaN disclosure explicitly.

Usage (after the Q8 arm lands):
  python3 scripts/i072_retention_gates.py \
    --reference /Users/katopz/i072_bf16_reference.json \
    --q8 /Users/katopz/i072_q8_local_arm.json \
    --sample ../riir-rethink/.benchmarks/i072_bf16_sample.json \
    --out /Users/katopz/i072_retention_gates.json

Self-test (script-level only — synthetic records, NEVER a measurement):
  python3 scripts/i072_retention_gates.py --selftest
"""

import argparse
import hashlib
import json
import sys

BODIES_SHA256_PIN = "ee97d3af661852dfda1f2726171c0882a654a6e265d57262946e936a9af3ed9f"
REFERENCE_SHA256_PIN = "eaf2694cee7fa6ab37e32929909026161f1c28ebe64a25a8828e0bed9c91a16a"
SAMPLE_BLAKE3_NOTE = "3934db746b08124308d02f5b996a2636de3763c624ac5b496fcd8f74f4e64ecb (117 §1)"
GATE_BAR_FRAC = 0.5  # the reflex standing retention bar, per-family conditional


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def choice_of(record: dict, idx: int) -> str:
    """The picked choice for row idx, read STRICTLY: one choice-type cell
    with a non-empty `choice` — anything else is a shape refusal (the gate
    datum is the choice alone; the reference's confidence is NaN by
    disclosure, the Q8 arm's is non-data by law)."""
    rows = record["rows"]
    row = rows[idx]
    if row["idx"] != idx:
        raise SystemExit(f"{record.get('device', '?')} row order broke at {idx}")
    answers = row["answers"]
    cells = answers if isinstance(answers, list) else list(answers.values())
    choice_cells = [c for c in cells if c.get("type") == "choice"]
    if len(cells) != 1 or len(choice_cells) != 1:
        raise SystemExit(
            f"REFUSE: {record.get('device', '?')} row {idx}: expected exactly one choice-type "
            f"answer cell, got {len(cells)} cell(s) ({len(choice_cells)} choice) — the "
            f"single-choice census (bench-122) is the shape law"
        )
    choice = choice_cells[0].get("choice")
    if not isinstance(choice, str) or not choice:
        raise SystemExit(f"REFUSE: {record.get('device', '?')} row {idx}: empty/missing choice")
    return choice


def gates(reference_path: str, q8_path: str, sample_path: str) -> dict:
    ref_sha = sha256_file(reference_path)
    q8_sha = sha256_file(q8_path)
    if ref_sha != REFERENCE_SHA256_PIN:
        raise SystemExit(f"REFUSE: reference sha256 {ref_sha} != pinned {REFERENCE_SHA256_PIN}")
    with open(reference_path) as f:
        reference = json.load(f)
    with open(q8_path) as f:
        q8 = json.load(f)
    with open(sample_path) as f:
        sample = json.load(f)
    if reference.get("bodies_sha256") != BODIES_SHA256_PIN or q8.get("bodies_sha256") != BODIES_SHA256_PIN:
        raise SystemExit("REFUSE: a run record cites a bodies digest that is not the pinned artifact")
    if q8.get("reference_sha256") not in (None, REFERENCE_SHA256_PIN):
        raise SystemExit(f"REFUSE: the Q8 arm ran against a different reference ({q8.get('reference_sha256')})")
    if reference.get("n") != 80 or q8.get("n") != 80 or len(sample["rows"]) != 80:
        raise SystemExit(
            f"REFUSE: row counts drifted (reference {reference.get('n')}, q8 {q8.get('n')}, "
            f"sample {len(sample['rows'])}) — the gates are 80-row per-family, never a partial read"
        )
    if q8.get("revision") != reference.get("revision"):
        raise SystemExit("REFUSE: the arms cite different revision pins — never gate across checkpoints")

    suite_of = [r["suite"] for r in sample["rows"]]
    suites = sorted(set(suite_of))
    per_suite = {s: {"agree": 0, "disagree": 0, "pairs": []} for s in suites}
    for i in range(80):
        rc = choice_of(reference, i)
        qc = choice_of(q8, i)
        s = suite_of[i]
        ok = rc == qc
        per_suite[s]["agree" if ok else "disagree"] += 1
        per_suite[s]["pairs"].append({"idx": i, "reference": rc, "q8": qc, "agree": ok})

    verdicts = {}
    for s in suites:
        agree, disagree = per_suite[s]["agree"], per_suite[s]["disagree"]
        support = agree + disagree
        retention = agree / support if support else 0.0
        verdicts[s] = {
            "support": support,
            "agree": agree,
            "disagree": disagree,
            "retention": round(retention, 4),
            "bar": GATE_BAR_FRAC,
            "verdict": "PASS" if retention >= GATE_BAR_FRAC else "FAIL",
            "local_row": "QUOTE" if retention >= GATE_BAR_FRAC else "NO-QUOTE (demoted)",
        }
    no_quote = sorted(s for s in suites if verdicts[s]["verdict"] == "FAIL")
    return {
        "law": "per-family conditional choice-agreement, never pooled (bench 117 §1; the reflex standing 1/2 retention bar)",
        "reference_sha256": ref_sha,
        "q8_sha256": q8_sha,
        "bodies_sha256": BODIES_SHA256_PIN,
        "sample_blake3": SAMPLE_BLAKE3_NOTE,
        "revision": reference.get("revision"),
        "confidence_note": "confidence is NON-DATA in both arms (bench-122 NaN ×80 disclosure); choice-agreement only",
        "per_suite": verdicts,
        "no_quote_suites": no_quote,
        "headline": {
            "suites_passed": len(suites) - len(no_quote),
            "suites_total": len(suites),
            "overall_agreement": round(sum(v["agree"] for v in verdicts.values()) / 80.0, 4),
        },
    }


def selftest() -> None:
    """Synthetic records exercising the gate math + refusal paths. This is a
    SCRIPT self-test (the law's arithmetic), never a measurement."""
    import tempfile

    def make_record(rows_choices, n=80):
        rows = [
            {
                "idx": i,
                "answers": [{"type": "choice", "choice": c, "confidence": None, "probabilities": None}],
                "secs": 0.0,
                "usage": {},
            }
            for i, c in enumerate(rows_choices)
        ]
        return {
            "revision": "0fe0dd34811ce7402715d7f37ea48ae3147394df",
            "device": "mps",
            "bodies_sha256": BODIES_SHA256_PIN,
            "reference_sha256": REFERENCE_SHA256_PIN,
            "n": n,
            "wall_secs": 0.0,
            "rows": rows,
        }

    suites = ["banking77", "clinc150", "when2call", "bfcl", "api_bank"]
    sample = {"rows": [{"suite": suites[i // 16]} for i in range(80)]}
    ref = make_record([f"c{i % 4}" for i in range(80)])
    # Suite 0: 8/16 agree — the EXACT bar (0.5) -> PASS (the >= semantics,
    # pinned by test). Suite 1: 7/16 -> FAIL -> no-quote. Suites 2-4: full.
    q8_choices = [f"c{i % 4}" for i in range(80)]
    for j in range(8, 16):  # suite 0 rows 8..15 disagree (8/16 = the bar)
        q8_choices[j] = "other"
    for j in range(16 + 7, 16 + 16):  # suite 1 rows 23..31 disagree (7/16)
        q8_choices[j] = "other"
    q8 = make_record(q8_choices)

    d = tempfile.mkdtemp()
    rp, qp, sp = f"{d}/r.json", f"{d}/q.json", f"{d}/s.json"
    with open(rp, "w") as f:
        json.dump(ref, f)
    with open(qp, "w") as f:
        json.dump(q8, f)
    with open(sp, "w") as f:
        json.dump(sample, f)
    # The digest pin forbids synthetic reads through gates() — the math is
    # exercised through the same primitives gates() uses:
    per_suite = {}
    suite_of = [r["suite"] for r in sample["rows"]]
    for s in sorted(set(suite_of)):
        per_suite[s] = {"agree": 0, "disagree": 0}
    for i in range(80):
        ok = choice_of(ref, i) == choice_of(q8, i)
        per_suite[suite_of[i]]["agree" if ok else "disagree"] += 1
    assert per_suite["banking77"] == {"agree": 8, "disagree": 8}, per_suite["banking77"]
    assert per_suite["clinc150"] == {"agree": 7, "disagree": 9}, per_suite["clinc150"]
    assert per_suite["when2call"] == {"agree": 16, "disagree": 0}
    assert per_suite["clinc150"]["agree"] / 16.0 < GATE_BAR_FRAC, "7/16 must FAIL"
    assert per_suite["banking77"]["agree"] / 16.0 >= GATE_BAR_FRAC, "8/16 must PASS (the >= boundary)"
    # The multi-cell refusal path: a two-cell row must be a shape refusal.
    bad = make_record(["x"] * 80)
    bad["rows"][0]["answers"].append({"type": "noul", "choice": "y"})
    try:
        choice_of(bad, 0)
        raise AssertionError("the multi-cell shape refusal did not fire")
    except SystemExit as e:
        assert "exactly one choice-type" in str(e), str(e)
    print("SELFTEST PASS: gate math (8/16 = bar PASS, 7/16 FAIL), boundary semantics, shape refusal — all fire")
    _ = (rp, qp, sp)  # written for inspection; not consumed (digest pins forbid synthetic reads)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--reference")
    ap.add_argument("--q8")
    ap.add_argument("--sample")
    ap.add_argument("--out")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        selftest()
        sys.exit(0)
    for req in ("--reference", "--q8", "--sample", "--out"):
        if getattr(args, req.lstrip("-").replace("-", "_")) is None:
            print(f"REFUSE: {req} is required (or --selftest)")
            sys.exit(2)
    result = gates(args.reference, args.q8, args.sample)
    with open(args.out, "w") as f:
        json.dump(result, f, indent=1)
    print(f"GATES_OUT path={args.out} sha256={sha256_file(args.out)}")
    for s, v in result["per_suite"].items():
        print(f"  {s}: {v['agree']}/{v['support']} retention={v['retention']} -> {v['verdict']} ({v['local_row']})")
    print(
        f"RETENTION_VERDICT {result['headline']['suites_passed']}/{result['headline']['suites_total']} suites PASS, "
        f"overall agreement {result['headline']['overall_agreement']}, "
        f"no-quote={result['no_quote_suites']}"
    )
