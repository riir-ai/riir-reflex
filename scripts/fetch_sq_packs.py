#!/usr/bin/env python3
"""Fetch the jina-ai/security-questions packs into harness-ready dataset dirs.

Issue 143 (riir-reflex) — the security-questions surface. Pulls the 8 packs,
the 25 answer sets and index.json from a PINNED commit sha (their Releases
list was empty at the 2026-12-16 fetch and a weekly job pushes to `main` —
never track `main`), verifies each pack file's sha256 against the pinned
index.json, and writes one dataset dir per pack:

    .raw/datasets/sq_<pack>/test-000.json   flattened harness envelope
    .raw/datasets/sq_<pack>/pack.json       the raw pack (provenance)
    .raw/datasets/sq_<pack>/license.json    fetch-script licence tripwire row

Each envelope row is the s1mb_kind shape: the question definition JOINED into
the row so the builder needs only the rows file:

    {"question": {"qid", "kind", "instructions", "criteria"},
     "state": <string-or-object>, "answer": <gold>,
     "license": <per-row answer-set licence>,
     "source_dataset": <upstream dataset name>}

The answer sets are ALL `eval` rows (their own words: separability fixtures,
"not universal threshold calibrators") — so every pack suite is corpus-
optional (`modelless_lane: false`): no train pool is fetched, none invented,
and the modelless lane's slice audit stays vacuous by construction.

Stdlib only (`urllib`, `json`, `hashlib`); no third-party deps. Re-running
is idempotent and refuses on any sha256 mismatch (a moved upstream is a
re-adjudication, never a silent re-pin).
"""

import hashlib
import json
import pathlib
import sys
import urllib.request

PIN = "265f3c7016ee411f50ffd54d60c248e127c8b9ae"
RAW = f"https://raw.githubusercontent.com/jina-ai/security-questions/{PIN}"
DATASETS = pathlib.Path(".raw/datasets")

PACK_DIRS = {
    "command-safety": "sq_command_safety",
    "direct-injection": "sq_direct_injection",
    "indirect-injection": "sq_indirect_injection",
    "malicious-skills": "sq_malicious_skills",
    "policy-refusal": "sq_policy_refusal",
    "secret-exfiltration": "sq_secret_exfiltration",
    "security-triage": "sq_security_triage",
    "tool-guardrails": "sq_tool_guardrails",
}


def fetch(rel: str) -> bytes:
    url = f"{RAW}/{rel}"
    with urllib.request.urlopen(url, timeout=60) as r:
        return r.read()


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    DATASETS.mkdir(parents=True, exist_ok=True)
    index = json.loads(fetch("index.json").decode("utf-8"))
    if index.get("counts") != {
        "packs": 8,
        "questions": 33,
        "answersets": 25,
        "answerset_rows": 507,
    }:
        print(
            f"REFUSE: index.json counts drifted from the pinned census "
            f"{index.get('counts')} — re-adjudicate the pin before refetching"
        )
        return 2

    total_rows = 0
    for pack in index["packs"]:
        pack_id = pack["id"]
        suite_dir = DATASETS / PACK_DIRS[pack_id]
        suite_dir.mkdir(parents=True, exist_ok=True)

        # The pack file, verified against the index's own sha256 row.
        pack_bytes = fetch(pack["path"])
        got = sha256(pack_bytes)
        if got != pack["sha256"]:
            print(
                f"REFUSE: {pack['path']} sha256 {got} != index pin "
                f"{pack['sha256']} — upstream moved past the pin"
            )
            return 2
        (suite_dir / "pack.json").write_bytes(pack_bytes)

        # Per-suite dir licence row (the fetch-script tripwire shape).
        (suite_dir / "license.json").write_text(
            json.dumps(
                {
                    "pack_schema_and_questions": "Apache-2.0",
                    "answer_set_rows": "per-row: see each row's licence field "
                    "(MIT / CC-BY-4.0 / others, recorded by upstream in "
                    "ATTRIBUTIONS.md at the pin)",
                    "source": f"jina-ai/security-questions@{PIN}",
                    "pinned_commit": PIN,
                    "pack_file_sha256": got,
                },
                indent=1,
            )
            + "\n"
        )

        pack = json.loads(pack_bytes.decode("utf-8"))
        rows = []
        n_by_kind = {"noul": 0, "choice": 0, "score": 0}
        gold_classes = {"noul": set(), "choice": set(), "score": set()}
        for q in index["questions"]:
            if q["pack"] != pack_id:
                continue
            qid = q["id"]
            kind = q["type"]
            qdef = pack["questions"][qid]
            criteria = qdef["criteria"]
            if q.get("answerset") is None:
                # Questions with no answer set (examples-only) are not an
                # eval population — their `examples` are 1-2 illustrative
                # states, never fetched as rows (the corpus-optional law:
                # no invented split).
                continue
            answerset_rel = q["answerset"]["path"]
            try:
                answerset_bytes = fetch(answerset_rel)
            except urllib.error.HTTPError as e:
                print(f"REFUSE: {answerset_rel} missing at the pin ({e})")
                return 2
            for line in answerset_bytes.decode("utf-8").splitlines():
                if not line.strip():
                    continue
                r = json.loads(line)
                if r.get("question") != qid:
                    print(f"REFUSE: {answerset_rel} row names question {r.get('question')}")
                    return 2
                if r.get("split") != "eval":
                    print(f"REFUSE: {answerset_rel} row split {r.get('split')!r} != 'eval'")
                    return 2
                rows.append(
                    {
                        "question": {
                            "qid": qid,
                            "kind": kind,
                            "instructions": qdef["instructions"],
                            "criteria": criteria,
                        },
                        "state": r["state"],
                        "answer": r["answer"],
                        "license": r.get("license"),
                        "source_dataset": r.get("source", {}).get("dataset"),
                    }
                )
                n_by_kind[kind] += 1
                gold_classes[kind].add(str(r["answer"]))

        # Population census printed for the registry pins; the builder
        # asserts it at max_rows 0 so a drifted fetch reds loud.
        total_rows += len(rows)
        print(f"{PACK_DIRS[pack_id]}: {len(rows)} rows — {n_by_kind}")
        print(f"  gold classes: " + json.dumps({k: sorted(v) for k, v in gold_classes.items()}))
        envelope = {
            "rows": [
                {"row_idx": i, "row": row} for i, row in enumerate(sorted(rows, key=lambda x: x["question"]["qid"]))
            ]
        }
        (suite_dir / "test-000.json").write_text(
            json.dumps(envelope, ensure_ascii=False, indent=1) + "\n"
        )

    print(f"total answer-set rows: {total_rows} (index pins {index['counts']['answerset_rows']})")
    if total_rows != index["counts"]["answerset_rows"]:
        print("REFUSE: fetched row census != index.json answerset_rows")
        return 2
    print("OK — all packs fetched at the pin, sha256-verified, envelopes written")
    return 0


if __name__ == "__main__":
    sys.exit(main())
