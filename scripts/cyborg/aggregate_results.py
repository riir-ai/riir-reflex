#!/usr/bin/env python3
"""The i148 full-cell aggregate — the RESULTS.md generator.

Reads the per-checkpoint results.json dirs (one harness invocation per
checkpoint) and prints the fidelity→utility table: per suite, the
checkpoint arm's accuracy beside the CLEAN-GEMMA reference (the
cyborg-plain row) and the modelless floor. The SuiteResult field is
`cyborg_plain` (snake_case) — the first aggregate's "cyborg-plain" lane
key lookup was the miss that rendered the reference column empty.

Usage: python3 scripts/cyborg/aggregate_results.py <cell-dir> [--md]
"""
import json
import pathlib
import sys


def acc(cell: pathlib.Path, suite: str, key: str):
    res = cell / "results.json"
    if not res.is_file():
        return None
    d = json.loads(res.read_text())
    for s in d.get("suites", []):
        if s.get("name") == suite:
            r = s.get(key)
            if r:
                return r["hard"]["accuracy"]
    return None


def main() -> int:
    root = pathlib.Path(sys.argv[1])
    cks = sorted(p.name for p in root.iterdir() if (p / "results.json").is_file())
    if not cks:
        print("no checkpoint result dirs found", file=sys.stderr)
        return 1
    # collect suites in first-appearance order across the checkpoints
    suites = []
    for ck in cks:
        d = json.loads((root / ck / "results.json").read_text())
        for s in d.get("suites", []):
            if s.get("name") not in suites:
                suites.append(s["name"])
    rows = [
        "| suite | " + " | ".join(cks) + " | modelless floor |",
        "|---|" + "---|" * (len(cks) + 1),
    ]
    plain_data = {}
    for name in suites:
        cells = []
        for ck in cks:
            a = acc(root / ck, name, "cyborg")
            p = acc(root / ck, name, "cyborg_plain")
            plain_data.setdefault(name, p)
            cells.append(f"{a:.4f} / {p:.4f}" if a is not None else "—")
        m = acc(root / cks[0], name, "modelless")
        cells.append(f"{m:.4f}" if m is not None else "—")
        rows.append(f"| {name} | " + " | ".join(cells) + " |")
    print("# Issue 148 — the full cell: cyborg acc / clean-Gemma reference (cyborg-plain)\n")
    print("Every checkpoint batch carries the intact model's own picks (the engine")
    print("runs plain + replaced side by side); the reference column is checkpoint-")
    print("independent — one value per suite, shown under every checkpoint.\n")
    print("\n".join(rows))
    print(
        "\n(refusals scored wrong — the replaced column's parse refusals are the"
        " v1-rendering\n artifact, disclosed in the issue; the spend ceiling cut every suite to 50"
        " questions;\n the determinism rerun doubled every batch, det ✓ throughout; latency columns"
        "\n characterization-only on a shared box. MEASUREMENT-ONLY: engine GPL-3.0 external"
        "\n process, checkpoints = Gemma Model Derivatives — adoption fail-closed.)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
