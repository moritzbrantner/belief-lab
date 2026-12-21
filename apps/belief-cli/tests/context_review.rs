//! Decision 1.3.4 with the owner answers on #37 (2026-10-22): an investigator flags a possible
//! context mismatch; while suggested P keeps its comparison and conflict; accepting adds the scoped
//! propositions and moves P's observations onto them as corrections, keeping P's history.
use belief_cli::attribution::{compare, ComparisonInput};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const EVIDENCE: &str = include_str!("../../../examples/person-attributions/evidence.json");
const ATTRIBUTIONS: &str = include_str!("../../../examples/person-attributions/attributions.json");
const P: &str = "effects-2027";

fn run(document: &Value) -> Result<Value, String> {
    let report = compare(&ComparisonInput {
        evidence_json: EVIDENCE,
        attributions_json: &document.to_string(),
        policy: BTreeMap::from([("BELIEF_POLICY_PROFILE".into(), "semantic_research".into())]),
    })
    .map_err(|error| error.to_string())?;
    serde_json::to_value(report).map_err(|error| error.to_string())
}

/// The version-1 example as a single-proposition investigation snapshot.
fn snapshot() -> Value {
    let mut document: Value = serde_json::from_str(ATTRIBUTIONS).unwrap();
    for list in ["observations", "assessments"] {
        for item in document[list].as_array_mut().unwrap() {
            item["propositionId"] = json!(P);
        }
    }
    json!({
        "propositions": [document["proposition"].clone()],
        "people": document["people"],
        "observations": document["observations"],
        "assessments": document["assessments"]
    })
}

fn scope(id: &str, text: &str, scope: &str, observations: &[&str]) -> Value {
    json!({"proposition": {"id": id, "text": text, "scope": scope}, "observationIds": observations})
}

fn distinction() -> Value {
    json!({
        "id": "ctx-1", "propositionId": P, "dimension": "term_meaning",
        "supportingObservationIds": ["a-stated", "b-reported"],
        "reasoning": "Blogger A counts any measurable effect; Researcher B disputes a clinically meaningful one.",
        "confidenceDistinction": {"value": 0.7, "assessedBy": "analyst"},
        "scopes": [
            scope("effects-2027-measurable", "A measurable effect of the intervention lasts through 2027",
                  "Adults who received intervention X in 2026; any measurable effect", &["a-stated"]),
            scope("effects-2027-clinical", "A clinically meaningful effect lasts through 2027",
                  "Adults who received intervention X in 2026; clinically meaningful effect", &["b-reported"])
        ],
        "suggestedBy": "analyst", "review": {"status": "suggested"}
    })
}

fn suggested() -> Value {
    let mut document = snapshot();
    document["contextDistinctions"] = json!([distinction()]);
    document
}

/// The revision that accepts `ctx-1`, as the workbench writes it.
fn accepted() -> (Value, Value) {
    let mut document = suggested();
    document["contextDistinctions"][0]["review"] =
        json!({"status": "accepted", "note": "Different meanings of lasting effect"});
    for item in distinction()["scopes"].as_array().unwrap() {
        document["propositions"]
            .as_array_mut()
            .unwrap()
            .push(item["proposition"].clone());
    }
    let mut supersedes = serde_json::Map::new();
    let observations = document["observations"].as_array_mut().unwrap();
    for (old, target) in [
        ("a-stated", "effects-2027-measurable"),
        ("b-reported", "effects-2027-clinical"),
    ] {
        let original = observations
            .iter_mut()
            .find(|item| item["id"] == old)
            .unwrap();
        let new = format!("{old}-moved");
        original["id"] = json!(new);
        original["propositionId"] = json!(target);
        supersedes.insert(new, json!(old));
    }
    // P's assessments citing moved observations leave the current snapshot; history keeps them.
    document["assessments"] = json!([]);
    (document, Value::Object(supersedes))
}

fn investigation(revisions: Vec<(&str, Value, Value)>) -> Value {
    json!({
        "schema": "belief_person_attributions", "schemaVersion": 3,
        "revisions": revisions.into_iter()
            .map(|(reason, document, supersedes)| json!({"reason": reason, "document": document, "supersedes": supersedes}))
            .collect::<Vec<_>>()
    })
}

