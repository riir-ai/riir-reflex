#!/usr/bin/env python3
"""Stage-append gate for the synth holdouts (riir-rethink plan 022 T2, the
T-C2 arms).

A FRESH `synth_suite.py` run lands in a STAGING out-dir (its own journal,
identity pin, seed). This script runs the plan's page-batch census of the
staging batch against the REAL split dir and, on PASS only, splices the
pages in (renamed to the next free page indices — the existing pages are
never rewritten) and appends a growth entry to the real manifest. On ANY
census violation it prints every reason, exits 1, and touches nothing in
the real dir — the pages do not join the split.

Census arms (plan 022 §1/§3 T-C2):
  1. staging manifest sanity (suite/split/generator/judge/veto/seed present,
     digests not the `?` placeholder);
  2. page shape: every page exactly 100 rows, `partial: false`,
     `num_rows_per_page: 100`, page count == rows/100, features labels match;
  3. page-digest integrity: every staging file's digest equals the staging
     manifest's recorded digest;
  4. per-label balance exactly at quota;
  5. zero normalized dupes within the new batch;
  6. zero rows outside 5–45 words (defense-in-depth: the generator's
     clean_lines already enforces this);
  7. zero normalized overlap vs the REAL train pages AND vs the REAL
     existing split pages (the staging run only blocks train — new-vs-old-
     test overlap is NOT blocked at generation, so this arm is the gate);
  8. REAL-dir freeze pre-check: every existing split page on disk still
     digests to the real manifest's recorded digest (the frozen base);
  9. continuity: existing page indices are exactly 0..K contiguous — the
     splice starts at K+1 (plan 022 pins append AFTER the existing pages).

On PASS: copies the staging pages under their new names, re-verifies the
old pages byte-frozen after the splice, appends
`man[<split>_growth]` (a list — one entry per growth run; the original
`man[<split>]` entry is never touched) and prints a
`GROWTH_ENTRY_JSON:` line for the execution record.
"""

import argparse
import hashlib
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path


def page_digest(b):
    try:
        import blake3  # type: ignore
        return "blake3:" + blake3.blake3(b).hexdigest()
    except ImportError:
        return "sha256:" + hashlib.sha256(b).hexdigest()


def norm(text):
    return re.sub(r"[^a-z0-9 ]+", "", text.lower()).strip()


def load_pages(out_dir, split):
    """{name: parsed page body} over the split's page files, sorted."""
    pages = {}
    for f in sorted(out_dir.glob(split + "-*.json")):
        pages[f.name] = json.loads(f.read_bytes())
    return pages


def page_rows(body):
    return [r["row"] for r in body.get("rows", [])]


def page_texts(body):
    return [r["text"] for r in page_rows(body)]


def page_labels(body):
    return [r["label"] for r in page_rows(body)]


