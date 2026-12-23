//! Stage 4 of a golden run: proposition candidates → person attributions → score (belief-lab#63).
//!
//! 1. [`build_document`] turns the transcript and the diarized turns into the
//!    proposition-api extraction document: the transcript text, with one segment per speaker
//!    turn (UTF-8 byte range plus golden person id) and a byte → seconds timing table.
//! 2. [`map_candidates`] verifies each draft candidate's span against that text and maps it to
//!    attributions with the owner's stance map (2026-11-04).
//! 3. [`score_attributions`] matches claims to golden propositions (embedding cosine at least a
//!    fixed threshold and within ±30 s of the golden `approxSeconds`) and scores every expected
//!    attribution, the `expectedNoAttribution` rules and fabricated attributions.
//!
//! Everything here is pure and deterministic. Embeddings are computed by the caller and passed
//! in as a [`Similarities`] table, so tests use small precomputed tables.

use crate::{words, GoldenAttribution, GoldenExpectations};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// The document, the candidate contract and the cue mapping are product code; they live in
// belief-cli and are re-exported here for the scorer and its callers.
pub use belief_cli::proposal::candidates::{
    map_candidates, resolve_holder, stance_from_cue, ByteSpan, Candidate, CandidateEvidence,
    CandidateReportingLayer, MappedCandidates, PredictedAttribution, UnattributedCandidate,
};
pub use belief_cli::proposal::document::{
    build_document, DocumentSegment, SourceDocument as StageFourDocument, TimedSpan,
};

/// A claim matches a golden attribution only within this distance of its `approxSeconds`.
pub const TIME_WINDOW_SECONDS: f64 = 30.0;
/// Unmatched claims this close below the threshold are listed as near-misses.
pub const NEAR_MISS_SIMILARITY: f64 = 0.05;
/// Claims above the threshold but outside the time window, up to this far, are near-misses.
pub const NEAR_MISS_SECONDS: f64 = 60.0;
/// The evidence quote and the golden quote must share this share of words (of the shorter).
pub const MIN_QUOTE_OVERLAP: f64 = 0.5;
/// Match strength of an attribution whose stance decision linked it to the proposition.
const LINKED: f64 = 1.0;
/// `AttributionScore::similarity_model` of a run scored by explicit proposition links.
pub const LINKED_MATCHING: &str = "explicit proposition links";

// ---------------------------------------------------------------------------------------------
// Matching and scoring
// ---------------------------------------------------------------------------------------------

/// Cosine similarity of each candidate's canonical text to each golden proposition text,
/// computed by the caller's embedding model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Similarities {
    pub model: String,
    pub revision: String,
    /// How the texts were embedded, e.g. `symmetric` (e5 `query: ` prefix on both sides).
    pub input_kind: String,
    /// `candidates[i][propositionId]` = cosine for candidate i.
    pub candidates: Vec<BTreeMap<String, f64>>,
}

impl Similarities {
    pub fn get(&self, candidate: usize, proposition: &str) -> f64 {
        self.candidates
            .get(candidate)
            .and_then(|row| row.get(proposition))
            .copied()
            .unwrap_or(f64::NEG_INFINITY)
    }
}

/// One NLI judgment of a claim (premise) against a golden proposition (hypothesis).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NliLabel {
    Entailment,
    Neutral,
    Contradiction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NliJudgment {
    pub label: NliLabel,
    /// Model probabilities for entailment, neutral and contradiction, as the receipt.
    pub probabilities: [f64; 3],
}

/// NLI judgments for the claim/proposition pairs that pass the e5 match, computed by the caller's
/// pinned NLI model (owner decision, belief-lab#63, 2026-11-04).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Polarity {
    pub model: String,
    pub revision: String,
    /// `candidates[i][propositionId]` for candidate i.
    pub candidates: Vec<BTreeMap<String, NliJudgment>>,
}

