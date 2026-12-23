//! What it costs to keep the full history of an investigation. Every value is a count or a
//! serialized size, so `scripts/performance.py check` compares it exactly.
use std::collections::BTreeMap;

use belief_cli::attribution::{AttributionReport, PersonReport};
use belief_cli::project::open_project;
use serde_json::{json, Value};

const REVISIONS: [usize; 5] = [5, 10, 20, 40, 80];
const EVIDENCE: &str = include_str!("../../../examples/person-attributions/evidence.json");
const ANNOTATIONS: &str = include_str!("../../../examples/person-attributions/attributions.json");

fn main() {
    let workloads = [("record", false), ("correct", true)].map(|(id, correct)| {
        json!({ "id": id, "results": REVISIONS.map(|count| measure(count, correct)) })
    });
    println!("{}", serde_json::to_string_pretty(&workloads).unwrap());
}

/// One investigator adds a dated statement per revision, or replaces the previous one.
fn measure(revisions: usize, correct: bool) -> Value {
    let mut document: Value = serde_json::from_str(ANNOTATIONS).unwrap();
    document["assessments"] = json!([]);
    let mut history = Vec::new();
    for revision in 1..=revisions {
        let observations = document["observations"].as_array_mut().unwrap();
        let mut supersedes = BTreeMap::new();
        if correct && revision > 1 {
            observations.pop();
            supersedes.insert(id(revision), id(revision - 1));
        }
        let passage = format!("Statement {revision:03}: I still expect the effect to last.");
        observations.push(json!({
            "id": id(revision), "personId": "blogger-a", "evidenceId": "e-blog",
            "kind": "explicit_endorsement", "stance": "endorses",
            "span": { "start": 0, "end": passage.len() }, "passage": passage,
            "expressedAt": format!("2026-{:02}", 1 + revision % 12)
        }));
        let reason = format!("Revision {revision:03}");
        history.push(json!({ "reason": reason, "document": document, "supersedes": supersedes }));
    }
    let project = json!({
        "schema": "belief_investigation_project", "schemaVersion": 1,
        "investigation": { "id": "growth", "name": "Growth", "createdAt": "2026-10-22T08:00:00Z" },
        "evidenceBatches": [{
            "importedAt": "2026-10-22T08:00:00Z",
            "batch": serde_json::from_str::<Value>(EVIDENCE).unwrap()
        }],
        "annotations": {
            "schema": "belief_person_attributions", "schemaVersion": 2, "revisions": history
        }
    })
    .to_string();
    let policy = BTreeMap::from([(
        "BELIEF_POLICY_PROFILE".to_owned(),
        "semantic_research".to_owned(),
    )]);
    let report = open_project(&project, &policy).expect("the generated investigation is valid");
    let report_bytes = serde_json::to_vec(&report).unwrap().len();
    let Some(AttributionReport::Comparison(comparison)) = report.comparison else {
        panic!("a version-2 history yields one comparison");
    };
    let current = count(&comparison.people);
    let earlier = comparison.history.iter().map(|item| count(&item.people));
    json!({
        "revisions": revisions,
        "current_observations": current,
        "checked_observations": current + earlier.sum::<usize>(),
        "project_bytes": project.len(),
        "report_bytes": report_bytes,
    })
}

fn id(revision: usize) -> String {
    format!("statement-{revision:03}")
}

fn count(people: &[PersonReport]) -> usize {
    people.iter().map(|person| person.observations.len()).sum()
}
