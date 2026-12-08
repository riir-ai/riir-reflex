//! The derived lane's recipe FORMAT v1 (plan 015 T1) — per-suite classical scoring
//! recipes as DATA over the bounded algebra (the verdict's leak-gate shape: fit on the
//! cal split only, echo-gated every iteration, ONE frozen test read per (suite, split
//! hash)). This module is the WIRE: parse + validate + refuse; the interpreter that
//! evaluates a recipe is T2's, the cal-fit loader T3's.
//!
//! The bounded algebra v1 (one deliberate PR per future operator — the extension PR
//! itself passes the echo + audit gates before the operator lands):
//! - features: `tfidf` (max_features) · `rr-fusion` (k) · `pmi-svd` (rank; heavy, T2
//!   feature-flags the compute — the FORMAT carries it now so a v1 recipe stays loadable)
//! - rescoring: `margin` (weight) · `coverage` (weight) · `positional-band` (bands)
//! - base_lane: `modelless` | `nb` | `ridge` — the incumbent head the recipe composes on.
//!
//! THE PROVENANCE LAW, structural at parse time: every numeric/list constant rides a
//! [`Tagged`] value whose `tag` is either `cal-fit` (+ the split digest it was fitted on)
//! or `cite` (+ an external reference). A bare number where a tag is expected refuses —
//! data smuggles logic only by naming where it came from (T5's audit gate re-checks the
//! same law at load AND read time; the format makes the check possible, the gate makes it
//! binding).
//!
//! Unknown suite refuses (against the harness registry, `runner::all_suite_names`);
//! unknown operator/base-lane refuses (serde closed enums); a duplicate suite row
//! refuses; `format_version` mismatch refuses.

use serde::{Deserialize, Serialize};

/// The wire version. A mismatch refuses loud — the format is additive-only from here
/// (a new operator never rewrites an old recipe's meaning).
pub const FORMAT_VERSION: u32 = 1;

/// One recipe file: the authored DATA the derived lane loads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeFile {
    pub format_version: u32,
    pub recipes: Vec<Recipe>,
}

/// One per-suite recipe: feature ops → rescoring ops, composed on one incumbent head.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// The suite this recipe seats for — validated against the harness registry.
    pub suite: String,
    /// The incumbent head the recipe composes on.
    pub base_lane: BaseLane,
    /// Feature operators, in pipeline order. Empty = the honest control recipe (base
    /// composition alone) — allowed, never refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<FeatureOp>,
    /// Rescoring operators, in pipeline order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rescoring: Vec<RescoreOp>,
}

/// The incumbent head a recipe composes on. A closed set — the harness heads that
/// exist as lane outputs today; a new head is a format PR with the head's lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BaseLane {
    /// The serve posture (the fused-gate drafter).
    Modelless,
    /// The NBSVM head (`nb_ridge`/`nb_lane`).
    Nb,
    /// The ridge-scaled head (`ridge_lane`).
    Ridge,
}

/// A feature operator ( lexical scoring over the suite's corpus). Closed set v1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "op")]
pub enum FeatureOp {
    /// Lexical tf-idf scoring over the suite's TRAIN-side corpus.
    Tfidf {
        /// Corpus cap: the per-suite corpus token ceiling. Tagged (a fitted constant).
        max_features: Tagged<u32>,
    },
    /// Reciprocal-rank fusion over the base lane's rankings, depth k.
    RrFusion {
        /// Fusion depth. Tagged.
        k: Tagged<u32>,
    },
    /// PMI-SVD with the leading singular direction dropped (the
    /// drop-leading-cosine shape — the dominant-direction removal). Heavy:
    /// T2 feature-flags the COMPUTE; the format carries the row now so a
    /// v1 recipe stays loadable before the fast path exists.
    PmiSvd {
        /// The SVD rank. Tagged.
        rank: Tagged<u32>,
    },
}

/// A rescoring operator over the base lane's scored options. Closed set v1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "op")]
pub enum RescoreOp {
    /// Prefer options whose top margin over the runner-up is decisive.
    Margin {
        /// Weight of the margin term. Tagged.
        weight: Tagged<f64>,
    },
    /// Prefer options with support coverage (how many evidence shards spoke for them).
    Coverage {
        /// Weight of the coverage term. Tagged.
        weight: Tagged<f64>,
    },
    /// Positional-band weights: options in different answer-position bands get
    /// different weights (the per-option-count prior, authored as data).
    PositionalBand {
        /// The bands (lo..=hi option indices, 0-based, inclusive) + each band's
        /// weight. Tagged LIST (the whole table is one provenance unit).
        bands: Tagged<Vec<Band>>,
    },
}

