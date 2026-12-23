//! Reviewable context distinctions (Decision 1.3.4; owner answers on #37, 2026-10-22).
//!
//! An investigator flags that apparent disagreement about P may involve different times,
//! populations, locations, conditions or meanings of a term. While suggested, P keeps its
//! comparison and any conflict. Accepting adds the proposed scoped propositions and moves each
//! assigned observation of P onto one of them as a correction (new id plus `supersedes`), so P's
//! history keeps the originals and P's affected assessments go stale.
use super::investigation::{InvestigationRevision, Review, Snapshot};
use super::*;

const DIMENSIONS: [&str; 5] = [
    "time",
    "population",
    "location",
    "condition",
    "term_meaning",
];
const MAX_DISTINCTIONS: usize = 200;

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ContextDistinctionInput {
    id: String,
    /// The proposition whose apparent disagreement may be a context mismatch.
    proposition_id: String,
    /// `time`, `population`, `location`, `condition` or `term_meaning`.
    dimension: String,
    /// Observations of P whose passages support the mismatch interpretation.
    supporting_observation_ids: Vec<String>,
    reasoning: String,
    #[serde(default)]
    confidence_distinction: Option<AssessedScore>,
    /// The proposed separately scoped propositions and which observations of P belong to each.
    scopes: Vec<ScopeInput>,
    suggested_by: String,
    review: Review,
    /// The earlier distinction this one corrects.
    #[serde(default)]
    supersedes: Option<String>,
}

