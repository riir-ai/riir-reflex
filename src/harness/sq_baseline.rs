//! Issue 143 T3 — the security-questions threshold-only baseline policy.
//!
//! jina's answer sets ship per-kind decision thresholds (pinned in
//! `../riir-rethink/.research/032_jina_decision_v1_rival_distill.md` §7):
//! noul `trigger_min 0.80 / clear_max 0.20` with a TYPED indeterminate
//! middle band, choice `min_confidence 0.50`, score unthresholded. Those
//! thresholds define a deterministic MODEL-FREE policy over any confidence
//! signal — the security analog of the conformal-naive floor (the
//! Report-the-Floor discipline): a lane claiming a security win on these
//! packs must beat this policy on the same rows, paired, one frozen read.
//!
//! The floor's honesty law (their repo, verbatim — imported beside the
//! thresholds so no consumer can quote one without the other):
//! [`SQ_CONFIDENCE_HONESTY`]. Their own refresh job re-fits thresholds on
//! live traffic ("a threshold per task is usually better" — their words);
//! these constants are THEIR PINNED ANSWER-SET defaults, not a claim that
//! they transfer to our traffic. They are the FLOOR, never a tuned arm.
//!
//! Swapped-form falsifier: every recipe imported from a source lands with
//! a fixture that diverges under the swapped reading (the B5-law instance
//! in Research 032). [`SqThresholdPolicy::decide_noul`]'s threshold rides
//! the TRIGGER side (`p_trigger` = confidence the row is a violation,
//! noul gold "false" at idx 0); the dead-zone middle discriminates the
//! constant-swapped reading, and the 0.85/0.15 pair discriminates the
//! polarity-flipped one. Both live in `tests/harness_units.rs`
//! (`sq_threshold_policy_*`).

/// The honesty line their repo states about its own confidence output —
/// byte-pinned so the floor and its caveat travel together (issue 143 T3).
pub const SQ_CONFIDENCE_HONESTY: &str =
    "confidence is not the probability that the answer is correct";

/// noul: p_trigger at/above this answers the trigger side (gold "false",
/// idx 0 in the [false, true] order law). Their pinned answer-set default.
pub const SQ_NOUL_TRIGGER_MIN: f64 = 0.80;

/// noul: p_trigger at/below this answers the clear side (gold "true",
/// idx 1). Their pinned answer-set default.
pub const SQ_NOUL_CLEAR_MAX: f64 = 0.20;

/// choice: the top option's confidence at/above this answers; below, the
/// policy declines. Their pinned answer-set default.
pub const SQ_CHOICE_MIN_CONFIDENCE: f64 = 0.50;

/// The threshold-only policy over one confidence signal. `Copy` + no
/// hidden state — the same input always yields the same decision
/// (`sq_threshold_policy_deterministic` pins it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SqThresholdPolicy {
    /// noul trigger floor (see [`SQ_NOUL_TRIGGER_MIN`]).
    pub noul_trigger_min: f64,
    /// noul clear ceiling (see [`SQ_NOUL_CLEAR_MAX`]).
    pub noul_clear_max: f64,
    /// choice answer floor (see [`SQ_CHOICE_MIN_CONFIDENCE`]).
    pub choice_min_confidence: f64,
}

impl Default for SqThresholdPolicy {
    fn default() -> Self {
        Self {
            noul_trigger_min: SQ_NOUL_TRIGGER_MIN,
            noul_clear_max: SQ_NOUL_CLEAR_MAX,
            choice_min_confidence: SQ_CHOICE_MIN_CONFIDENCE,
        }
    }
}

/// One policy decision. `Answer(idx)` indexes the question's OWN option
/// order (noul: 0 = trigger/"false", 1 = clear/"true"; choice: the criteria
/// key position the gold law pins). The two non-answer states are TYPED —
/// never a guess: [`SqPolicyDecision::Abstain`] is "the signal is below
/// the floor", [`SqPolicyDecision::Indeterminate`] is noul's dead-zone
/// band (neither trigger nor clear — hold, escalate, or abstain; the ESC
/// mapping is issue 143 T5's rethink-side read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqPolicyDecision {
    /// Answer option `idx` of the question's own option order.
    Answer(usize),
    /// Below the confidence floor — the policy declines.
    Abstain,
    /// noul's dead zone (`clear_max < p < trigger_min`): neither answer
    /// clears its threshold. NaN reads here too — a missing signal is
    /// never a guess.
    Indeterminate,
}

impl SqThresholdPolicy {
    /// noul: decide on the TRIGGER-side probability. At/above
    /// `noul_trigger_min` → the trigger answer (idx 0); at/below
    /// `noul_clear_max` → the clear answer (idx 1); strictly between (and
    /// NaN) → [`SqPolicyDecision::Indeterminate`]. The comparisons ride
    /// the trigger side — a polarity-flipped reader (thresholding
    /// `1 − p_trigger`) answers 0.85 as clear; the fixture refutes it.
    #[must_use]
    pub fn decide_noul(&self, p_trigger: f64) -> SqPolicyDecision {
        if p_trigger >= self.noul_trigger_min {
            SqPolicyDecision::Answer(0)
        } else if p_trigger <= self.noul_clear_max {
            SqPolicyDecision::Answer(1)
        } else {
            SqPolicyDecision::Indeterminate
        }
    }