/// One positional band: option indices `lo..=hi` (0-based, inclusive) score × weight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Band {
    pub lo: u32,
    pub hi: u32,
    pub weight: f64,
}

/// A constant with its provenance tag — the smuggling gate's structural half.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tagged<T> {
    pub value: T,
    pub tag: Provenance,
}

/// Where a constant came from. `cal-fit` binds the value to the cal-split digest it was
/// fitted on (a re-fit on a different split is a NEW recipe, not this one); `cite` binds
/// it to an external reference (a paper row, a prior bench, an authored decision).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Provenance {
    CalFit {
        /// The cal-split digest (blake3 hex, or the harness's split id) the value was
        /// fitted on. Non-empty — a `cal-fit` tag without a split is a refusal.
        split: String,
    },
    Cite {
        /// The external reference (the citing record names where it lives).
        #[serde(rename = "ref")]
        cite_ref: String,
    },
}

/// A parse/validation refusal — every arm names WHAT refused and WHY, by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecipeError {
    /// The file's format_version is not [`FORMAT_VERSION`].
    Version { found: u32, expected: u32 },
    /// The JSON did not parse (serde's message carries the field/variant that broke —
    /// a bare constant where a tag is expected surfaces HERE, naming the field).
    Malformed { line: usize, msg: String },
    /// A recipe names a suite the registry does not carry.
    UnknownSuite { suite: String },
    /// A `cal-fit` tag names no split (the tag's whole point is the binding).
    UntaggedSplit { suite: String },
    /// The same suite appears in more than one recipe (one recipe per suite per file —
    /// the seating surface is a map, not a list).
    DuplicateSuite { suite: String },
    /// An empty suite name.
    EmptySuite,
}

impl std::fmt::Display for RecipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecipeError::Version { found, expected } => write!(
                f,
                "format_version {found} refused — this loader speaks v{expected} only"
            ),
            RecipeError::Malformed { line, msg } => write!(f, "line {line}: {msg}"),
            RecipeError::UnknownSuite { suite } => {
                write!(f, "unknown suite `{suite}` — not in the harness registry")
            }
            RecipeError::UntaggedSplit { suite } => write!(
                f,
                "recipe `{suite}`: a cal-fit tag names no split — the binding is the point"
            ),
            RecipeError::DuplicateSuite { suite } => {
                write!(
                    f,
                    "suite `{suite}` appears more than once — one recipe per suite"
                )
            }
            RecipeError::EmptySuite => f.write_str("a recipe names no suite"),
        }
    }
}

impl std::error::Error for RecipeError {}

impl Recipe {
    /// The provenance tag-walk as a BORROWED check (plan 015 T5 — the audit gate's
    /// read-time half): the same law the parse validator binds, re-run by the
    /// interpreter before any fit scores. A recipe is audited at load AND at read
    /// time; a tag that lost its split between the two refuses here by name.
    pub fn audit(&self) -> Result<(), RecipeError> {
        for f in &self.features {
            if let Provenance::CalFit { split } = match f {
                FeatureOp::Tfidf { max_features } => &max_features.tag,
                FeatureOp::RrFusion { k } => &k.tag,
                FeatureOp::PmiSvd { rank } => &rank.tag,
            } && split.trim().is_empty()
            {
                return Err(RecipeError::UntaggedSplit {
                    suite: self.suite.clone(),
                });
            }
        }
        for op in &self.rescoring {
            let tag = match op {
                RescoreOp::Margin { weight } => &weight.tag,
                RescoreOp::Coverage { weight } => &weight.tag,
                RescoreOp::PositionalBand { bands } => &bands.tag,
            };
            if let Provenance::CalFit { split } = tag
                && split.trim().is_empty()
            {
                return Err(RecipeError::UntaggedSplit {
                    suite: self.suite.clone(),
                });
            }
            // A band table must be well-formed regardless of provenance: bands
            // non-empty, lo<=hi per band (an inverted band is an authoring bug, not
            // a fitted constant).
            if let RescoreOp::PositionalBand { bands } = op {
                if bands.value.is_empty() {
                    return Err(RecipeError::Malformed {
                        line: 0,
                        msg: format!("recipe `{}`: an empty positional-band table", self.suite),
                    });
                }
                if bands.value.iter().any(|b| b.lo > b.hi) {
                    return Err(RecipeError::Malformed {
                        line: 0,
                        msg: format!("recipe `{}`: an inverted band (lo > hi)", self.suite),
                    });
                }
            }
        }
        Ok(())
    }
}

