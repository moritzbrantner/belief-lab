//! #37: model-suggested relationships between propositions (Decision 1.4.33). Suggestions keep
//! their receipt, start unreviewed, never carry a confidence and never attribute a belief.
use belief_cli::decision::FixtureEngine;
use belief_cli::project::open_project;
use belief_cli::suggest::{suggest_relationships, SuggestOptions, SuggestOutcome};
use semantic_decision::SemanticDecisionEngine;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::error::Error;

const EVIDENCE: &str = include_str!("../../../examples/person-attributions/evidence.json");
const ATTRIBUTIONS: &str = include_str!("../../../examples/person-attributions/attributions.json");

/// The example's observations come from two source scopes, so a decision over them is a join.
fn joining_policy() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("BELIEF_POLICY_PROFILE".into(), "multimodal_research".into()),
        ("BELIEF_ALLOW_CROSS_SOURCE_JOIN".into(), "true".into()),
    ])
}

fn snapshot() -> Value {
    let mut document: Value = serde_json::from_str(ATTRIBUTIONS).unwrap();
    for list in ["observations", "assessments"] {
        for item in document[list].as_array_mut().unwrap() {
            item["propositionId"] = json!("effects-2027");
        }
    }
    json!({
        "propositions": [
            document["proposition"].clone(),
            {"id": "effects-2026", "text": "The intervention's effects last through 2026",
             "scope": "Adults who received intervention X in 2026"}
        ],
        "people": document["people"],
        "observations": document["observations"],
        "assessments": document["assessments"],
        "relationships": []
    })
}

fn project(revisions: Vec<Value>) -> Value {
    json!({
        "schema": "belief_investigation_project", "schemaVersion": 1,
        "investigation": {"id": "suggest", "name": "Suggestions", "createdAt": "2026-12-21T08:00:00Z"},
        "evidenceBatches": [{"importedAt": "2026-12-21T08:01:00Z", "batch": serde_json::from_str::<Value>(EVIDENCE).unwrap()}],
        "annotations": {
            "schema": "belief_person_attributions", "schemaVersion": 3,
            "revisions": revisions.into_iter().enumerate()
                .map(|(index, document)| json!({"reason": format!("Revision {}", index + 1), "document": document}))
                .collect::<Vec<_>>()
        }
    })
}

fn scores(selected: &str, score: f64) -> BTreeMap<String, f64> {
    let options = [
        "equivalence",
        "a_implies_b",
        "b_implies_a",
        "partial_overlap",
        "unrelated",
    ];
    let rest = (1.0 - score) / 4.0;
    options
        .iter()
        .map(|id| (id.to_string(), if *id == selected { score } else { rest }))
        .collect()
}

fn suggest(
    project: &Value,
    policy: BTreeMap<String, String>,
    scores: BTreeMap<String, f64>,
) -> Result<SuggestOutcome, Box<dyn Error>> {
    suggest_relationships(
        &project.to_string(),
        &SuggestOptions {
            policy,
            min_score: 0.5,
            reason: "Model suggestions".into(),
        },
        || -> Result<Box<dyn SemanticDecisionEngine>, Box<dyn Error>> {
            Ok(Box::new(FixtureEngine { scores }))
        },
    )
}

fn open(project: &Value) -> Result<Value, String> {
    let report =
        open_project(&project.to_string(), &joining_policy()).map_err(|error| error.to_string())?;
    serde_json::to_value(report).map_err(|error| error.to_string())
}