def census(staging, real, split):
    """Returns (ok, reasons, info). Every arm reports; one pass collects all."""
    reasons = []
    info = {}

    sman_path = staging / "manifest.json"
    if not sman_path.exists():
        return False, ["staging manifest missing: %s" % sman_path], info
    sman = json.loads(sman_path.read_text(encoding="utf-8"))
    gen_entry = sman.get(split)
    if not isinstance(gen_entry, dict):
        return False, ["staging manifest has no %r generation entry" % split], info

    labels = sman.get("labels") or []
    if not labels:
        reasons.append("staging manifest labels missing")
    if sman.get("suite") != "emotion_syn":
        reasons.append("staging manifest suite %r != emotion_syn" % sman.get("suite"))

    for key in ("generator", "judge"):
        be = gen_entry.get(key) or {}
        if not be.get("name") or not be.get("digest") or be.get("digest") == "?":
            reasons.append("staging %s identity missing/placeholder" % key)
    for key in ("seed", "prompts", "temp", "k", "seconds"):
        if key not in gen_entry:
            reasons.append("staging generation record missing %r" % key)
    veto = gen_entry.get("veto") or {}
    if not veto:
        reasons.append("staging per-label veto rates missing")
    else:
        for lab in labels:
            if lab not in veto:
                reasons.append("veto rates missing for label %r" % lab)

    n_rows = int(gen_entry.get("rows") or 0)
    quota = int(gen_entry.get("per_label") or 0)
    if n_rows <= 0 or quota <= 0:
        reasons.append("staging rows/per_label not positive (%r/%r)" % (n_rows, quota))
    elif n_rows != quota * len(labels):
        reasons.append("staging rows %d != per_label %d x labels %d"
                       % (n_rows, quota, len(labels)))
    pages_rec = gen_entry.get("pages") or {}
    if len(pages_rec) * 100 != n_rows:
        reasons.append("manifest pages %d != rows/100 (%d)"
                       % (len(pages_rec), n_rows // 100 if n_rows else 0))

    # -- the staging pages ------------------------------------------------
    pages = load_pages(staging, split)
    if sorted(pages) != sorted(pages_rec):
        reasons.append("staging page files %r != manifest pages %r"
                       % (sorted(pages), sorted(pages_rec)))

    all_texts, all_labels = [], []
    for name in sorted(pages):
        body = pages[name]
        rows = body.get("rows") or []
        if len(rows) != 100:
            reasons.append("%s: %d rows, not a full 100-row page" % (name, len(rows)))
        if body.get("partial") is not False:
            reasons.append("%s: partial flag %r" % (name, body.get("partial")))
        if body.get("num_rows_per_page") != 100:
            reasons.append("%s: num_rows_per_page %r" % (name, body.get("num_rows_per_page")))
        if body.get("num_rows_total") != n_rows:
            reasons.append("%s: num_rows_total %r != this generation's %d"
                           % (name, body.get("num_rows_total"), n_rows))
        feats = (body.get("features") or [{}])
        names = {f.get("name") for f in feats}
        if names != {"text", "label"}:
            reasons.append("%s: features %r" % (name, names))
        label_names = None
        for f in feats:
            if f.get("name") == "label":
                label_names = (f.get("type") or {}).get("names")
        if label_names is not None and labels and list(label_names) != list(labels):
            reasons.append("%s: label names %r != manifest labels %r"
                           % (name, list(label_names), list(labels)))
        for r in page_rows(body):
            if not isinstance(r.get("text"), str) or not r["text"]:
                reasons.append("%s: non-string/empty text row" % name)
            li = r.get("label")
            if not isinstance(li, int) or li < 0 or (labels and li >= len(labels)):
                reasons.append("%s: label index %r out of range" % (name, li))
        digest = page_digest((staging / name).read_bytes())
        if pages_rec.get(name) != digest:
            reasons.append("%s: file digest %s != manifest %s"
                           % (name, digest, pages_rec.get(name)))
        all_texts.extend(page_texts(body))
        all_labels.extend(page_labels(body))

    if len(all_texts) != n_rows:
        reasons.append("staging page rows %d != manifest rows %d" % (len(all_texts), n_rows))
    counts = {}
    for li in all_labels:
        counts[li] = counts.get(li, 0) + 1
    if quota > 0:
        for li in range(len(labels)):
            if counts.get(li, 0) != quota:
                reasons.append("label %d kept %d != quota %d" % (li, counts.get(li, 0), quota))

    seen = {}
    dupes = 0
    word_outliers = 0
    for t in all_texts:
        key = norm(t)
        if key in seen:
            dupes += 1
        seen[key] = True
        w = len(t.split())
        if w < 5 or w > 45:
            word_outliers += 1
    if dupes:
        reasons.append("%d normalized dupes within the new batch" % dupes)
    if word_outliers:
        reasons.append("%d rows outside 5-45 words" % word_outliers)
    info["dupes"] = dupes
    info["word_outliers"] = word_outliers
    info["rows"] = len(all_texts)

    # -- overlap vs the REAL dir ------------------------------------------
    if not real.exists():
        reasons.append("real dir missing: %s" % real)
        return False, reasons, info

    def real_norms(split_name):
        out = set()
        for body in load_pages(real, split_name).values():
            for t in page_texts(body):
                out.add(norm(t))
        return out

    train_norms = real_norms("train")
    split_norms = real_norms(split)
    ov_train = sum(1 for t in all_texts if norm(t) in train_norms)
    ov_split = sum(1 for t in all_texts if norm(t) in split_norms)
    if ov_train:
        reasons.append("%d new rows overlap the real train split" % ov_train)
    if ov_split:
        reasons.append("%d new rows overlap the real existing %s pages" % (ov_split, split))
    info["overlap_train"] = ov_train
    info["overlap_split"] = ov_split
    info["train_norms_checked"] = len(train_norms)
    info["existing_split_norms_checked"] = len(split_norms)

    # -- freeze pre-check + continuity on the REAL dir --------------------
    rman_path = real / "manifest.json"
    rman = json.loads(rman_path.read_text(encoding="utf-8")) if rman_path.exists() else {}
    base = rman.get(split) or {}
    base_pages = base.get("pages") or {}
    if not base_pages:
        reasons.append("real manifest has no %s.pages — cannot prove the base frozen" % split)
    real_files = load_pages(real, split)
    if sorted(real_files) != sorted(base_pages):
        reasons.append("real page files %r != real manifest pages %r"
                       % (sorted(real_files), sorted(base_pages)))
    for name, body in real_files.items():
        digest = page_digest((real / name).read_bytes())
        if base_pages.get(name) != digest:
            reasons.append("real %s: bytes drifted from its manifest digest (freeze broken)"
                           % name)
    idxs = []
    for name in real_files:
        m = re.match(re.escape(split) + r"-(\d+)\.json$", name)
        if not m:
            reasons.append("real page name outside the NNN convention: %s" % name)
        else:
            idxs.append(int(m.group(1)))
    if idxs and sorted(idxs) != list(range(len(idxs))):
        reasons.append("real page indices not contiguous 0..%d: %r" % (len(idxs) - 1, sorted(idxs)))
    next_idx = (max(idxs) + 1) if idxs else 0
    info["existing_pages"] = len(idxs)
    info["existing_rows"] = len(idxs) * 100
    info["next_page_index"] = next_idx
    info["grew_total_to"] = info["existing_rows"] + len(all_texts)

    return (not reasons), reasons, info


def splice(staging, real, split, info):
    sman = json.loads((staging / "manifest.json").read_text(encoding="utf-8"))
    gen_entry = sman[split]
    pages = load_pages(staging, split)
    labels = sman.get("labels") or []

    rman_path = real / "manifest.json"
    rman = json.loads(rman_path.read_text(encoding="utf-8"))
    base_pages = dict((rman.get(split) or {}).get("pages") or {})
    before = {name: page_digest((real / name).read_bytes()) for name in base_pages}

    start = info["next_page_index"]
    renamed = {}
    for off, name in enumerate(sorted(pages)):
        new_name = "%s-%03d.json" % (split, start + off)
        data = (staging / name).read_bytes()
        if page_digest(data) != gen_entry["pages"][name]:
            raise SystemExit("REFUSE splice: staging %s drifted from its own digest" % name)
        (real / new_name).write_bytes(data)
        renamed[new_name] = page_digest((real / new_name).read_bytes())
        if renamed[new_name] != gen_entry["pages"][name]:
            raise SystemExit("REFUSE splice: copied %s digest != staged digest" % new_name)

    for name, digest in before.items():
        if page_digest((real / name).read_bytes()) != digest:
            raise SystemExit("REFUSE: pre-existing %s changed during the splice" % name)

    entry = {
        "rows": gen_entry["rows"],
        "per_label": gen_entry["per_label"],
        "seed": gen_entry["seed"],
        "family": gen_entry.get("family"),
        "generator": gen_entry["generator"],
        "judge": gen_entry["judge"],
        "prompts": gen_entry["prompts"],
        "temp": gen_entry["temp"],
        "k": gen_entry["k"],
        "veto": gen_entry["veto"],
        "cross_split_blocked": gen_entry.get("cross_split_blocked"),
        "resumed_at_prompt": gen_entry.get("resumed_at_prompt"),
        "seconds": gen_entry["seconds"],
        "page_range": "%s-%03d..%s-%03d" % (split, start, split, start + len(pages) - 1),
        "pages": renamed,
        "existing_split_rows": info["existing_rows"],
        "grew_total_to": info["grew_total_to"],
        "census": {k: info[k] for k in (
            "dupes", "word_outliers", "overlap_train", "overlap_split",
            "train_norms_checked", "existing_split_norms_checked", "rows")},
        "spliced_at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%MZ"),
        "spliced_by": "scripts/synth_append_stage.py (plan 022 T2)",
    }
    key = split + "_growth"
    rman.setdefault(key, [])
    rman[key].append(entry)
    rman_path.write_text(json.dumps(rman, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return entry


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--staging", required=True, help="the fresh synth_suite out-dir")
    ap.add_argument("--real", required=True, help="the live dataset dir the pages join")
    ap.add_argument("--split", default="test")
    a = ap.parse_args()
    staging, real = Path(a.staging), Path(a.real)

    ok, reasons, info = census(staging, real, a.split)
    for r in reasons:
        print("T-C2 REFUSE: " + r)
    if not ok:
        print("CENSUS FAIL (%d reason(s)) — the pages do not join the split; "
              "staging left at %s for investigation" % (len(reasons), staging))
        sys.exit(1)

    entry = splice(staging, real, a.split, info)
    print("SPLICE OK: %d new pages (%s) joined %s; base %d pages byte-frozen; "
          "split now %d rows" % (len(entry["pages"]), entry["page_range"], real,
                                 info["existing_pages"], info["grew_total_to"]))
    print("GROWTH_ENTRY_JSON: " + json.dumps(entry, ensure_ascii=False))


if __name__ == "__main__":
    main()