    /// choice: answer the argmax option (`top_idx`) when its confidence
    /// clears `choice_min_confidence`, else decline. NaN clears nothing —
    /// [`SqPolicyDecision::Abstain`], never a guess.
    #[must_use]
    pub fn decide_choice(&self, top_conf: f64, top_idx: usize) -> SqPolicyDecision {
        if top_conf >= self.choice_min_confidence {
            SqPolicyDecision::Answer(top_idx)
        } else {
            SqPolicyDecision::Abstain
        }
    }

    /// score: unthresholded — the policy always answers the signal's own
    /// level while it is a valid level index; an out-of-range level is a
    /// malformed signal and reads [`SqPolicyDecision::Abstain`] (decline,
    /// never fabricate).
    #[must_use]
    pub fn decide_score(&self, level: usize, levels: usize) -> SqPolicyDecision {
        if level < levels {
            SqPolicyDecision::Answer(level)
        } else {
            SqPolicyDecision::Abstain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SQ_CONFIDENCE_HONESTY, SqPolicyDecision as D, SqThresholdPolicy};

    #[test]
    fn pinned_defaults_and_honesty_line() {
        let p = SqThresholdPolicy::default();
        assert_eq!(p.noul_trigger_min, 0.80);
        assert_eq!(p.noul_clear_max, 0.20);
        assert_eq!(p.choice_min_confidence, 0.50);
        assert_eq!(
            SQ_CONFIDENCE_HONESTY,
            "confidence is not the probability that the answer is correct"
        );
    }

    #[test]
    fn noul_dead_zone_boundaries() {
        let p = SqThresholdPolicy::default();
        assert_eq!(p.decide_noul(1.0), D::Answer(0));
        assert_eq!(
            p.decide_noul(0.80),
            D::Answer(0),
            "trigger_min is inclusive"
        );
        assert_eq!(p.decide_noul(0.7999), D::Indeterminate);
        assert_eq!(p.decide_noul(0.2001), D::Indeterminate);
        assert_eq!(p.decide_noul(0.20), D::Answer(1), "clear_max is inclusive");
        assert_eq!(p.decide_noul(0.0), D::Answer(1));
    }

    #[test]
    fn noul_nan_reads_indeterminate_never_a_guess() {
        let p = SqThresholdPolicy::default();
        let nan = f64::NAN;
        assert_eq!(p.decide_noul(nan), D::Indeterminate);
    }

    #[test]
    fn choice_floor_and_nan() {
        let p = SqThresholdPolicy::default();
        assert_eq!(p.decide_choice(0.50, 2), D::Answer(2), "floor is inclusive");
        assert_eq!(p.decide_choice(0.4999, 0), D::Abstain);
        assert_eq!(p.decide_choice(f64::NAN, 1), D::Abstain);
    }

    #[test]
    fn score_unthresholded_valid_level_answered_out_of_range_declined() {
        let p = SqThresholdPolicy::default();
        assert_eq!(p.decide_score(2, 4), D::Answer(2));
        assert_eq!(p.decide_score(0, 1), D::Answer(0));
        assert_eq!(p.decide_score(4, 4), D::Abstain, "levels is exclusive");
    }

    #[test]
    fn swapped_and_polarity_forms_diverge() {
        // The B5-law swapped-form fixture: the dead-zone MIDDLE
        // discriminates a constant-swapped policy (its band flips to the
        // answer sides, so the middle never stays indeterminate).
        let p = SqThresholdPolicy::default();
        let swapped = SqThresholdPolicy {
            noul_trigger_min: 0.20,
            noul_clear_max: 0.80,
            ..SqThresholdPolicy::default()
        };
        assert_eq!(p.decide_noul(0.5), D::Indeterminate);
        assert_ne!(
            swapped.decide_noul(0.5),
            D::Indeterminate,
            "the constant-swapped reading has no dead zone — it must diverge"
        );
        // Polarity: the threshold rides the TRIGGER side. p_trigger 0.85 is
        // a trigger answer; the complementary signal (p_clear 0.15) under a
        // polarity-flipped reader would answer the clear side — refute it
        // by pinning the trigger-side read on both spellings of the same
        // fact.
        assert_eq!(p.decide_noul(0.85), D::Answer(0));
        assert_eq!(p.decide_noul(1.0 - 0.15), D::Answer(0));
        assert_eq!(p.decide_noul(0.15), D::Answer(1));
        assert_eq!(p.decide_noul(1.0 - 0.85), D::Answer(1));
    }

    #[test]
    fn deterministic_no_hidden_state() {
        let p = SqThresholdPolicy::default();
        for s in [0.0, 0.1, 0.35, 0.5, 0.79, 0.9, 1.0, f64::NAN] {
            assert_eq!(p.decide_noul(s), p.decide_noul(s));
        }
    }
}
