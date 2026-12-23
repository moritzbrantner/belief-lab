//! Producer claim candidates (proposition-api) verified against a [`SourceDocument`], and the
//! attributions proposed from them. A candidate whose quote is not the document's bytes, or
//! whose speaker is not its turn's speaker, never yields an attribution.
use super::document::SourceDocument;
use serde::{Deserialize, Serialize};

/// A source-local person of the investigation (a speaker, an author or someone they name).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePerson {
    pub id: String,
    pub display_name: String,
}

/// Lower-cased words of a text, without punctuation.
pub fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace('’', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateEvidence {
    pub quote: String,
    pub start: usize,
    pub end: usize,
    #[serde(default)]
    pub segment_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateReportingLayer {
    pub holder: String,
    pub cue: String,
    pub cue_span: ByteSpan,
}

/// The fields of a proposition-api candidate this scoring reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub canonical_text: String,
    #[serde(default)]
    pub evidence: Option<CandidateEvidence>,
    #[serde(default)]
    pub speaker: Option<String>,
    #[serde(default)]
    pub reporting: Vec<CandidateReportingLayer>,
    #[serde(default)]
    pub stance_cue: Option<String>,
    #[serde(default)]
    pub needs_refinement: Vec<String>,
}

/// One attribution derived from one candidate, shaped like a golden `expectedAttributions` entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictedAttribution {
    pub candidate: usize,
    pub person: String,
    pub stance: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about_person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributed_stance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// The draft marked the holder's stance as hedged (mapped to `no_stance`, never suspension).
    pub hedged: bool,
    pub seconds: f64,
    pub quote: String,
    pub span: ByteSpan,
    pub segment_id: String,
    pub canonical_text: String,
    /// The scoped proposition this attribution is about, when a stance decision linked it.
    /// Absent for a cue-mapped attribution, which a scorer links by claim similarity instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposition: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnattributedCandidate {
    pub candidate: usize,
    pub canonical_text: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MappedCandidates {
    pub candidates: usize,
    /// Candidates whose quote equals the transcript bytes and whose speaker equals its turn's.
    pub verified: usize,
    pub attributions: Vec<PredictedAttribution>,
    pub unattributed: Vec<UnattributedCandidate>,
    /// Reporting holders that name no golden person (e.g. "Sartre"), with their candidates.
    pub unresolved_holders: Vec<(usize, String)>,
}

/// Owner stance map (belief-lab#63, 2026-11-04) for the speaker or the innermost holder:
/// returns the stance and the `hedged` flag.
pub fn stance_from_cue(cue: &str) -> Option<(&'static str, bool)> {
    match cue {
        "asserted" => Some(("endorses", false)),
        "negated" => Some(("endorses_negation", false)),
        "questioned" => Some(("no_stance", false)),
        "hedged" => Some(("no_stance", true)),
        // Only supposed (proposition-api draft-v3, owner decision 2026-11-04): no stance.
        "conditional" => Some(("no_stance", false)),
        _ => None,
    }
}

const SELF_REFERENCES: [&str; 6] = ["i", "me", "myself", "we", "speaker", "the speaker"];

/// Resolves a free-text reporting holder to a golden person: first-person references are the
/// speaker; otherwise exactly one person whose id or display-name word (3+ letters, not shared
/// with another person) appears in the holder. Anything else stays unresolved.
pub fn resolve_holder(holder: &str, speaker: &str, people: &[SourcePerson]) -> Option<String> {
    let lowered = holder.trim().to_lowercase();
    if SELF_REFERENCES.contains(&lowered.as_str()) {
        return Some(speaker.to_owned());
    }
    let holder_words: Vec<String> = words(holder)
        .into_iter()
        .map(|word| word.trim_end_matches("'s").to_owned())
        .collect();
    let names: Vec<(String, Vec<String>)> = people
        .iter()
        .map(|person| {
            let mut tokens = words(&person.display_name);
            tokens.push(person.id.to_lowercase());
            tokens.retain(|token| token.chars().count() >= 3);
            (person.id.clone(), tokens)
        })
        .collect();
    let shared = |token: &str| {
        names
            .iter()
            .filter(|(_, tokens)| tokens.iter().any(|candidate| candidate == token))
            .count()
            > 1
    };
    let mut hits: Vec<&String> = names
        .iter()
        .filter(|(_, tokens)| {
            tokens
                .iter()
                .any(|token| !shared(token) && holder_words.iter().any(|word| word == token))
        })
        .map(|(id, _)| id)
        .collect();
    hits.dedup();
    match hits.as_slice() {
        [one] => Some((*one).clone()),
        _ => None,
    }
}

/// Verifies every candidate against the document and maps it to attributions.
///
/// * Empty reporting (after dropping outer layers whose holder is the speaker): the speaker gets
///   the mapped stance as an `explicit_endorsement`.
/// * Reporting layers: every outer reporter that is a golden person (the speaker, then the outer
///   holders) gets `no_stance` / `reported_position` with `aboutPerson` = innermost holder,
///   `attributedStance` = the mapped stance and `via` = the reporter directly outside it (none for
///   the speaker); the innermost holder, when it is a golden person, gets
///   the mapped stance as a `reported_position` `via` the reporter directly outside it.
///
/// A candidate whose quote is not the exact transcript bytes, or whose speaker is not its turn's,
/// yields no attribution.
pub fn map_candidates(
    document: &SourceDocument,
    people: &[SourcePerson],
    candidates: &[Candidate],
) -> MappedCandidates {
    let mut mapped = MappedCandidates {
        candidates: candidates.len(),
        verified: 0,
        attributions: Vec::new(),
        unattributed: Vec::new(),
        unresolved_holders: Vec::new(),
    };
    for (index, candidate) in candidates.iter().enumerate() {
        let reject = |reason: &str| UnattributedCandidate {
            candidate: index,
            canonical_text: candidate.canonical_text.clone(),
            reason: reason.to_owned(),
        };
        let Some(evidence) = &candidate.evidence else {
            mapped.unattributed.push(reject("no_evidence"));
            continue;
        };
        if evidence.start >= evidence.end || evidence.quote.trim().is_empty() {
            mapped.unattributed.push(reject("empty_evidence"));
            continue;
        }
        if document.text.get(evidence.start..evidence.end) != Some(evidence.quote.as_str()) {
            mapped
                .unattributed
                .push(reject("quote_not_transcript_bytes"));
            continue;
        }
        let segment = document.segment_containing(evidence.start, evidence.end);
        let verified = segment.is_some_and(|segment| {
            evidence.segment_id.as_deref() == Some(segment.id.as_str())
                && segment.speaker.is_some()
                && segment.speaker == candidate.speaker
        });
        let (Some(segment), Some(speaker), true) = (segment, &candidate.speaker, verified) else {
            mapped
                .unattributed
                .push(reject("speaker_or_segment_mismatch"));
            continue;
        };
        mapped.verified += 1;
        let Some((stance, hedged)) = candidate.stance_cue.as_deref().and_then(stance_from_cue)
        else {
            mapped.unattributed.push(reject("unknown_stance_cue"));
            continue;
        };
        let Some(seconds) = document.seconds_at(evidence.start) else {
            mapped.unattributed.push(reject("no_timing"));
            continue;
        };
        let base = PredictedAttribution {
            candidate: index,
            person: speaker.clone(),
            stance: stance.to_owned(),
            kind: "explicit_endorsement".to_owned(),
            about_person: None,
            attributed_stance: None,
            via: None,
            hedged,
            seconds,
            quote: evidence.quote.clone(),
            span: ByteSpan {
                start: evidence.start,
                end: evidence.end,
            },
            segment_id: segment.id.clone(),
            canonical_text: candidate.canonical_text.clone(),
            proposition: None,
        };

        let holders: Vec<(String, Option<String>)> = candidate
            .reporting
            .iter()
            .map(|layer| {
                (
                    layer.holder.clone(),
                    resolve_holder(&layer.holder, speaker, people),
                )
            })
            .collect();
        let chain: Vec<&(String, Option<String>)> = holders
            .iter()
            .skip_while(|(_, person)| person.as_deref() == Some(speaker.as_str()))
            .collect();
        for (holder, person) in &chain {
            if person.is_none() {
                mapped.unresolved_holders.push((index, holder.clone()));
            }
        }
        let Some(((innermost_raw, innermost), outer)) = chain.split_last() else {
            mapped.attributions.push(base);
            continue;
        };
        let innermost_label = innermost
            .clone()
            .unwrap_or_else(|| format!("unresolved:{innermost_raw}"));
        let mut reporters: Vec<Option<String>> = vec![Some(speaker.clone())];
        reporters.extend(outer.iter().map(|(_, person)| person.clone()));
        for (position, reporter) in reporters.iter().enumerate() {
            let Some(reporter) = reporter else { continue };
            if Some(reporter) == innermost.as_ref() {
                continue;
            }
            // Each intermediate reporter keeps the link to the reporter directly outside it, so
            // the exported evidence chain stays connected (narrator → Copleston → Russell).
            let via = position
                .checked_sub(1)
                .and_then(|outer| reporters[outer].clone());
            mapped.attributions.push(PredictedAttribution {
                person: reporter.clone(),
                stance: "no_stance".to_owned(),
                kind: "reported_position".to_owned(),
                about_person: Some(innermost_label.clone()),
                attributed_stance: Some(stance.to_owned()),
                via,
                ..base.clone()
            });
        }
        if let Some(holder) = innermost {
            mapped.attributions.push(PredictedAttribution {
                person: holder.clone(),
                kind: "reported_position".to_owned(),
                via: reporters.last().cloned().flatten(),
                ..base
            });
        }
    }
    mapped
}