fn proposition<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["propositions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["proposition"]["id"] == id)
        .unwrap()
}

fn observation_ids(entry: &Value) -> Vec<String> {
    entry["people"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|person| person["observations"].as_array().unwrap())
        .map(|observation| observation["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_suggested_distinction_keeps_p_and_marks_it_under_review() {
    let before = run(&investigation(vec![("Prepared", snapshot(), json!({}))])).unwrap();
    let report = run(&investigation(vec![
        ("Prepared", snapshot(), json!({})),
        (
            "Flag a possible term-meaning mismatch",
            suggested(),
            json!({}),
        ),
    ]))
    .unwrap();
    let p = proposition(&report, P);
    assert_eq!(p["context_review"], json!(["ctx-1"]));
    assert_eq!(p["people"], proposition(&before, P)["people"]);
    assert_eq!(report["propositions"].as_array().unwrap().len(), 1);
    let item = &report["context_distinctions"][0];
    assert_eq!(item["review_status"], "suggested");
    assert_eq!(item["dimension"], "term_meaning");
    assert!(item["accepted_in_revision"].is_null());
    assert_eq!(item["moved_observations"], json!({}));
}

#[test]
fn accepting_adds_scoped_propositions_and_moves_observations_as_corrections() {
    let (document, supersedes) = accepted();
    let report = run(&investigation(vec![
        ("Prepared", snapshot(), json!({})),
        ("Flag", suggested(), json!({})),
        ("Accept the term-meaning distinction", document, supersedes),
    ]))
    .unwrap();
    assert_eq!(report["propositions"].as_array().unwrap().len(), 3);

    let p = proposition(&report, P);
    assert_eq!(p["context_review"], json!([]));
    assert!(p["scoped_from"].is_null());
    let mut current = observation_ids(p);
    current.sort();
    assert_eq!(current, ["a-quotation", "b-inferred"]);
    // P's history keeps the originals and their earlier assessments.
    let earlier = observation_ids(&p["history"][1]);
    assert!(earlier.contains(&"a-stated".to_owned()) && earlier.contains(&"b-reported".to_owned()));
    assert_eq!(
        p["history"][1]["people"][0]["assessment_status"],
        "assessed"
    );

    let measurable = proposition(&report, "effects-2027-measurable");
    assert_eq!(measurable["scoped_from"], "ctx-1");
    assert_eq!(measurable["since_revision"], 3);
    assert_eq!(observation_ids(measurable), ["a-stated-moved"]);
    assert_eq!(
        observation_ids(proposition(&report, "effects-2027-clinical")),
        ["b-reported-moved"]
    );

    let item = &report["context_distinctions"][0];
    assert_eq!(item["review_status"], "accepted");
    assert_eq!(item["accepted_in_revision"], 3);
    assert_eq!(
        item["moved_observations"],
        json!({"a-stated-moved": "a-stated", "b-reported-moved": "b-reported"})
    );
    assert_eq!(
        report["context_distinction_history"][1]["context_distinctions"][0]["review_status"],
        "suggested"
    );
}

#[test]
fn rejecting_or_correcting_moves_nothing_and_keeps_history() {
    let mut rejected = suggested();
    rejected["contextDistinctions"][0]["review"] = json!({"status": "rejected"});
    let report = run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Reject", rejected, json!({})),
    ]))
    .unwrap();
    assert_eq!(proposition(&report, P)["context_review"], json!([]));
    assert_eq!(report["propositions"].as_array().unwrap().len(), 1);

    let mut corrected = snapshot();
    let mut replacement = distinction();
    replacement["id"] = json!("ctx-2");
    replacement["dimension"] = json!("time");
    replacement["supersedes"] = json!("ctx-1");
    corrected["contextDistinctions"] = json!([replacement]);
    let report = run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Correct the dimension", corrected, json!({})),
    ]))
    .unwrap();
    assert_eq!(report["context_distinctions"][0]["supersedes"], "ctx-1");
    assert_eq!(proposition(&report, P)["context_review"], json!(["ctx-2"]));
    assert_eq!(
        report["context_distinction_history"][0]["context_distinctions"][0]["id"],
        "ctx-1"
    );
}