fn last_document(project: &Value) -> Value {
    project["annotations"]["revisions"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["document"]
        .clone()
}

#[test]
fn a_suggestion_keeps_its_receipt_and_is_reviewed_like_any_relationship() {
    let original = project(vec![snapshot()]);
    let outcome = suggest(&original, joining_policy(), scores("a_implies_b", 0.7)).unwrap();
    assert_eq!(outcome.pairs.len(), 1);
    assert_eq!(outcome.pairs[0].outcome, "suggested");
    let revisions = outcome.project["annotations"]["revisions"]
        .as_array()
        .unwrap();
    assert_eq!(revisions.len(), 2, "one appended revision");
    assert_eq!(revisions[1]["reason"], "Model suggestions");

    let report = open(&outcome.project).unwrap();
    let comparison = &report["comparison"];
    let link = &comparison["relationships"][0];
    assert_eq!(link["kind"], "implication");
    assert_eq!(link["from_proposition_id"], "effects-2027");
    assert_eq!(link["to_proposition_id"], "effects-2026");
    assert_eq!(link["suggested_by"], "model");
    assert_eq!(link["review_status"], "suggested");
    assert!(
        link["confidence_relation"].is_null(),
        "no score relabelling"
    );
    let receipt = &link["receipt"];
    assert_eq!(receipt["provider"], "fixture");
    assert_eq!(receipt["selected_option"], "a_implies_b");
    assert_eq!(receipt["policy_profile"], "multimodal_research");
    assert_eq!(
        receipt["evidence_ids"],
        json!(["e-blog", "e-inferred", "e-quote", "e-report"])
    );
    assert!((receipt["scores"]["a_implies_b"].as_f64().unwrap() - 0.7).abs() < 1e-9);

    // The suggestion attributes nothing about Q.
    let q = comparison["propositions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["proposition"]["id"] == "effects-2026")
        .unwrap();
    for person in q["people"].as_array().unwrap() {
        assert_eq!(person["assessment_status"], "no_stance_evidence");
    }

    // Accepting changes only the review; the receipt stays.
    let mut accepted = last_document(&outcome.project);
    accepted["relationships"][0]["review"] = json!({"status": "accepted", "note": "Checked"});
    let mut reviewed = outcome.project.clone();
    reviewed["annotations"]["revisions"]
        .as_array_mut()
        .unwrap()
        .push(json!({"reason": "Accept", "document": accepted}));
    let report = open(&reviewed).unwrap();
    assert_eq!(
        report["comparison"]["relationships"][0]["review_status"],
        "accepted"
    );
    assert_eq!(
        report["comparison"]["relationships"][0]["receipt"]["selected_option"],
        "a_implies_b"
    );

    // A joined pair is not asked again.
    let again = suggest(&reviewed, joining_policy(), scores("equivalence", 0.9)).unwrap();
    assert_eq!(again.pairs[0].outcome, "skipped");
    assert_eq!(again.project, reviewed);
}

#[test]
fn the_reverse_direction_and_unrelated_or_weak_answers() {
    let original = project(vec![snapshot()]);
    let reverse = suggest(&original, joining_policy(), scores("b_implies_a", 0.6)).unwrap();
    let link = &last_document(&reverse.project)["relationships"][0];
    assert_eq!(link["fromPropositionId"], "effects-2026");
    assert_eq!(link["toPropositionId"], "effects-2027");

    let unrelated = suggest(&original, joining_policy(), scores("unrelated", 0.8)).unwrap();
    assert_eq!(unrelated.pairs[0].outcome, "no_relationship");
    assert_eq!(unrelated.project, original, "absent support adds nothing");

    let weak = suggest(&original, joining_policy(), scores("equivalence", 0.4)).unwrap();
    assert_eq!(weak.pairs[0].outcome, "below_min_score");
    assert_eq!(weak.project, original);
}

#[test]
fn a_denied_join_never_prepares_a_model() {
    let original = project(vec![snapshot()]);
    let outcome = suggest_relationships(
        &original.to_string(),
        &SuggestOptions {
            policy: BTreeMap::from([("BELIEF_POLICY_PROFILE".into(), "semantic_research".into())]),
            min_score: 0.5,
            reason: "Model suggestions".into(),
        },
        || -> Result<Box<dyn SemanticDecisionEngine>, Box<dyn Error>> {
            panic!("the engine must not be resolved")
        },
    )
    .unwrap();
    assert_eq!(outcome.pairs[0].outcome, "skipped");
    assert!(outcome.pairs[0].detail.contains("policy denied"));
    assert_eq!(outcome.project, original);
}

#[test]
fn tampered_model_suggestions_are_refused() {
    let suggested = suggest(
        &project(vec![snapshot()]),
        joining_policy(),
        scores("a_implies_b", 0.7),
    )
    .unwrap()
    .project;
    let tamper = |edit: &dyn Fn(&mut Value)| {
        let mut changed = suggested.clone();
        let revisions = changed["annotations"]["revisions"].as_array_mut().unwrap();
        edit(&mut revisions.last_mut().unwrap()["document"]["relationships"][0]);
        open(&changed).unwrap_err()
    };
    type Case<'a> = (&'a str, &'a dyn Fn(&mut Value), &'a str);
    let cases: [Case; 8] = [
        (
            "reversed",
            &|link| {
                link["fromPropositionId"] = json!("effects-2026");
                link["toPropositionId"] = json!("effects-2027");
            },
            "does not match",
        ),
        (
            "relabelled",
            &|link| link["kind"] = json!("equivalence"),
            "does not match",
        ),
        (
            "confidence",
            &|link| link["confidenceRelation"] = json!({"value": 0.7, "assessedBy": "analyst"}),
            "not confidence",
        ),
        (
            "selected",
            &|link| link["receipt"]["selectedOption"] = json!("b_implies_a"),
            "highest-scored",
        ),
        (
            "scores",
            &|link| link["receipt"]["scores"]["unrelated"] = json!(0.9),
            "normalized",
        ),
        (
            "no receipt",
            &|link| {
                link.as_object_mut().unwrap().remove("receipt");
            },
            "needs its receipt",
        ),
        (
            "analyst receipt",
            &|link| link["suggestedBy"] = json!("analyst"),
            "only a model",
        ),
        (
            "evidence",
            &|link| link["receipt"]["evidenceIds"] = json!(["e-missing"]),
            "unknown imported evidence",
        ),
    ];
    for (name, edit, expected) in cases {
        let error = tamper(edit);
        assert!(error.contains(expected), "{name}: {error}");
    }
}