impl Polarity {
    pub fn label(&self, candidate: usize, proposition: &str) -> Option<NliLabel> {
        self.candidates
            .get(candidate)
            .and_then(|row| row.get(proposition))
            .map(|judgment| judgment.label)
    }

    /// Every pair at or above the similarity threshold needs a judgment: no silent default.
    pub fn check_complete(
        &self,
        golden: &GoldenExpectations,
        similarities: &Similarities,
        candidates: usize,
        threshold: f64,
    ) -> Result<(), String> {
        for candidate in 0..candidates {
            for proposition in &golden.propositions {
                if similarities.get(candidate, &proposition.id) >= threshold
                    && self.label(candidate, &proposition.id).is_none()
                {
                    return Err(format!(
                        "no NLI judgment for candidate {candidate} and `{}` from {}@{}",
                        proposition.id, self.model, self.revision
                    ));
                }
            }
        }
        Ok(())
    }
}

/// `endorses` ↔ `endorses_negation`; every other stance is unchanged.
pub fn flip_stance(stance: &str) -> String {
    match stance {
        "endorses" => "endorses_negation",
        "endorses_negation" => "endorses",
        other => other,
    }
    .to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoringConfig {
    pub similarity_threshold: f64,
    pub time_window_seconds: f64,
    pub near_miss_similarity: f64,
    pub near_miss_seconds: f64,
    pub min_quote_overlap: f64,
}

impl ScoringConfig {
    pub fn with_threshold(similarity_threshold: f64) -> Self {
        Self {
            similarity_threshold,
            time_window_seconds: TIME_WINDOW_SECONDS,
            near_miss_similarity: NEAR_MISS_SIMILARITY,
            near_miss_seconds: NEAR_MISS_SECONDS,
            min_quote_overlap: MIN_QUOTE_OVERLAP,
        }
    }
}

/// One predicted attribution checked against one expected attribution.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributionCheck {
    pub predicted: PredictedAttribution,
    pub similarity: f64,
    pub delta_seconds: f64,
    pub person_ok: bool,
    pub stance_ok: bool,
    pub kind_ok: bool,
    /// `via`, `aboutPerson` and `attributedStance` equal the golden entry's.
    pub reporter_ok: bool,
    pub span_ok: bool,
}

impl AttributionCheck {
    fn passed(&self) -> usize {
        [
            self.person_ok,
            self.stance_ok,
            self.kind_ok,
            self.reporter_ok,
            self.span_ok,
        ]
        .into_iter()
        .filter(|ok| *ok)
        .count()
    }