#[test]
fn observations_move_only_through_an_accepted_distinction() {
    // Still suggested: the move is a cross-proposition correction without authority.
    let (mut document, supersedes) = accepted();
    document["contextDistinctions"][0]["review"] = json!({"status": "suggested"});
    let error = run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Move early", document, supersedes),
    ]))
    .unwrap_err();
    assert!(error.contains("stay with the original"), "{error}");

    // Accepted in the revision that first suggests it.
    let (document, supersedes) = accepted();
    let error = run(&investigation(vec![
        ("Prepared", snapshot(), json!({})),
        ("Accept unseen", document, supersedes),
    ]))
    .unwrap_err();
    assert!(
        error.contains("suggested in an earlier revision"),
        "{error}"
    );

    // A moved observation must be the same observation.
    let (mut document, supersedes) = accepted();
    let moved = document["observations"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item["id"] == "a-stated-moved")
        .unwrap();
    moved["stance"] = json!("endorses_negation");
    let error = run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Accept and edit", document, supersedes),
    ]))
    .unwrap_err();
    assert!(error.contains("keeps everything"), "{error}");

    // Accepting without moving the assigned observations.
    let (mut document, _) = accepted();
    document["observations"] = snapshot()["observations"].clone();
    let error = run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Accept without moving", document, json!({})),
    ]))
    .unwrap_err();
    assert!(error.contains("moves observation"), "{error}");

    // An accepted distinction is final.
    let (document, supersedes) = accepted();
    let mut reopened = document.clone();
    reopened["contextDistinctions"][0]["review"] = json!({"status": "rejected"});
    let error = run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Accept", document, supersedes),
        ("Reopen", reopened, json!({})),
    ]))
    .unwrap_err();
    assert!(error.contains("final"), "{error}");
}

type Mutation = Box<dyn Fn(&mut Value)>;

#[test]
fn malformed_distinctions_are_rejected() {
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "unsupported context dimension",
            Box::new(|d| d["dimension"] = json!("mood")),
        ),
        (
            "contextDistinction.reasoning",
            Box::new(|d| d["reasoning"] = json!(" ")),
        ),
        (
            "unknown proposition",
            Box::new(|d| d["propositionId"] = json!("missing")),
        ),
        (
            "supporting observations",
            Box::new(|d| d["supportingObservationIds"] = json!([])),
        ),
        (
            "supporting observations must belong",
            Box::new(|d| d["supportingObservationIds"] = json!(["nope"])),
        ),
        (
            "at least two",
            Box::new(|d| {
                d["scopes"].as_array_mut().unwrap().pop();
            }),
        ),
        (
            "must be new and distinct",
            Box::new(|d| d["scopes"][0]["proposition"]["id"] = json!(P)),
        ),
        (
            "different from the original",
            Box::new(|d| {
                d["scopes"][1]["proposition"]["scope"] =
                    json!("Adults who received intervention X in 2026")
            }),
        ),
        (
            "assigned to one scope",
            Box::new(|d| d["scopes"][1]["observationIds"] = json!(["a-stated"])),
        ),
        (
            "suggestedBy",
            Box::new(|d| d["suggestedBy"] = json!("model")),
        ),
        (
            "review.status",
            Box::new(|d| d["review"]["status"] = json!("merged")),
        ),
    ];
    for (expected, mutate) in cases {
        let mut item = distinction();
        mutate(&mut item);
        let mut document = snapshot();
        document["contextDistinctions"] = json!([item]);
        let error = run(&investigation(vec![("Bad", document, json!({}))])).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }

    let mut edited = suggested();
    edited["contextDistinctions"][0]["reasoning"] = json!("Changed");
    assert!(run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Edit", edited, json!({}))
    ]))
    .unwrap_err()
    .contains("new id"));
    assert!(run(&investigation(vec![
        ("Flag", suggested(), json!({})),
        ("Drop", snapshot(), json!({}))
    ]))
    .unwrap_err()
    .contains("cannot be removed"));
}