#[derive(Debug, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScopeInput {
    proposition: ScopedProposition,
    #[serde(default)]
    observation_ids: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ContextDistinctionReport {
    pub id: String,
    pub proposition_id: String,
    pub dimension: String,
    pub supporting_observation_ids: Vec<String>,
    pub reasoning: String,
    pub confidence_distinction: Option<AssessedScore>,
    pub scopes: Vec<ScopeReport>,
    pub suggested_by: String,
    /// `suggested`, `accepted` or `rejected`.
    pub review_status: String,
    pub review_note: Option<String>,
    pub supersedes: Option<String>,
    /// The revision whose acceptance added the scoped propositions.
    pub accepted_in_revision: Option<usize>,
    /// Moved observation id -> the original observation of P it replaces.
    pub moved_observations: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ScopeReport {
    pub proposition: ScopedProposition,
    pub observation_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ContextSnapshot {
    pub revision: usize,
    pub reason: String,
    pub context_distinctions: Vec<ContextDistinctionReport>,
}

pub(super) struct ContextReview {
    pub(super) snapshots: Vec<ContextSnapshot>,
    /// Per revision: observation moves authorized by a distinction accepted in that revision.
    pub(super) moves: Vec<BTreeMap<String, String>>,
}

pub(super) fn review(revisions: &[InvestigationRevision]) -> Result<ContextReview, Box<dyn Error>> {
    let mut seen = BTreeMap::<String, ContextDistinctionInput>::new();
    let mut accepted = BTreeMap::<String, (usize, BTreeMap<String, String>)>::new();
    let mut previous: Option<&InvestigationRevision> = None;
    let mut previous_ids = BTreeSet::<String>::new();
    let mut snapshots = Vec::new();
    let mut all_moves = Vec::new();
    for (index, revision) in revisions.iter().enumerate() {
        let snapshot = &revision.document;
        if snapshot.context_distinctions.len() > MAX_DISTINCTIONS {
            return Err(invalid("too many context distinctions"));
        }
        let mut current = BTreeSet::new();
        let mut moves = BTreeMap::new();
        let mut reports = Vec::new();
        for item in &snapshot.context_distinctions {
            required("contextDistinction.id", &item.id)?;
            required("contextDistinction.reasoning", &item.reasoning)?;
            if !current.insert(item.id.clone()) {
                return Err(invalid(format!(
                    "duplicate context distinction {}",
                    item.id
                )));
            }
            if !DIMENSIONS.contains(&item.dimension.as_str()) {
                return Err(invalid(format!(
                    "unsupported context dimension {}; use time, population, location, condition or term_meaning",
                    item.dimension
                )));
            }
            if !matches!(item.suggested_by.as_str(), "analyst" | "scripted_example") {
                return Err(invalid(
                    "suggestedBy must be analyst or scripted_example; model suggestions need their own receipts",
                ));
            }
            if !matches!(
                item.review.status.as_str(),
                "suggested" | "accepted" | "rejected"
            ) {
                return Err(invalid(
                    "review.status must be suggested, accepted or rejected",
                ));
            }
            if let Some(score) = &item.confidence_distinction {
                ObservationConfidence::new(score.value)?;
                score.validate()?;
            }
            let earlier = seen.get(&item.id);
            match earlier {
                Some(earlier) => {
                    // Reviewing may change only the review; a changed claim is a correction.
                    let mut same = item.clone();
                    same.review = earlier.review.clone();
                    if &same != earlier {
                        return Err(invalid(
                            "corrected context distinctions require a new id; prior records are immutable",
                        ));
                    }
                    if earlier.review.status == "accepted" && item.review != earlier.review {
                        return Err(invalid(
                            "an accepted context distinction is final; correct the scoped propositions instead",
                        ));
                    }
                }
                None if item.review.status == "accepted" => {
                    return Err(invalid(
                        "a context distinction must be suggested in an earlier revision before it is accepted",
                    ))
                }
                None => validate_suggestion(item, snapshot)?,
            }
            if let (None, Some(old)) = (earlier, &item.supersedes) {
                if old == &item.id
                    || !previous_ids.contains(old)
                    || snapshot
                        .context_distinctions
                        .iter()
                        .any(|other| &other.id == old)
                {
                    return Err(invalid(
                        "a context distinction correction must replace one from the previous revision",
                    ));
                }
                if seen
                    .get(old)
                    .is_some_and(|replaced| replaced.review.status == "accepted")
                {
                    return Err(invalid(
                        "an accepted context distinction is final; correct the scoped propositions instead",
                    ));
                }
            }
            let newly_accepted = item.review.status == "accepted"
                && earlier.is_none_or(|earlier| earlier.review.status != "accepted");
            if let (true, Some(before)) = (newly_accepted, previous) {
                let moved = accept(item, before, revision)?;
                for (new, old) in &moved {
                    if moves.insert(new.clone(), old.clone()).is_some() {
                        return Err(invalid(
                            "an observation can move to only one scoped proposition",
                        ));
                    }
                }
                accepted.insert(item.id.clone(), (index + 1, moved));
            }
            let (accepted_in_revision, moved_observations) = accepted
                .get(&item.id)
                .map(|(revision, moved)| (Some(*revision), moved.clone()))
                .unwrap_or_default();
            reports.push(ContextDistinctionReport {
                id: item.id.clone(),
                proposition_id: item.proposition_id.clone(),
                dimension: item.dimension.clone(),
                supporting_observation_ids: item.supporting_observation_ids.clone(),
                reasoning: item.reasoning.clone(),
                confidence_distinction: item.confidence_distinction.clone(),
                scopes: item
                    .scopes
                    .iter()
                    .map(|scope| ScopeReport {
                        proposition: scope.proposition.clone(),
                        observation_ids: scope.observation_ids.clone(),
                    })
                    .collect(),
                suggested_by: item.suggested_by.clone(),
                review_status: item.review.status.clone(),
                review_note: item.review.note.clone(),
                supersedes: item.supersedes.clone(),
                accepted_in_revision,
                moved_observations,
            });
        }
        for old in &previous_ids {
            let replaced = snapshot
                .context_distinctions
                .iter()
                .any(|item| item.supersedes.as_ref() == Some(old));
            if !current.contains(old) && !replaced {
                return Err(invalid(
                    "a context distinction cannot be removed; reject or correct it",
                ));
            }
        }
        for item in &snapshot.context_distinctions {
            seen.insert(item.id.clone(), item.clone());
        }
        previous_ids = current;
        previous = Some(revision);
        reports.sort_by(|a, b| a.id.cmp(&b.id));
        snapshots.push(ContextSnapshot {
            revision: index + 1,
            reason: revision.reason.clone(),
            context_distinctions: reports,
        });
        all_moves.push(moves);
    }
    Ok(ContextReview {
        snapshots,
        moves: all_moves,
    })
}

/// A new suggestion must cite P's current observations and propose at least two new scopes.
fn validate_suggestion(
    item: &ContextDistinctionInput,
    snapshot: &Snapshot,
) -> Result<(), Box<dyn Error>> {
    let parent = snapshot
        .propositions
        .iter()
        .find(|proposition| proposition.id == item.proposition_id)
        .ok_or_else(|| {
            invalid(format!(
                "context distinction {} refers to unknown proposition {}",
                item.id, item.proposition_id
            ))
        })?;
    let of_parent = snapshot
        .observations
        .iter()
        .filter(|observation| observation.proposition_id.as_deref() == Some(parent.id.as_str()))
        .map(|observation| observation.id.as_str())
        .collect::<BTreeSet<_>>();
    let supporting = item
        .supporting_observation_ids
        .iter()
        .collect::<BTreeSet<_>>();
    if supporting.is_empty() || supporting.len() != item.supporting_observation_ids.len() {
        return Err(invalid(
            "a context distinction needs unique supporting observations of its proposition",
        ));
    }
    if supporting.iter().any(|id| !of_parent.contains(id.as_str())) {
        return Err(invalid(
            "supporting observations must belong to the distinguished proposition",
        ));
    }
    if item.scopes.len() < 2 {
        return Err(invalid(
            "a context distinction proposes at least two scoped propositions",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut wordings = BTreeSet::new();
    let mut assigned = BTreeSet::new();
    for scope in &item.scopes {
        let proposition = &scope.proposition;
        for (name, value) in [
            ("scope.proposition.id", proposition.id.as_str()),
            ("scope.proposition.text", proposition.text.as_str()),
            ("scope.proposition.scope", proposition.scope.as_str()),
        ] {
            required(name, value)?;
        }
        if proposition.id == parent.id
            || !ids.insert(proposition.id.as_str())
            || snapshot
                .propositions
                .iter()
                .any(|existing| existing.id == proposition.id)
        {
            return Err(invalid(format!(
                "scoped proposition {} must be new and distinct; it is added only on acceptance",
                proposition.id
            )));
        }
        if proposition.scope.trim() == parent.scope.trim()
            || !wordings.insert((proposition.text.trim(), proposition.scope.trim()))
        {
            return Err(invalid(
                "each scoped proposition needs its own scope, different from the original",
            ));
        }
        for id in &scope.observation_ids {
            if !of_parent.contains(id.as_str()) || !assigned.insert(id.as_str()) {
                return Err(invalid(format!(
                    "observation {id} must be an observation of the distinguished proposition assigned to one scope"
                )));
            }
        }
    }
    Ok(())
}

/// Acceptance adds the scoped propositions in this revision and moves every assigned observation of
/// P onto its scope as an otherwise identical correction.
fn accept(
    item: &ContextDistinctionInput,
    before: &InvestigationRevision,
    revision: &InvestigationRevision,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let snapshot = &revision.document;
    let mut moved = BTreeMap::new();
    for scope in &item.scopes {
        let proposition = &scope.proposition;
        if !snapshot.propositions.contains(proposition)
            || before
                .document
                .propositions
                .iter()
                .any(|existing| existing.id == proposition.id)
        {
            return Err(invalid(format!(
                "accepting {} adds scoped proposition {} exactly as suggested",
                item.id, proposition.id
            )));
        }
        for old in &scope.observation_ids {
            let original = before
                .document
                .observations
                .iter()
                .find(|observation| {
                    &observation.id == old
                        && observation.proposition_id.as_deref()
                            == Some(item.proposition_id.as_str())
                })
                .ok_or_else(|| {
                    invalid(format!(
                        "observation {old} is no longer on {}; correct the context distinction first",
                        item.proposition_id
                    ))
                })?;
            if snapshot
                .observations
                .iter()
                .any(|observation| &observation.id == old)
            {
                return Err(invalid(format!(
                    "accepting {} moves observation {old} off {}",
                    item.id, item.proposition_id
                )));
            }
            let new = revision
                .supersedes
                .iter()
                .find(|(_, replaced)| *replaced == old)
                .map(|(new, _)| new)
                .ok_or_else(|| {
                    invalid(format!(
                        "moving observation {old} needs a correction that supersedes it"
                    ))
                })?;
            let mut copy = snapshot
                .observations
                .iter()
                .find(|observation| &observation.id == new)
                .filter(|observation| {
                    observation.proposition_id.as_deref() == Some(proposition.id.as_str())
                })
                .cloned()
                .ok_or_else(|| {
                    invalid(format!(
                        "observation {new} must belong to scoped proposition {}",
                        proposition.id
                    ))
                })?;
            copy.id = old.clone();
            copy.proposition_id = Some(item.proposition_id.clone());
            if &copy != original {
                return Err(invalid(format!(
                    "a moved observation keeps everything of {old} except its id and proposition"
                )));
            }
            moved.insert(new.clone(), old.clone());
        }
    }
    Ok(moved)
}