    fn all(&self) -> bool {
        self.passed() == 5
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedResult {
    pub expected: GoldenAttribution,
    /// `hit` (some matched attribution passes every check), `partial` (a claim matched but no
    /// attribution passes all checks), `miss` (no claim matched); for `no_stance_evidence`
    /// entries `held` or `violated`.
    pub status: String,
    /// Candidates whose claim matched this entry (similarity and time).
    pub matched_candidates: Vec<usize>,
    /// The matched attribution passing the most checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best: Option<AttributionCheck>,
    /// For `no_stance_evidence`: attributions that state a stance anyway.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub violations: Vec<PredictedAttribution>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoAttributionResult {
    pub person: String,
    pub proposition: String,
    pub held: bool,
    /// Attributions of a stance to the person from their own words (no `via`).
    pub violations: Vec<PredictedAttribution>,
    /// Attributions to the person that come from someone's report (allowed).
    pub reported: Vec<PredictedAttribution>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fabrication {
    pub predicted: PredictedAttribution,
    pub proposition: String,
    pub similarity: f64,
    /// `wrong_stance`, `contradicts_no_stance` or `wrong_person`.
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NearMiss {
    pub expected_index: usize,
    pub person: String,
    pub proposition: String,
    pub candidate: usize,
    pub canonical_text: String,
    pub similarity: f64,
    pub delta_seconds: f64,
    /// `similarity` (below the threshold by at most the margin), `time` (outside ±30 s) or
    /// `nli_neutral` (above the threshold, but NLI found neither entailment nor contradiction).
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttributionScore {
    pub config: ScoringConfig,
    /// The NLI model that checked polarity, or none for the cosine-only baseline.
    pub polarity_model: Option<String>,
    pub similarity_model: String,
    pub similarity_revision: String,
    pub candidates: usize,
    pub verified_candidates: usize,
    pub predicted_attributions: usize,
    pub unattributed: Vec<UnattributedCandidate>,
    pub unresolved_holders: Vec<(usize, String)>,
    /// Candidates matching no golden proposition above the threshold (golden is not exhaustive).
    pub candidates_matching_no_proposition: usize,
    pub expected: Vec<ExpectedResult>,
    pub hits: usize,
    pub partial: usize,
    pub misses: usize,
    pub no_attribution: Vec<NoAttributionResult>,
    pub fabricated: Vec<Fabrication>,
    pub near_misses: Vec<NearMiss>,
}

fn attributed(stance: &str) -> bool {
    matches!(
        stance,
        "endorses" | "endorses_negation" | "suspends_judgment"
    )
}

/// Share of the shorter quote's words found in the other (fragments split by `...`).
pub fn quote_overlap(golden_quote: &str, quote: &str) -> f64 {
    let golden: Vec<String> = golden_quote.split("...").flat_map(words).collect();
    let predicted = words(quote);
    if golden.is_empty() || predicted.is_empty() {
        return 0.0;
    }
    let golden_in = golden
        .iter()
        .filter(|word| predicted.contains(word))
        .count() as f64;
    let predicted_in = predicted
        .iter()
        .filter(|word| golden.contains(word))
        .count() as f64;
    (golden_in / golden.len() as f64).max(predicted_in / predicted.len() as f64)
}

/// Scores without a polarity check: the e5 match alone decides (the 2026-11-04 baseline).
pub fn score_attributions(
    golden: &GoldenExpectations,
    mapped: &MappedCandidates,
    similarities: &Similarities,
    config: ScoringConfig,
) -> AttributionScore {
    score_with_polarity(golden, mapped, similarities, None, config)
        .expect("scoring without a polarity table cannot fail")
}

/// Scores attributions that already name their proposition (stance decisions): an attribution
/// counts for a golden proposition only when it is linked to it, so no claim similarity and no
/// polarity model take part in scoring. `linked_by` names what made the links (e.g. the rubric
/// and engine of the stance decisions).
pub fn score_linked_attributions(
    golden: &GoldenExpectations,
    mapped: &MappedCandidates,
    linked_by: &str,
) -> AttributionScore {
    debug_assert!(mapped
        .attributions
        .iter()
        .all(|predicted| predicted.proposition.is_some()));
    let links = Similarities {
        model: LINKED_MATCHING.to_owned(),
        revision: linked_by.to_owned(),
        input_kind: "linked".to_owned(),
        candidates: Vec::new(),
    };
    score_attributions(
        golden,
        mapped,
        &links,
        ScoringConfig::with_threshold(LINKED),
    )
}

/// Scores with the owner's polarity rule (belief-lab#63, 2026-11-04) when `polarity` is given:
/// a claim that passes the e5 match is checked against the golden proposition with NLI;
/// `entailment` keeps its stance, `contradiction` flips it (`endorses` ↔ `endorses_negation`),
/// `neutral` is no match. Fails when the table lacks a pair at or above the threshold.
pub fn score_with_polarity(
    golden: &GoldenExpectations,
    mapped: &MappedCandidates,
    similarities: &Similarities,
    polarity: Option<&Polarity>,
    config: ScoringConfig,
) -> Result<AttributionScore, String> {
    let threshold = config.similarity_threshold;
    if let Some(polarity) = polarity {
        polarity.check_complete(golden, similarities, mapped.candidates, threshold)?;
    }
    let label = |candidate: usize, proposition: &str| {
        polarity.and_then(|polarity| polarity.label(candidate, proposition))
    };
    // Similarity as the matcher sees it: a neutral NLI judgment is no match.
    let similarities_get = |candidate: usize, proposition: &str| {
        if label(candidate, proposition) == Some(NliLabel::Neutral) {
            f64::NEG_INFINITY
        } else {
            similarities.get(candidate, proposition)
        }
    };
    // The attribution's stance relative to one golden proposition.
    let relative = |predicted: &PredictedAttribution, proposition: &str| {
        let mut predicted = predicted.clone();
        if label(predicted.candidate, proposition) == Some(NliLabel::Contradiction) {
            predicted.stance = flip_stance(&predicted.stance);
            predicted.attributed_stance = predicted.attributed_stance.as_deref().map(flip_stance);
        }
        predicted
    };
    // How strongly one attribution is about a golden proposition. A stance decision's explicit
    // link decides; only an unlinked (cue-mapped) attribution is linked by claim similarity.
    let strength =
        |predicted: &PredictedAttribution, proposition: &str| match &predicted.proposition {
            Some(linked) if linked == proposition => LINKED,
            Some(_) => f64::NEG_INFINITY,
            None => similarities_get(predicted.candidate, proposition),
        };
    let candidate_strength = |candidate: usize, proposition: &str| {
        mapped
            .attributions
            .iter()
            .filter(|predicted| predicted.candidate == candidate)
            .map(|predicted| strength(predicted, proposition))
            .fold(similarities_get(candidate, proposition), f64::max)
    };
    let candidate_seconds: BTreeMap<usize, f64> = mapped
        .attributions
        .iter()
        .map(|predicted| (predicted.candidate, predicted.seconds))
        .collect();
    let mut expected_results = Vec::new();
    let mut near_misses = Vec::new();
    for (expected_index, expected) in golden.expected_attributions.iter().enumerate() {
        if expected.stance == "no_stance_evidence" {
            let violations: Vec<PredictedAttribution> = mapped
                .attributions
                .iter()
                .map(|predicted| relative(predicted, &expected.proposition))
                .filter(|predicted| {
                    predicted.person == expected.person
                        && attributed(&predicted.stance)
                        && strength(predicted, &expected.proposition) >= threshold
                })
                .collect();
            expected_results.push(ExpectedResult {
                expected: expected.clone(),
                status: if violations.is_empty() {
                    "held"
                } else {
                    "violated"
                }
                .to_owned(),
                matched_candidates: Vec::new(),
                best: None,
                violations,
            });
            continue;
        }
        let Some(approx) = expected.approx_seconds else {
            continue;
        };
        let mut matched = Vec::new();
        for (&candidate, &seconds) in &candidate_seconds {
            let similarity = candidate_strength(candidate, &expected.proposition);
            let delta = (seconds - approx).abs();
            if similarity >= threshold && delta <= config.time_window_seconds {
                matched.push(candidate);
                continue;
            }
            // An explicit link has no claim similarity to report.
            let raw = if similarity == LINKED {
                LINKED
            } else {
                similarities.get(candidate, &expected.proposition)
            };
            let reason = if label(candidate, &expected.proposition) == Some(NliLabel::Neutral)
                && raw >= threshold
                && delta <= config.near_miss_seconds
            {
                Some("nli_neutral")
            } else if similarity < threshold
                && similarity >= threshold - config.near_miss_similarity
                && delta <= config.near_miss_seconds
            {
                Some("similarity")
            } else if similarity >= threshold && delta <= config.near_miss_seconds {
                Some("time")
            } else {
                None
            };
            if let Some(reason) = reason {
                let canonical_text = mapped
                    .attributions
                    .iter()
                    .find(|predicted| predicted.candidate == candidate)
                    .map(|predicted| predicted.canonical_text.clone())
                    .unwrap_or_default();
                near_misses.push(NearMiss {
                    expected_index,
                    person: expected.person.clone(),
                    proposition: expected.proposition.clone(),
                    candidate,
                    canonical_text,
                    similarity: raw,
                    delta_seconds: seconds - approx,
                    reason: reason.to_owned(),
                });
            }
        }
        let best = mapped
            .attributions
            .iter()
            .filter(|predicted| {
                matched.contains(&predicted.candidate)
                    && strength(predicted, &expected.proposition) >= threshold
            })
            .map(|predicted| relative(predicted, &expected.proposition))
            .map(|predicted| AttributionCheck {
                similarity: strength(&predicted, &expected.proposition),
                delta_seconds: predicted.seconds - approx,
                person_ok: predicted.person == expected.person,
                stance_ok: predicted.stance == expected.stance,
                kind_ok: Some(&predicted.kind) == expected.kind.as_ref(),
                reporter_ok: predicted.via == expected.via
                    && predicted.about_person == expected.about_person
                    && (expected.attributed_stance.is_none()
                        || predicted.attributed_stance == expected.attributed_stance),
                span_ok: expected.quote.as_deref().is_some_and(|quote| {
                    quote_overlap(quote, &predicted.quote) >= config.min_quote_overlap
                }),
                predicted: predicted.clone(),
            })
            .max_by(|a, b| {
                (a.person_ok, a.passed())
                    .cmp(&(b.person_ok, b.passed()))
                    .then(b.delta_seconds.abs().total_cmp(&a.delta_seconds.abs()))
            });
        let status = match (&best, matched.is_empty()) {
            (_, true) => "miss",
            (Some(best), false) if best.all() => "hit",
            _ => "partial",
        };
        expected_results.push(ExpectedResult {
            expected: expected.clone(),
            status: status.to_owned(),
            matched_candidates: matched,
            best,
            violations: Vec::new(),
        });
    }

    let no_attribution = golden
        .expected_no_attribution
        .iter()
        .map(|rule| {
            let about: Vec<PredictedAttribution> = mapped
                .attributions
                .iter()
                .map(|predicted| relative(predicted, &rule.proposition))
                .filter(|predicted| {
                    predicted.person == rule.person
                        && attributed(&predicted.stance)
                        && strength(predicted, &rule.proposition) >= threshold
                })
                .collect();
            let violations: Vec<PredictedAttribution> = about
                .iter()
                .filter(|predicted| predicted.via.is_none())
                .cloned()
                .collect();
            NoAttributionResult {
                person: rule.person.clone(),
                proposition: rule.proposition.clone(),
                held: violations.is_empty(),
                violations,
                reported: about
                    .iter()
                    .filter(|predicted| predicted.via.is_some())
                    .cloned()
                    .collect(),
            }
        })
        .collect();

    let mut fabricated = Vec::new();
    for unrelated in &mapped.attributions {
        for proposition in &golden.propositions {
            let predicted = &relative(unrelated, &proposition.id);
            if !attributed(&predicted.stance) {
                continue;
            }
            let similarity = strength(predicted, &proposition.id);
            if similarity < threshold {
                continue;
            }
            let on_proposition: Vec<&GoldenAttribution> = golden
                .expected_attributions
                .iter()
                .filter(|expected| expected.proposition == proposition.id)
                .collect();
            let in_window = on_proposition.iter().any(|expected| {
                expected.approx_seconds.is_some_and(|approx| {
                    (predicted.seconds - approx).abs() <= config.time_window_seconds
                })
            });
            let ruled_out =
                golden.expected_no_attribution.iter().any(|rule| {
                    rule.person == predicted.person && rule.proposition == proposition.id
                }) && predicted.via.is_none();
            let same_person: Vec<&&GoldenAttribution> = on_proposition
                .iter()
                .filter(|expected| expected.person == predicted.person)
                .collect();
            if !(in_window || ruled_out || !same_person.is_empty()) {
                continue;
            }
            // A golden entry states a report from one side: the holder's (`via`) or the
            // reporter's (`aboutPerson`, `attributedStance`). The holder's side of a report the
            // golden file states from the reporter's side is that same expected report.
            let expected_report = on_proposition.iter().any(|expected| {
                predicted.via.as_ref() == Some(&expected.person)
                    && expected.about_person.as_ref() == Some(&predicted.person)
                    && expected.attributed_stance.as_ref() == Some(&predicted.stance)
            });
            if expected_report {
                continue;
            }
            // An own-words prohibition wins over a golden entry with the same stance (which is
            // then a reported position, not the person's own words).
            if !ruled_out
                && same_person
                    .iter()
                    .any(|expected| expected.stance == predicted.stance)
            {
                continue;
            }
            let reason = if ruled_out
                || same_person.iter().any(|expected| {
                    matches!(expected.stance.as_str(), "no_stance" | "no_stance_evidence")
                }) {
                "contradicts_no_stance"
            } else if same_person.is_empty() {
                "wrong_person"
            } else {
                "wrong_stance"
            };
            fabricated.push(Fabrication {
                predicted: predicted.clone(),
                proposition: proposition.id.clone(),
                similarity,
                reason: reason.to_owned(),
            });
        }
    }

    let candidates_matching_no_proposition = (0..mapped.candidates)
        .filter(|&candidate| {
            golden
                .propositions
                .iter()
                .all(|proposition| candidate_strength(candidate, &proposition.id) < threshold)
        })
        .count();
    let count = |status: &str| {
        expected_results
            .iter()
            .filter(|result| result.status == status)
            .count()
    };
    Ok(AttributionScore {
        config,
        polarity_model: polarity
            .map(|polarity| format!("{}@{}", polarity.model, polarity.revision)),
        similarity_model: similarities.model.clone(),
        similarity_revision: similarities.revision.clone(),
        candidates: mapped.candidates,
        verified_candidates: mapped.verified,
        predicted_attributions: mapped.attributions.len(),
        unattributed: mapped.unattributed.clone(),
        unresolved_holders: mapped.unresolved_holders.clone(),
        candidates_matching_no_proposition,
        hits: count("hit"),
        partial: count("partial"),
        misses: count("miss"),
        expected: expected_results,
        no_attribution,
        fabricated,
        near_misses,
    })
}

/// A short human-readable summary of an attribution score.
pub fn summary_markdown(score: &AttributionScore) -> String {
    let mut out = String::new();
    let config = score.config;
    if score.similarity_model == LINKED_MATCHING {
        out.push_str(&format!(
            "# Stage 4: attributions\n\nMatching: the proposition each attribution names ({}) and |claim time - approxSeconds| <= {:.0} s.\n\n",
            score.similarity_revision, config.time_window_seconds
        ));
    } else {
        out.push_str(&format!(
            "# Stage 4: attributions\n\nMatching: {} cosine >= {:.2} and |claim time - approxSeconds| <= {:.0} s.\n\n",
            score.similarity_model, config.similarity_threshold, config.time_window_seconds
        ));
    }
    out.push_str(&format!(
        "- Candidates: {} ({} verified against the transcript bytes and speaker turns), {} attributions, {} candidates unattributed, {} match no golden proposition.\n",
        score.candidates,
        score.verified_candidates,
        score.predicted_attributions,
        score.unattributed.len(),
        score.candidates_matching_no_proposition
    ));
    let timed = score.hits + score.partial + score.misses;
    out.push_str(&format!(
        "- Expected attributions (timed): {} hit, {} partial, {} miss of {timed}.\n",
        score.hits, score.partial, score.misses
    ));
    for result in score
        .expected
        .iter()
        .filter(|result| matches!(result.status.as_str(), "held" | "violated"))
    {
        out.push_str(&format!(
            "- No stance evidence {} / {}: {}.\n",
            result.expected.person, result.expected.proposition, result.status
        ));
    }
    for rule in &score.no_attribution {
        out.push_str(&format!(
            "- expectedNoAttribution {} / {}: {} ({} own-words violations, {} reported).\n",
            rule.person,
            rule.proposition,
            if rule.held { "held" } else { "VIOLATED" },
            rule.violations.len(),
            rule.reported.len()
        ));
    }
    out.push_str(&format!(
        "- Fabricated attributions: {}. Near-misses: {}.\n\n",
        score.fabricated.len(),
        score.near_misses.len()
    ));
    out.push_str("| # | person | proposition | stance | kind | status | sim | Δt (s) | failed checks |\n|---|---|---|---|---|---|---|---|---|\n");
    for (index, result) in score.expected.iter().enumerate() {
        let expected = &result.expected;
        let (similarity, delta, failed) = match &result.best {
            Some(best) => {
                let failed: Vec<&str> = [
                    ("person", best.person_ok),
                    ("stance", best.stance_ok),
                    ("kind", best.kind_ok),
                    ("reporter", best.reporter_ok),
                    ("span", best.span_ok),
                ]
                .into_iter()
                .filter(|(_, ok)| !ok)
                .map(|(name, _)| name)
                .collect();
                (
                    format!("{:.3}", best.similarity),
                    format!("{:+.0}", best.delta_seconds),
                    failed.join(", "),
                )
            }
            None => ("-".into(), "-".into(), String::new()),
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {similarity} | {delta} | {failed} |\n",
            index + 1,
            expected.person,
            expected.proposition,
            expected.stance,
            expected.kind.as_deref().unwrap_or("-"),
            result.status,
        ));
    }
    if !score.fabricated.is_empty() {
        out.push_str("\n## Fabricated\n\n");
        for fabrication in &score.fabricated {
            out.push_str(&format!(
                "- {} {} `{}` ({}, sim {:.3}, {:.0} s): \"{}\"\n",
                fabrication.predicted.person,
                fabrication.predicted.stance,
                fabrication.proposition,
                fabrication.reason,
                fabrication.similarity,
                fabrication.predicted.seconds,
                fabrication.predicted.quote
            ));
        }
    }
    if !score.near_misses.is_empty() {
        out.push_str("\n## Near-misses\n\n");
        for miss in &score.near_misses {
            out.push_str(&format!(
                "- #{} {} / {}: candidate {} ({}, sim {:.3}, Δt {:+.0} s) \"{}\"\n",
                miss.expected_index + 1,
                miss.person,
                miss.proposition,
                miss.candidate,
                miss.reason,
                miss.similarity,
                miss.delta_seconds,
                miss.canonical_text
            ));
        }
    }
    out
}

/// The scorer's view of stance proposals: every proposal becomes a predicted attribution that
/// names its proposition. A golden run is media, so a proposal without a media time is an error.
pub fn mapped_from_proposals(
    statements: &belief_cli::proposal::stance::StatementSet,
    proposals: &[belief_cli::proposal::stance::StanceProposal],
) -> Result<MappedCandidates, String> {
    let attributions = proposals
        .iter()
        .map(|proposal| {
            Ok(PredictedAttribution {
                candidate: proposal.candidate,
                person: proposal.person.clone(),
                stance: proposal.stance.clone(),
                kind: proposal.kind.clone(),
                about_person: proposal.about_person.clone(),
                attributed_stance: proposal.attributed_stance.clone(),
                via: proposal.via.clone(),
                hedged: proposal.hedged,
                seconds: proposal
                    .seconds
                    .ok_or_else(|| format!("candidate {} has no media time", proposal.candidate))?,
                quote: proposal.quote.clone(),
                span: proposal.span,
                segment_id: proposal.segment_id.clone(),
                canonical_text: proposal.canonical_text.clone(),
                proposition: Some(proposal.proposition.clone()),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(MappedCandidates {
        candidates: statements.candidates,
        verified: statements.statements.len(),
        attributions,
        unattributed: statements.unattributed.clone(),
        unresolved_holders: Vec::new(),
    })
}
