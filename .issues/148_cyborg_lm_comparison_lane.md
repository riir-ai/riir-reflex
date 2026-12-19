# Issue 148 — Cyborg-LM comparison lane (measurement-only)

**Status:** PROPOSED — claimed. Origin: reflex `.research/021_Cyborg_Language_Models_Program_Replacement.md` (track A). Measurement-only posture, same class as the mammoth (CC BY-NC) and StartLux lanes: never a product lane, adoption fail-closed.
**Claimed:** zed-321475ed@m3, 1797692882, expires 2026-12-21T15:08Z

## What this measures

"Cyborg Language Models" (Ivanitskiy/Hu/Sharkey, Dec 2026, <https://miv.name/clm>) replaced Gemma-3-270M's blocks 0-3 with 23,557 prefix-only Python programs (mined as explanations of SAE latents) plus a learned map, trained to KL against the intact model. Six replacement checkpoints are published (HF `mivanitskiy/clm-data-v1`, tag `v1`: 1M-window seed-0 runs — token map / pair MLP, each alone / + oracle / + best+extras). Their own downstream evaluation (HellaSwag/PIQA/ARC through lm-eval) is self-described "somewhat inconclusive". Our decision suites are fine-grained typed choices — exactly where a KL-0.22-0.25 degradation should show cleanly, giving the arena its first interpretability-replaced artifacts and a clean fidelity→utility row: do programs that explain latents well translate into decision utility, against the paper's own finding that program fidelity does NOT predict replacement utility?

## Design

- **Posture:** external oracle lane behind the harness seam (the gliner/agentjev/PAW precedents). Their released engine (`github.com/mivanit/cyborg-language-models`, GPL-3.0, package `cyborg_lm`) runs as a separate local process (JSONL or HTTP like the elephant/jeva lanes); we never link or vendor it. Clone into `.raw/` at pickup, pin the sha.
- **Arms:** the six published checkpoints; headline comparison = learned-map-alone vs +best+extras per map class (the paper's program-gain delta, re-measured on decision work), plus clean Gemma as the reference and the harness's own modelless lane as the floor.
- **Mapping law:** per the lane precedents — state/options rendered per their engine's prompting contract (one committed rendering per suite, disclosed); unparseable/looping generations recorded as refusals, never guessed; gold-label scoring on the protocol-honest split.
- **Latency + determinism:** program-eval cost is real (paper: ≈6.3 ms/token on 1k-token prompts, 56 CPU processes; decision prompts are shorter) — latency disclosed inside the hosted cell like every external lane, never quoted as engine latency; observed-repeat determinism check as usual.
- **Disclosures in the row:** replacement-vs-Gemma is a degraded-model comparison by construction; seeds/windows of the checkpoints fixed by their release; one rendering law per suite is the spec-authoring-quality confound class (the PAW precedent).

## License walls

- Engine code GPL-3.0 → external process only; no linkage, no vendoring, no distribution.
- Checkpoints = **"Model Derivatives" under the Gemma Terms of Use** → measurement-only; any product-surface adoption fails closed; the row says so beside the numbers.
- Programs/scores CC BY 4.0 → citable.

## Tasks

- [ ] Clone `cyborg-language-models` into `.raw/`, pin sha + license; bring up the reproduction configuration locally (base Gemma-3-270M + one checkpoint; the dataset ships the replacement config) — unblock gate for everything else.
- [ ] Serve one checkpoint behind the harness lane seam (JSONL subprocess posture first); smoke on banking77 (77-way, the stress cell) with 50 cases.
- [ ] Full cell on a quiet rig (`agent-mail rig run --exclusive --est`): 6 checkpoints × 9 suites, clean-Gemma reference arm, box-state provenance line, tables into `.benchmarks/`.
- [ ] Record the fidelity→utility row: per-checkpoint suite accuracy vs the paper's published program-fidelity stats for the same arm; verdict typed (the paper predicts no correlation — one frozen read decides on OUR suites).
- [ ] Republish benches (`../reflex-site/scripts/republish_bench.sh`), then `rm -rf .raw/` clone.

## Refusals (pre-registered)

- Engine will not boot on our boxes with the pinned config → issue closes ENVIRONMENT, named, not silent.
- A checkpoint missing at `v1` → measure what exists, disclose the absence; no substitution.
- Any temptation to adopt a checkpoint into a serving surface → refused by the license wall above; not an owner call, a wall.
