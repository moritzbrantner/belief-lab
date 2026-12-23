//! Generated checks of what the lab promises. Each expected value comes from a small model here
//! that shares no code with the pipeline.
use std::collections::BTreeMap;

use belief_cli::attribution::{compare, ComparisonInput};
use belief_cli::explain::{explain, ExplainInput};
use proptest::prelude::*;
use proptest::sample::{select, Index};
use proptest::test_runner::{RngAlgorithm, RngSeed};
use serde_json::{json, Value};

fn seeded(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        rng_algorithm: RngAlgorithm::ChaCha,
        rng_seed: RngSeed::Fixed(1948),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

fn policy() -> BTreeMap<String, String> {
    [("BELIEF_POLICY_PROFILE".into(), "semantic_research".into())].into()
}

// Correlated evidence counts once.

#[derive(Debug, Clone)]
struct Opinion {
    group: usize,
    outcome: &'static str,
    percent: i32,
}

fn opinions() -> impl Strategy<Value = Vec<Opinion>> {
    let outcome = select(vec!["supports", "contradicts", "unknown"]);
    let opinion = (0..4usize, outcome, 0..=100i32).prop_map(|(group, outcome, percent)| Opinion {
        group,
        outcome,
        percent,
    });
    prop::collection::vec(opinion, 1..10)
}

/// The strongest usable opinion of each group, averaged. The first id wins a tie.
fn expected_belief(opinions: &[Opinion]) -> Option<f64> {
    let strongest = (0..4)
        .filter_map(|group| {
            opinions
                .iter()
                .filter(|item| item.group == group && item.outcome != "unknown")
                .reduce(|best, next| {
                    if next.percent > best.percent {
                        next
                    } else {
                        best
                    }
                })
        })
        .map(|item| {
            if item.outcome == "supports" {
                item.percent
            } else {
                -item.percent
            }
        })
        .collect::<Vec<_>>();
    let count = strongest.len() as f64;
    (count > 0.0).then(|| 0.5 + f64::from(strongest.iter().sum::<i32>()) / count / 200.0)
}

fn explained(opinions: &[Opinion]) -> Value {
    let evidence: Value = serde_json::from_str(include_str!(
        "../../../fixtures/explain/offline-demo/evidence.json"
    ))
    .unwrap();
    let mut script: Value = serde_json::from_str(include_str!(
        "../../../fixtures/explain/offline-demo/judgments.json"
    ))
    .unwrap();
    let template = script["inferences"][0]["judgments"][0].clone();
    script["inferences"][0]["judgments"] = opinions
        .iter()
        .enumerate()
        .map(|(index, opinion)| {
            let mut judgment = template.clone();
            judgment["id"] = json!(format!("judgment:{index}"));
            judgment["outcome"] = json!(opinion.outcome);
            judgment["modelConfidence"] = json!(f64::from(opinion.percent) / 100.0);
            judgment["correlationGroup"] = json!(format!("group:{}", opinion.group));
            judgment
        })
        .collect();
    let report = explain(&ExplainInput {
        evidence_json: &evidence.to_string(),
        judgments_json: Some(&script.to_string()),
        policy: policy(),
    })
    .unwrap();
    serde_json::to_value(report).unwrap()
}

proptest! {
    #![proptest_config(seeded(256))]

    #[test]
    fn a_belief_rests_on_the_strongest_judgment_of_each_correlated_group(opinions in opinions()) {
        let report = explained(&opinions);
        let belief = report["inferences"][0]["belief"]["value"].as_f64();
        match expected_belief(&opinions) {
            None => prop_assert_eq!(belief, None),
            Some(expected) => {
                let found = belief.expect("usable judgments yield a belief");
                prop_assert!((found - expected).abs() < 1e-9, "{} instead of {}", found, expected);
            }
        }
    }
}

// Opposing statements conflict only when they may be from the same day.

fn date() -> impl Strategy<Value = Option<String>> {
    let parts = (2023..2025u32, 1..=3u32, 1..=28u32, 0..4u8);
    parts.prop_map(|(year, month, day, precision)| match precision {
        0 => None,
        1 => Some(format!("{year}")),
        2 => Some(format!("{year}-{month:02}")),
        _ => Some(format!("{year}-{month:02}-{day:02}")),
    })
}

const PEOPLE: [(&str, &str); 2] = [("blogger-a", "e-blog"), ("researcher-b", "e-report")];
const EVIDENCE: &str = include_str!("../../../examples/person-attributions/evidence.json");

fn document(observations: &[Value], assessments: &[Value]) -> Value {
    let mut document: Value = serde_json::from_str(include_str!(
        "../../../examples/person-attributions/attributions.json"
    ))
    .unwrap();
    document["observations"] = json!(observations);
    document["assessments"] = json!(assessments);
    document
}

fn observation(id: &str, person: usize, stance: &str) -> Value {
    json!({
        "id": id, "personId": PEOPLE[person].0, "evidenceId": PEOPLE[person].1,
        "kind": "explicit_endorsement", "stance": stance, "passage": format!("Words of {id}."),
        "span": { "start": 0, "end": 10 },
        "confidenceObservation": { "value": 0.8, "assessedBy": "analyst" }
    })
}

fn compared(annotations: &Value) -> Result<Value, String> {
    let input = ComparisonInput {
        evidence_json: EVIDENCE,
        attributions_json: &annotations.to_string(),
        policy: policy(),
    };
    compare(&input)
        .map(|report| serde_json::to_value(report).unwrap())
        .map_err(|error| error.to_string())
}

proptest! {
    #![proptest_config(seeded(256))]

    #[test]
    fn opposing_stances_conflict_exactly_when_their_dates_may_overlap(
        first in date(), second in date(),
    ) {
        let mut statements = [
            observation("a", 0, "endorses"),
            observation("b", 0, "endorses_negation"),
        ];
        for (statement, date) in statements.iter_mut().zip([&first, &second]) {
            if let Some(date) = date {
                statement["expressedAt"] = json!(date);
            }
        }
        // Two written dates can name the same day only if one is a shorter form of the other.
        let expected = match (&first, &second) {
            (Some(a), Some(b)) if !a.starts_with(b.as_str()) && !b.starts_with(a.as_str()) => {
                "differs_over_time"
            }
            _ => "conflicted",
        };
        let report = compared(&document(&statements, &[])).unwrap();
        prop_assert_eq!(&report["people"][0]["assessment_status"], expected);
    }
}

// History only grows, and new evidence makes an old assessment unknown.

#[derive(Debug, Clone)]
enum Step {
    Record { person: usize, stance: &'static str },
    Correct(Index),
    Withdraw(Index),
    Reassess(Index),
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let stance = select(vec!["endorses", "endorses_negation"]);
    let step = prop_oneof![
        3 => (0..2usize, stance).prop_map(|(person, stance)| Step::Record { person, stance }),
        2 => any::<Index>().prop_map(Step::Correct),
        1 => any::<Index>().prop_map(Step::Withdraw),
        3 => any::<Index>().prop_map(Step::Reassess),
    ];
    prop::collection::vec(step, 1..14)
}

/// What an investigator would write down on paper.
#[derive(Default)]
struct Notebook {
    observations: Vec<Value>,
    assessments: BTreeMap<String, Value>,
    /// People whose latest assessment considered all current observations.
    confident: BTreeMap<String, bool>,
    written: usize,
}

impl Notebook {
    fn write(&mut self, person: usize, stance: &str) -> String {
        self.written += 1;
        let id = format!("note-{}", self.written);
        self.observations.push(observation(&id, person, stance));
        self.confident.insert(PEOPLE[person].0.into(), false);
        id
    }
    fn erase(&mut self, at: usize) -> Value {
        let gone = self.observations.remove(at);
        let person = gone["personId"].as_str().unwrap().to_owned();
        let cites = |item: &Value| {
            item["observationIds"]
                .as_array()
                .unwrap()
                .contains(&gone["id"])
        };
        if self.assessments.get(&person).is_some_and(cites) {
            self.assessments.remove(&person);
        }
        self.confident.insert(person, false);
        gone
    }
    /// Applies a step and returns its revision, or nothing when there is nothing to act on.
    fn revise(&mut self, step: &Step, number: usize) -> Option<Value> {
        let mut supersedes = BTreeMap::new();
        let mut reassessed = Vec::new();
        match step {
            Step::Record { person, stance } => {
                self.write(*person, stance);
            }
            _ if self.observations.is_empty() => return None,
            Step::Correct(index) => {
                let old = self.erase(index.index(self.observations.len()));
                let person = PEOPLE.iter().position(|(id, _)| old["personId"] == *id);
                let id = self.write(person.unwrap(), old["stance"].as_str().unwrap());
                supersedes.insert(id, old["id"].clone());
            }
            Step::Withdraw(index) => {
                self.erase(index.index(self.observations.len()));
            }
            Step::Reassess(index) => {
                let chosen = index.get(&self.observations).clone();
                let same = |item: &&Value| {
                    item["personId"] == chosen["personId"] && item["stance"] == chosen["stance"]
                };
                let ids = self
                    .observations
                    .iter()
                    .filter(same)
                    .map(|item| &item["id"]);
                let person = chosen["personId"].as_str().unwrap().to_owned();
                let assessment = json!({
                    "personId": person, "stance": chosen["stance"],
                    "confidencePerson": { "value": 0.6, "assessedBy": "analyst" },
                    "observationIds": ids.collect::<Vec<_>>(), "reviewedConflicts": true
                });
                self.assessments.insert(person.clone(), assessment);
                self.confident.insert(person.clone(), true);
                reassessed.push(person);
            }
        }
        let assessments = self.assessments.values().cloned().collect::<Vec<_>>();
        Some(json!({
            "reason": format!("Step {number}"),
            "document": document(&self.observations, &assessments),
            "supersedes": supersedes, "reassessedPersonIds": reassessed
        }))
    }
}

fn history(revisions: &[Value]) -> Value {
    json!({ "schema": "belief_person_attributions", "schemaVersion": 2, "revisions": revisions })
}

proptest! {
    #![proptest_config(seeded(128))]

    #[test]
    fn every_edit_keeps_the_past_and_drops_outdated_confidence(steps in steps()) {
        let mut notebook = Notebook::default();
        let mut revisions = Vec::new();
        let mut past: Vec<Value> = Vec::new();
        for (number, step) in steps.iter().enumerate() {
            let Some(revision) = notebook.revise(step, number) else { continue };
            revisions.push(revision);
            let report = compared(&history(&revisions)).unwrap();

            let shown = report.get("history").and_then(Value::as_array).cloned();
            let shown = shown.unwrap_or_default();
            let earlier = shown.iter().map(|item| item["people"].clone()).collect::<Vec<_>>();
            prop_assert_eq!(&earlier, &past, "an earlier revision changed");
            past.push(report["people"].clone());

            for person in report["people"].as_array().unwrap() {
                let id = person["id"].as_str().unwrap();
                let mut written = notebook.observations.iter()
                    .filter(|item| item["personId"] == id)
                    .map(|item| item["id"].as_str().unwrap()).collect::<Vec<_>>();
                let mut found = person["observations"].as_array().unwrap().iter()
                    .map(|item| item["id"].as_str().unwrap()).collect::<Vec<_>>();
                written.sort_unstable();
                found.sort_unstable();
                prop_assert_eq!(found, written);
                let confident = notebook.confident.get(id).copied().unwrap_or(false);
                prop_assert_eq!(!person["confidence_person"].is_null(), confident, "{}", id);
            }
        }
    }

    #[test]
    fn a_statement_cannot_change_between_revisions(steps in steps(), at in any::<Index>()) {
        let mut notebook = Notebook::default();
        let mut revisions = steps.iter().enumerate()
            .filter_map(|(number, step)| notebook.revise(step, number))
            .collect::<Vec<_>>();
        let ids = |revision: &Value| revision["document"]["observations"].as_array().unwrap()
            .iter().map(|item| item["id"].clone()).collect::<Vec<_>>();
        // Every place where a statement could be rewritten although another revision has it too.
        let shared = (0..revisions.len()).flat_map(|revision| {
            let others = revisions.iter().enumerate().filter(move |(other, _)| *other != revision)
                .flat_map(|(_, item)| ids(item)).collect::<Vec<_>>();
            ids(&revisions[revision]).into_iter().enumerate()
                .filter(move |(_, id)| others.contains(id))
                .map(move |(position, _)| (revision, position))
        }).collect::<Vec<_>>();
        prop_assume!(!shared.is_empty());
        let (revision, position) = *at.get(&shared);
        revisions[revision]["document"]["observations"][position]["passage"] = json!("Rewritten.");
        prop_assert!(compared(&history(&revisions)).is_err());
    }
}