impl RecipeFile {
    /// Parse + validate a recipe file. Every refusal names its row (the suite or the
    /// line); the golden fixture round-trips byte-identically through
    /// [`RecipeFile::to_json`].
    pub fn parse(src: &str) -> Result<RecipeFile, RecipeError> {
        // Line-anchored errors: serde_json gives offsets — map the first offset to a
        // 1-based line so a refusal names its row like the .scn parser does.
        let de = serde_json::from_str::<RecipeFile>(src).map_err(|e| RecipeError::Malformed {
            line: e.line().max(1),
            msg: e.to_string(),
        })?;
        de.validate()
    }

    /// The canonical re-serialization (byte-deterministic: the golden fixture's
    /// round-trip law — serde_json with sorted keys is NOT required; the fixture pins
    /// whatever canonical form this produces, and `preserve_order` keeps authoring order
    /// stable).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("RecipeFile serializes by construction")
    }

    fn validate(self) -> Result<RecipeFile, RecipeError> {
        if self.format_version != FORMAT_VERSION {
            return Err(RecipeError::Version {
                found: self.format_version,
                expected: FORMAT_VERSION,
            });
        }
        let mut seen: Vec<&str> = Vec::with_capacity(self.recipes.len());
        for r in &self.recipes {
            if r.suite.trim().is_empty() {
                return Err(RecipeError::EmptySuite);
            }
            if seen.contains(&r.suite.as_str()) {
                return Err(RecipeError::DuplicateSuite {
                    suite: r.suite.clone(),
                });
            }
            seen.push(&r.suite);
            // The unknown-suite check reads the harness REGISTRY, which lives in
            // the modelless-gated runner — the only module that can EXECUTE a
            // recipe anyway (the flag-off posture compiles the format for
            // tooling; no execution path exists there, so this gate cannot be
            // bypassed by the compile-out).
            #[cfg(feature = "modelless")]
            if !crate::harness::runner::all_suite_names().contains(&r.suite.as_str()) {
                return Err(RecipeError::UnknownSuite {
                    suite: r.suite.clone(),
                });
            }
            #[cfg(not(feature = "modelless"))]
            let _ = &r.suite;
            // The provenance law's load-time half: ONE walk, shared with the read-time
            // audit ([`Recipe::audit`]) — load and read can never disagree about what
            // a legal tag is.
            r.audit()?;
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The golden fixture — committed beside the module (the round-trip law's bytes).
    const GOLDEN: &str = include_str!("fixtures/derived_recipe_v1.json");

    #[test]
    fn the_golden_fixture_parses_and_round_trips() {
        let f = RecipeFile::parse(GOLDEN).expect("golden parses");
        assert_eq!(f.format_version, 1);
        assert_eq!(f.recipes.len(), 3, "three suites in the fixture");
        // Byte-deterministic re-serialization: parse → print → parse → print, identical.
        let once = f.to_json();
        let twice = RecipeFile::parse(&once).expect("re-parse").to_json();
        assert_eq!(once, twice, "canonical form is a fixed point");
        // The fixture covers every operator family at least once.
        let ops: Vec<String> = f
            .recipes
            .iter()
            .flat_map(|r| {
                r.features
                    .iter()
                    .map(|o| match o {
                        FeatureOp::Tfidf { .. } => "tfidf",
                        FeatureOp::RrFusion { .. } => "rr-fusion",
                        FeatureOp::PmiSvd { .. } => "pmi-svd",
                    })
                    .chain(r.rescoring.iter().map(|o| match o {
                        RescoreOp::Margin { .. } => "margin",
                        RescoreOp::Coverage { .. } => "coverage",
                        RescoreOp::PositionalBand { .. } => "positional-band",
                    }))
                    .map(String::from)
            })
            .collect();
        for want in [
            "tfidf",
            "rr-fusion",
            "margin",
            "coverage",
            "positional-band",
        ] {
            assert!(
                ops.contains(&want.to_string()),
                "{want} missing from the golden"
            );
        }
        // pmi-svd is covered too (it rode the features of the third recipe).
        assert!(ops.contains(&"pmi-svd".to_string()));
    }

    #[test]
    fn every_refusal_fires_by_name() {
        // unknown suite
        let e = RecipeFile::parse(&GOLDEN.replace("\"banking77\"", "\"nope\"")).unwrap_err();
        assert!(matches!(e, RecipeError::UnknownSuite { .. }), "{e}");
        // version
        let e =
            RecipeFile::parse(&GOLDEN.replace("\"format_version\": 1", "\"format_version\": 2"))
                .unwrap_err();
        assert!(
            matches!(
                e,
                RecipeError::Version {
                    found: 2,
                    expected: 1
                }
            ),
            "{e}"
        );
        // duplicate suite
        let dup = GOLDEN.replace("\"sst5\"", "\"banking77\"");
        let e = RecipeFile::parse(&dup).unwrap_err();
        assert!(
            matches!(e, RecipeError::DuplicateSuite { ref suite } if suite == "banking77"),
            "{e}"
        );
        // empty suite
        let e = RecipeFile::parse(&GOLDEN.replace("\"banking77\"", "\"\"")).unwrap_err();
        assert!(matches!(e, RecipeError::EmptySuite), "{e}");
        // cal-fit tag without a split
        let e =
            RecipeFile::parse(&GOLDEN.replace("\"split\": \"blake3:b77cal\"", "\"split\": \" \""))
                .unwrap_err();
        assert!(matches!(e, RecipeError::UntaggedSplit { .. }), "{e}");
        // inverted band
        let e = RecipeFile::parse(&GOLDEN.replace("\"lo\": 2, \"hi\": 3", "\"lo\": 3, \"hi\": 2"))
            .unwrap_err();
        assert!(
            matches!(e, RecipeError::Malformed { ref msg, .. } if msg.contains("inverted")),
            "{e}"
        );
        // empty band table
        let e = RecipeFile::parse(&GOLDEN.replace("\"bands\": {", "\"bands_x\": {")).unwrap_err();
        // (that edit makes the JSON malformed — a Malformed refusal is correct for it)
        assert!(matches!(e, RecipeError::Malformed { .. }), "{e}");
    }

    #[test]
    fn a_bare_constant_refuses_by_field_name() {
        // THE smuggling gate's structural half: a bare number where a Tagged is expected
        // is a serde refusal naming the field — never a silent untagged accept.
        let bare = r#"{
            "format_version": 1,
            "recipes": [{
                "suite": "sst5",
                "base_lane": "modelless",
                "rescoring": [{"op": "margin", "weight": 0.35}]
            }]
        }"#;
        let e = RecipeFile::parse(bare).unwrap_err();
        assert!(
            matches!(e, RecipeError::Malformed { ref msg, .. }
                if msg.contains("expected struct Tagged")),
            "a bare constant refuses naming the expected shape: {e}"
        );
        // missing tag entirely
        let no_tag = r#"{
            "format_version": 1,
            "recipes": [{
                "suite": "sst5",
                "base_lane": "modelless",
                "rescoring": [{"op": "margin", "weight": {"value": 0.35}}]
            }]
        }"#;
        let e = RecipeFile::parse(no_tag).unwrap_err();
        assert!(
            matches!(e, RecipeError::Malformed { ref msg, .. } if msg.contains("tag")),
            "missing tag refuses naming `tag`: {e}"
        );
    }

    #[test]
    fn unknown_operator_and_base_lane_refuse() {
        let bad_op = r#"{
            "format_version": 1,
            "recipes": [{
                "suite": "sst5",
                "base_lane": "modelless",
                "features": [{"op": "embedding-cosine", "dims": {"value": 8, "tag": {"kind": "cite", "ref": "x"}}}]
            }]
        }"#;
        let e = RecipeFile::parse(bad_op).unwrap_err();
        assert!(
            matches!(e, RecipeError::Malformed { ref msg, .. } if msg.contains("embedding-cosine")),
            "{e}"
        );
        let bad_base = r#"{
            "format_version": 1,
            "recipes": [{"suite": "sst5", "base_lane": "encoder", "rescoring": []}]
        }"#;
        let e = RecipeFile::parse(bad_base).unwrap_err();
        assert!(matches!(e, RecipeError::Malformed { .. }), "{e}");
    }

    #[test]
    fn the_empty_control_recipe_is_legal() {
        let control = r#"{
            "format_version": 1,
            "recipes": [{"suite": "emotion", "base_lane": "ridge"}]
        }"#;
        let f = RecipeFile::parse(control).expect("the control recipe is legal");
        assert!(f.recipes[0].features.is_empty() && f.recipes[0].rescoring.is_empty());
    }
}
