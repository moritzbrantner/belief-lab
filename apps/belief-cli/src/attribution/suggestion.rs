//! Model-suggested relationships (Decision 1.4.33): the receipt a semantic decision engine leaves
//! on a suggestion. A suggestion is only a reviewable proposal; its option scores are conditional
//! option probabilities and never become `confidenceRelation`.
use super::*;

/// The question a semantic decision engine answers about two propositions A and B.
pub const RELATIONSHIP_QUESTION: &str =
    "Read each proposition within its stated scope. How is proposition A related to proposition B?";

/// Answer options in their fixed order. The first highest-scored option is the selected one.
pub const RELATIONSHIP_OPTIONS: [(&str, &str); 5] = [
    (
        "equivalence",
        "A and B state substantially the same claim under compatible definitions, time, population and conditions.",
    ),
    (
        "a_implies_b",
        "If A holds as scoped, B must also hold; B alone does not establish A.",
    ),
    (
        "b_implies_a",
        "If B holds as scoped, A must also hold; A alone does not establish B.",
    ),
    (
        "partial_overlap",
        "A and B share subject matter, conditions or components, but neither is equivalent to nor implies the other.",
    ),
    (
        "unrelated",
        "A and B are not meaningfully related, or their wording is insufficient to tell.",
    ),
];

/// Provenance of a model-suggested relationship.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all(deserialize = "camelCase"), deny_unknown_fields)]
pub struct ModelReceipt {
    pub request_id: String,
    /// The proposition asked about as A.
    pub proposition_a: String,
    /// The proposition asked about as B.
    pub proposition_b: String,
    /// `semif`, or `fixture` for explicitly simulated scores.
    pub provider: String,
    pub provider_revision: String,
    pub model: String,
    pub model_revision: String,
    pub runtime: String,
    pub prompt_sha256: String,
    pub readout: String,
    /// The policy profile that authorized the evidence references.
    pub policy_profile: String,
    /// Imported evidence grounding the two propositions.
    pub evidence_ids: Vec<String>,
    pub scores: BTreeMap<String, f64>,
    pub selected_option: String,
}

/// What a relationship claims, as far as a receipt can vouch for it.
pub(super) struct Claimed<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub has_confidence: bool,
}

impl ModelReceipt {
    /// The relationship the selected option describes as (kind, from, to), or none for `unrelated`.
    pub fn relationship(&self) -> Option<(&'static str, &str, &str)> {
        let (a, b) = (self.proposition_a.as_str(), self.proposition_b.as_str());
        match self.selected_option.as_str() {
            "equivalence" => Some(("equivalence", a, b)),
            "a_implies_b" => Some(("implication", a, b)),
            "b_implies_a" => Some(("implication", b, a)),
            "partial_overlap" => Some(("partial_overlap", a, b)),
            _ => None,
        }
    }

    pub(super) fn validate(
        &self,
        link: &Claimed<'_>,
        store: &InMemoryBeliefStore,
    ) -> Result<(), Box<dyn Error>> {
        for (name, value) in [
            ("receipt.requestId", &self.request_id),
            ("receipt.providerRevision", &self.provider_revision),
            ("receipt.model", &self.model),
            ("receipt.modelRevision", &self.model_revision),
            ("receipt.runtime", &self.runtime),
            ("receipt.promptSha256", &self.prompt_sha256),
            ("receipt.readout", &self.readout),
            ("receipt.policyProfile", &self.policy_profile),
        ] {
            required(name, value)?;
        }
        if !matches!(self.provider.as_str(), "semif" | "fixture") {
            return Err(invalid("receipt.provider must be semif or fixture"));
        }
        let options = RELATIONSHIP_OPTIONS.map(|(id, _)| id);
        if self.scores.len() != options.len()
            || options.iter().any(|id| !self.scores.contains_key(*id))
            || self
                .scores
                .values()
                .any(|score| !score.is_finite() || !(0.0..=1.0).contains(score))
            || (self.scores.values().sum::<f64>() - 1.0).abs() > 1e-6
        {
            return Err(invalid(
                "receipt.scores must be normalized probabilities for exactly the relationship options",
            ));
        }
        let best = options.iter().fold(options[0], |best, id| {
            if self.scores[*id] > self.scores[best] {
                id
            } else {
                best
            }
        });
        if self.selected_option != best {
            return Err(invalid(
                "receipt.selectedOption must be the first highest-scored option",
            ));
        }
        let Some((kind, from, to)) = self.relationship() else {
            return Err(invalid(
                "a receipt that selected no relationship cannot suggest one",
            ));
        };
        let same_pair = if kind == "implication" {
            (link.from, link.to) == (from, to)
        } else {
            BTreeSet::from([from, to]) == BTreeSet::from([link.from, link.to])
        };
        if link.kind != kind || !same_pair {
            return Err(invalid(format!(
                "relationship {} does not match its receipt's selected option",
                link.id
            )));
        }
        if link.has_confidence {
            return Err(invalid(
                "a model suggestion carries no confidenceRelation; option scores are not confidence",
            ));
        }
        if self.evidence_ids.is_empty() {
            return Err(invalid("receipt.evidenceIds must not be empty"));
        }
        for id in &self.evidence_ids {
            if store.evidence(&EvidenceId::new(id.clone())?).is_none() {
                return Err(invalid(format!(
                    "receipt cites unknown imported evidence {id}"
                )));
            }
        }
        Ok(())
    }
}
