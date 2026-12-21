//! Model-suggested relationships between propositions (#37, Decision 1.4.33). A native host asks
//! a semantic decision engine about every pair of current propositions that no relationship joins
//! yet, and appends the suggestions as one revision. Each suggestion keeps its receipt, starts as
//! `suggested` and is reviewed like any other relationship. Nothing is merged, attributed or
//! accepted automatically.
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use belief_core::{EvidenceId, EvidencePurpose, InferenceClass};
use semantic_decision::{
    DecisionEvidenceUse, DecisionOption, DecisionRequest, SemanticDecisionEngine,
};
use serde::Serialize;
use serde_json::{json, Value};

use crate::attribution::{ModelReceipt, RELATIONSHIP_OPTIONS, RELATIONSHIP_QUESTION};
use crate::project::load_project;

/// A selected option scored below this is not suggested. Option scores are conditional option
/// probabilities, so this only filters noise; it is not a confidence threshold.
pub const DEFAULT_MIN_SCORE: f64 = 0.5;

pub struct SuggestOptions {
    pub policy: BTreeMap<String, String>,
    pub min_score: f64,
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct PairOutcome {
    pub proposition_a: String,
    pub proposition_b: String,
    /// `suggested`, `no_relationship`, `below_min_score` or `skipped`.
    pub outcome: &'static str,
    pub detail: String,
    pub relationship_id: Option<String>,
}

pub struct SuggestOutcome {
    /// The project with one appended revision, or unchanged when nothing was suggested.
    pub project: Value,
    pub pairs: Vec<PairOutcome>,
}

fn invalid(message: impl Into<String>) -> Box<dyn Error> {
    message.into().into()
}

/// `resolve` runs once, only when the first pair passes policy, so a fully skipped run never
/// prepares a model.
pub fn suggest_relationships(
    project_json: &str,
    options: &SuggestOptions,
    resolve: impl FnOnce() -> Result<Box<dyn SemanticDecisionEngine>, Box<dyn Error>>,
) -> Result<SuggestOutcome, Box<dyn Error>> {
    if options.reason.trim().is_empty() {
        return Err(invalid("a revision reason must not be empty"));
    }
    if !(0.0..=1.0).contains(&options.min_score) {
        return Err(invalid("the minimum score must be between 0 and 1"));
    }
    let loaded = load_project(project_json, &options.policy)?;
    let annotations = loaded
        .project
        .annotations
        .clone()
        .filter(|value| value["schemaVersion"] == 3)
        .ok_or_else(|| {
            invalid(
                "relationship suggestions need a version-3 investigation with several propositions",
            )
        })?;
    let revisions = annotations["revisions"]
        .as_array()
        .ok_or_else(|| invalid("annotations have no revisions"))?;
    let current = revisions
        .last()
        .ok_or_else(|| invalid("annotations have no revisions"))?["document"]
        .clone();
    let list = |name: &str| current[name].as_array().cloned().unwrap_or_default();
    let text = |value: &Value, field: &str| value[field].as_str().unwrap_or_default().to_owned();

    let propositions = list("propositions");
    let linked = list("relationships")
        .iter()
        .map(|link| {
            BTreeSet::from([
                text(link, "fromPropositionId"),
                text(link, "toPropositionId"),
            ])
        })
        .collect::<BTreeSet<_>>();
    let mut used_ids = revisions
        .iter()
        .flat_map(|revision| {
            revision["document"]["relationships"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .map(|link| text(&link, "id"))
        .collect::<BTreeSet<_>>();
    let evidence_of = |proposition: &str| {
        list("observations")
            .iter()
            .filter(|observation| observation["propositionId"] == proposition)
            .map(|observation| text(observation, "evidenceId"))
            .collect::<Vec<_>>()
    };
    let decision_options = RELATIONSHIP_OPTIONS
        .iter()
        .map(|(id, description)| DecisionOption::new(*id, *description))
        .collect::<Result<Vec<_>, _>>()?;

    let mut engine = None;
    let mut resolve = Some(resolve);
    let mut pairs = Vec::new();
    let mut suggested = Vec::new();
    for (index, a) in propositions.iter().enumerate() {
        for b in &propositions[index + 1..] {
            let (a_id, b_id) = (text(a, "id"), text(b, "id"));
            let mut outcome = PairOutcome {
                proposition_a: a_id.clone(),
                proposition_b: b_id.clone(),
                outcome: "skipped",
                detail: String::new(),
                relationship_id: None,
            };
            if linked.contains(&BTreeSet::from([a_id.clone(), b_id.clone()])) {
                outcome.detail = "a relationship already joins this pair".into();
                pairs.push(outcome);
                continue;
            }
            let evidence_ids = evidence_of(&a_id)
                .into_iter()
                .chain(evidence_of(&b_id))
                .collect::<BTreeSet<_>>();
            if evidence_ids.is_empty() {
                outcome.detail =
                    "neither proposition has a current observation to ground it".into();
                pairs.push(outcome);
                continue;
            }
            let uses = evidence_ids
                .iter()
                .map(|id| {
                    let stored = loaded
                        .store
                        .evidence(&EvidenceId::new(id.clone())?)
                        .ok_or_else(|| invalid(format!("unknown imported evidence {id}")))?;
                    Ok(DecisionEvidenceUse::new(
                        stored.value.clone(),
                        EvidencePurpose::DirectSupport,
                    ))
                })
                .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
            let request = DecisionRequest::new(
                format!(
                    "relationship:{a_id}:{b_id}:revision-{}",
                    revisions.len() + 1
                ),
                json!({
                    "proposition_a": {"text": a["text"], "scope": a["scope"]},
                    "proposition_b": {"text": b["text"], "scope": b["scope"]},
                }),
                RELATIONSHIP_QUESTION,
                decision_options.clone(),
                InferenceClass::Descriptive,
                uses,
            )?;
            let authorized = match request.authorize(&loaded.policy) {
                Ok(authorized) => authorized,
                Err(denied) => {
                    outcome.detail = format!("policy denied the decision: {denied}");
                    pairs.push(outcome);
                    continue;
                }
            };
            if engine.is_none() {
                let resolve = resolve
                    .take()
                    .ok_or_else(|| invalid("engine resolved twice"))?;
                engine = Some(resolve()?);
            }
            let decided = engine
                .as_ref()
                .ok_or_else(|| invalid("no decision engine"))?
                .decide(&authorized)
                .map_err(|error| {
                    invalid(format!("decision for {a_id} / {b_id} failed: {error}"))
                })?;
            let receipt = ModelReceipt {
                request_id: decided.request_id().to_owned(),
                proposition_a: a_id.clone(),
                proposition_b: b_id.clone(),
                provider: decided.provider().to_owned(),
                provider_revision: decided.provider_revision().to_owned(),
                model: decided.model().to_owned(),
                model_revision: decided.model_revision().to_owned(),
                runtime: decided.runtime().to_owned(),
                prompt_sha256: decided.prompt_sha256().to_owned(),
                readout: decided.readout().to_owned(),
                policy_profile: loaded.policy.profile().as_str().to_owned(),
                evidence_ids: evidence_ids.into_iter().collect(),
                scores: decided.scores().clone(),
                selected_option: decided.selected_option().to_owned(),
            };
            let score = receipt.scores[&receipt.selected_option];
            outcome.detail = format!("{} ({score:.3})", receipt.selected_option);
            let Some((kind, from, to)) = receipt.relationship() else {
                outcome.outcome = "no_relationship";
                pairs.push(outcome);
                continue;
            };
            if score < options.min_score {
                outcome.outcome = "below_min_score";
                pairs.push(outcome);
                continue;
            }
            let mut next = 1;
            while used_ids.contains(&format!("link-{next}")) {
                next += 1;
            }
            let id = format!("link-{next}");
            used_ids.insert(id.clone());
            suggested.push(json!({
                "id": id,
                "kind": kind,
                "fromPropositionId": from,
                "toPropositionId": to,
                "context": format!(
                    "A ({a_id}) as scoped: {}. B ({b_id}) as scoped: {}.",
                    text(a, "scope"),
                    text(b, "scope")
                ),
                "reasoning": format!(
                    "{} {} selected {} with conditional option probability {score:.3} for: {RELATIONSHIP_QUESTION} Not reviewed; the score is not a confidence in the relationship.",
                    receipt.provider, receipt.model, receipt.selected_option
                ),
                "suggestedBy": "model",
                "review": {"status": "suggested"},
                "receipt": receipt_json(&receipt),
            }));
            outcome.outcome = "suggested";
            outcome.relationship_id = Some(id);
            pairs.push(outcome);
        }
    }

    let mut project = serde_json::to_value(&loaded.project)?;
    if !suggested.is_empty() {
        let mut document = current.clone();
        let mut links = list("relationships");
        links.extend(suggested);
        document["relationships"] = Value::Array(links);
        project["annotations"]["revisions"]
            .as_array_mut()
            .ok_or_else(|| invalid("annotations have no revisions"))?
            .push(json!({"reason": options.reason, "document": document}));
        // The written project must replay under the same rules as any imported one.
        load_project(&project.to_string(), &options.policy)?;
    }
    Ok(SuggestOutcome { project, pairs })
}

fn receipt_json(receipt: &ModelReceipt) -> Value {
    json!({
        "requestId": receipt.request_id,
        "propositionA": receipt.proposition_a,
        "propositionB": receipt.proposition_b,
        "provider": receipt.provider,
        "providerRevision": receipt.provider_revision,
        "model": receipt.model,
        "modelRevision": receipt.model_revision,
        "runtime": receipt.runtime,
        "promptSha256": receipt.prompt_sha256,
        "readout": receipt.readout,
        "policyProfile": receipt.policy_profile,
        "evidenceIds": receipt.evidence_ids,
        "scores": receipt.scores,
        "selectedOption": receipt.selected_option,
    })
}
