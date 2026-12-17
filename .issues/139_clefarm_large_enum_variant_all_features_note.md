# 139 — ClefArm::Http large_enum_variant at --all-features (hardening note, NOT fixed by the sweep)

**Status:** OPEN — filed by the amo clippy sweep (zed@amo, 2026-12-13) as a
record-only finding; the sweep judged the fix churn-without-gain and left
it. Claim it if the clef lane wants it.
**Claimed:** claude-m3-139@m3, 1797528480, expires 2026-12-17T23:28:00Z

`cargo clippy --workspace --all-targets --all-features` (the only posture
where `clef-ane` is on) fires `large_enum_variant` at
`src/lanes/clef.rs:740`: `ClefArm::Http(ClefLane)` carries ≥224 bytes
inline while the sibling `LocalAne` arm is already `Box`ed — the enum's
size is the max of its arms everywhere it is held.

Why NOT fixed by the sweep: `ClefArm` is a boot-time lane singleton
(constructed once in `ClefArm::from_env`, matched in 4 in-file arms +
`http_lane()`); boxing the Http arm touches ~7 sites across one file,
changes no observable, and buys nothing measurable — the lane is not a
hot path (one decide call per case, dominated by the HTTP round trip).
This is the posture-only style class, not a defect.

If the clef lane ever grows more arms or the enum starts being held in
bulk (per-case storage), box `Http(Box<ClefLane>)` in the same change —
the construction site is `clef.rs:782`, the match sites 762/787/798/809.

Session: zed@amo, epoch 1797193300.
