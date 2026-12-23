//! Golden glue around `belief propose` (belief-lab#63, stage 4b), without any model.
//!
//!   stance-golden prepare <expected-beliefs.json> <run dir>
//!       writes the investigation seed and source provenance `belief propose` reads
//!   stance-golden score <expected-beliefs.json> <run dir>
//!       replays the stored stance decisions offline, scores the proposals against the approved
//!       expectations and writes the report, the summary and the per-entry diagnostics
//!
//! `score` exits 0 when the acceptance rules hold, 3 when they do not (the report is still
//! written), and 1 on missing or inconsistent inputs.
use belief_cli::proposal::stance::{ProposalConfig, SourceProvenance, StanceDecision, View};
use belief_cli::proposal::{
    propose_attributions, InvestigationSeed, ProposalInput, ProposalRun, StoredDecisionsOnly,
    DEFAULT_BATCH_SIZE, DEFAULT_MIN_OPTION_SCORE,
};
use belief_policy::PolicyConfig;
use golden_scoring::stage4::{
    mapped_from_proposals, score_linked_attributions, summary_markdown, AttributionScore,
    Candidate, StageFourDocument, TIME_WINDOW_SECONDS,
};
use golden_scoring::GoldenExpectations;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::Path;

const POLICY_PROFILE: &str = "semantic_research";
/// Option-score floors the calibration sweep reports, besides the configured one.
const SWEEP: [f64; 9] = [0.5, 0.6, 0.7, 0.8, 0.85, 0.9, 0.95, 0.98, 0.99];

type Failure = Box<dyn std::error::Error>;

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn parse<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Failure> {
    serde_json::from_slice(&read(path)?)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

fn write(path: &Path, value: &Value) -> Result<(), Failure> {
    std::fs::write(path, serde_json::to_string_pretty(value)? + "\n")
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The saved inputs of one golden run, checked against each other.
struct Inputs {
    golden: GoldenExpectations,
    document: StageFourDocument,
    candidates: Vec<Candidate>,
    seed: InvestigationSeed,
    provenance: SourceProvenance,
}

fn inputs(golden_path: &Path, run: &Path) -> Result<Inputs, Failure> {
    let golden = GoldenExpectations::parse(&String::from_utf8(read(golden_path)?)?)?;
    if !golden.is_approved() {
        return Err("the golden expectations have not been approved".into());
    }
    let document_bytes = read(&run.join("stage4-document.json"))?;
    let document: StageFourDocument = serde_json::from_slice(&document_bytes)?;
    let extraction: Value = parse(&run.join("stage4-candidates.json"))?;
    let document_sha256 = digest(&document_bytes);
    if extraction["documentSha256"] != document_sha256 {
        return Err("the claim candidates were drafted from different document bytes".into());
    }
    let candidates = serde_json::from_value(extraction["candidates"].clone())?;
    let producer = &extraction["producer"];
    let provenance = SourceProvenance {
        exporter_name: "belief-lab-golden-media".into(),
        exporter_revision: "git:belief-lab-golden-media".into(),
        source_repository: "belief-lab-golden".into(),
        scope_id: document.id.clone(),
        document_revision: format!("sha256:{document_sha256}"),
        producer_name: "proposition-api".into(),
        producer_revision: format!(
            "git:{}",
            producer["commit"]
                .as_str()
                .ok_or("the candidates do not record their producer commit")?
        ),
        producer_model: producer["llamaModelFile"].as_str().map(str::to_owned),
    };
    let seed = InvestigationSeed {
        people: golden.people.clone(),
        propositions: golden.propositions.clone(),
    };
    Ok(Inputs {
        golden,
        document,
        candidates,
        seed,
        provenance,
    })
}

fn prepare(golden_path: &Path, run: &Path) -> Result<(), Failure> {
    let inputs = inputs(golden_path, run)?;
    write(
        &run.join("stance-seed.json"),
        &serde_json::to_value(&inputs.seed)?,
    )?;
    write(
        &run.join("stance-provenance.json"),
        &serde_json::to_value(&inputs.provenance)?,
    )?;
    println!(
        "Prepared {} people and {} propositions for {} claim candidates.",
        inputs.seed.people.len(),
        inputs.seed.propositions.len(),
        inputs.candidates.len()
    );
    Ok(())
}

/// Replays the stored decisions at one option-score floor.
fn replay(
    inputs: &Inputs,
    decisions: &[StanceDecision],
    engine: &str,
    min_option_score: f64,
) -> Result<(ProposalRun, AttributionScore), Failure> {
    let policy = PolicyConfig::from_pairs([("BELIEF_POLICY_PROFILE", POLICY_PROFILE)])?;
    let run = propose_attributions(
        &ProposalInput {
            document: &inputs.document,
            people: &inputs.seed.people,
            propositions: &inputs.seed.propositions,
            candidates: &inputs.candidates,
            provenance: &inputs.provenance,
            policy: &policy,
            config: ProposalConfig { min_option_score },
        },
        &StoredDecisionsOnly,
        engine,
        decisions,
        DEFAULT_BATCH_SIZE,
        |_| Ok(()),
    )?;
    let mapped = mapped_from_proposals(&run.statements, &run.proposals.proposals)?;
    let linked_by = format!("stance decisions by {engine}, option score >= {min_option_score}");
    let score = score_linked_attributions(&inputs.golden, &mapped, &linked_by);
    Ok((run, score))
}

fn accepted(score: &AttributionScore) -> bool {
    score.fabricated.is_empty()
        && score.no_attribution.iter().all(|rule| rule.held)
        && score
            .expected
            .iter()
            .all(|result| result.status != "violated")
}

fn tally(min_option_score: f64, score: &AttributionScore) -> Value {
    json!({
        "minOptionScore": min_option_score,
        "hits": score.hits,
        "partial": score.partial,
        "misses": score.misses,
        "fabricated": score.fabricated.len(),
        "noStanceEvidenceViolated": score.expected.iter().filter(|r| r.status == "violated").count(),
        "noAttributionHeld": score.no_attribution.iter().all(|rule| rule.held),
        "proposals": score.predicted_attributions,
    })
}

/// For every expected entry that is not a hit: the decisions about its proposition near its
/// time, so a reviewer sees whether a statement was missing, read otherwise, or abstained on.
fn diagnostics(run: &ProposalRun, score: &AttributionScore) -> String {
    let mut out = String::from("# Stage 4b: stance decisions behind each open expectation\n");
    let statement = |candidate: usize| {
        run.statements
            .statements
            .iter()
            .find(|statement| statement.candidate == candidate)
    };
    for (index, result) in score.expected.iter().enumerate() {
        let expected = &result.expected;
        let Some(approx) = expected.approx_seconds else {
            continue;
        };
        if result.status == "hit" {
            continue;
        }
        out.push_str(&format!(
            "\n## #{} {} / {} — expected {} ({}), {} at {approx:.0} s\n\nExpected quote: \"{}\"\n\n",
            index + 1,
            expected.person,
            expected.proposition,
            expected.stance,
            expected.kind.as_deref().unwrap_or("-"),
            result.status,
            expected.quote.as_deref().unwrap_or_default(),
        ));
        let mut listed = 0;
        for decision in run
            .decisions
            .iter()
            .filter(|decision| decision.view == View::InContext)
        {
            let Some(statement) = statement(decision.candidate) else {
                continue;
            };
            let near = statement
                .seconds
                .is_some_and(|seconds| (seconds - approx).abs() <= TIME_WINDOW_SECONDS);
            // A statement that both views call unrelated says nothing about this entry.
            let alone = run.decisions.iter().find(|other| {
                other.view == View::Alone
                    && (other.candidate, &other.holder, &other.proposition)
                        == (decision.candidate, &decision.holder, &decision.proposition)
            });
            let unrelated = decision.selected == "unrelated"
                && alone.is_none_or(|alone| alone.selected == "unrelated");
            if decision.proposition != expected.proposition || !near || unrelated {
                continue;
            }
            listed += 1;
            let alone = alone.map_or(String::new(), |alone| {
                format!(
                    ", alone **{}** ({:.2})",
                    alone.selected,
                    alone.selected_score()
                )
            });
            out.push_str(&format!(
                "- candidate {} at {:.0} s, {} speaking, holder {}: in context **{}** ({:.2}){alone}, cue {} — \"{}\"\n",
                decision.candidate,
                statement.seconds.unwrap_or_default(),
                statement.speaker,
                decision.holder,
                decision.selected,
                decision.selected_score(),
                statement.stance_cue.as_deref().unwrap_or("-"),
                statement.quote,
            ));
        }
        if listed == 0 {
            out.push_str(
                "- no verified claim candidate within the time window reads on this proposition\n",
            );
        }
    }
    if !score.fabricated.is_empty() {
        out.push_str("\n## Fabricated\n\n");
        for fabrication in &score.fabricated {
            let decision = run.proposals.proposals.iter().find(|proposal| {
                proposal.candidate == fabrication.predicted.candidate
                    && proposal.proposition == fabrication.proposition
                    && proposal.person == fabrication.predicted.person
            });
            let scored = decision
                .and_then(|proposal| run.decisions.iter().find(|d| d.id == proposal.decision))
                .map_or(String::new(), |decision| {
                    format!(
                        " — decision {} ({:.2})",
                        decision.selected,
                        decision.selected_score()
                    )
                });
            out.push_str(&format!(
                "- {} {} `{}` ({}, {:.0} s){scored}: \"{}\"\n",
                fabrication.predicted.person,
                fabrication.predicted.stance,
                fabrication.proposition,
                fabrication.reason,
                fabrication.predicted.seconds,
                fabrication.predicted.quote,
            ));
        }
    }
    out
}

fn score(
    golden_path: &Path,
    run_dir: &Path,
    expected_engine: Option<&str>,
) -> Result<bool, Failure> {
    let inputs = inputs(golden_path, run_dir)?;
    let stored: Value = parse(&run_dir.join("stance-decisions.json"))?;
    let all: Vec<StanceDecision> = serde_json::from_value(stored["decisions"].clone())?;
    // The proposals on disk name the engine they came from; score that engine's decisions.
    let proposals_file: Value = parse(&run_dir.join("stance-proposals.json"))?;
    let engine = proposals_file["engine"]
        .as_str()
        .ok_or("stance-proposals.json does not name its engine")?;
    if expected_engine.is_some_and(|expected| expected != engine) {
        return Err(format!("the stored proposals were made by {engine}").into());
    }
    let decisions: Vec<StanceDecision> = all
        .into_iter()
        .filter(|decision| decision.engine == engine)
        .collect();
    let min_option_score = proposals_file["config"]["minOptionScore"]
        .as_f64()
        .unwrap_or(DEFAULT_MIN_OPTION_SCORE);

    let (run, attribution_score) = replay(&inputs, &decisions, engine, min_option_score)?;
    // The replay must be the run `belief propose` stored: same proposals from the same decisions.
    if serde_json::to_value(&run.proposals.proposals)? != proposals_file["proposals"] {
        return Err(
            "the replayed proposals differ from stance-proposals.json; rerun belief propose".into(),
        );
    }
    let mut sweep = Vec::new();
    for floor in SWEEP {
        let (_, at) = replay(&inputs, &decisions, engine, floor)?;
        sweep.push(tally(floor, &at));
    }
    let models: BTreeSet<String> = decisions
        .iter()
        .map(|d| {
            format!(
                "{} {}@{} ({})",
                d.provider, d.model, d.model_revision, d.runtime
            )
        })
        .collect();
    write(
        &run_dir.join("attributions-report.json"),
        &json!({
            "score": attribution_score,
            "stance": {
                "engine": engine,
                "models": models,
                "rubric": decisions.first().map(|d| d.rubric.clone()),
                "decisions": decisions.len(),
                "minOptionScore": min_option_score,
                "abstained": run.proposals.abstained.len(),
                "policyProfile": POLICY_PROFILE,
            },
            "calibration": {"minOptionScoreSweep": sweep},
            "quoteOverlapMetric": "max share of either quote's words found in the other",
        }),
    )?;
    let summary = summary_markdown(&attribution_score);
    std::fs::write(run_dir.join("attributions-summary.md"), &summary)?;
    std::fs::write(
        run_dir.join("attributions-diagnostics.md"),
        diagnostics(&run, &attribution_score),
    )?;
    let report_path = run_dir.join("report.json");
    if let Ok(mut report) = parse::<Value>(&report_path) {
        report["stages"]["attributions"] = json!({
            "status": "run",
            "matching": "stance decisions",
            "engine": engine,
            "minOptionScore": min_option_score,
            "candidates": attribution_score.candidates,
            "verifiedCandidates": attribution_score.verified_candidates,
            "hits": attribution_score.hits,
            "partial": attribution_score.partial,
            "misses": attribution_score.misses,
            "fabricated": attribution_score.fabricated.len(),
            "noAttributionHeld": attribution_score.no_attribution.iter().all(|rule| rule.held),
            "report": "attributions-report.json",
        });
        write(&report_path, &report)?;
    }
    println!("{summary}");
    println!("Option-score floor sweep (hits / partial / miss / fabricated):");
    for row in &sweep {
        println!(
            "  >= {:<4}  {} / {} / {} / {}",
            row["minOptionScore"], row["hits"], row["partial"], row["misses"], row["fabricated"]
        );
    }
    Ok(accepted(&attribution_score))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["prepare", golden, run] => prepare(Path::new(golden), Path::new(run)).map(|()| true),
        ["score", golden, run] => score(Path::new(golden), Path::new(run), None),
        ["score", golden, run, engine] => score(Path::new(golden), Path::new(run), Some(engine)),
        _ => {
            eprintln!(
                "Usage: stance-golden <prepare|score> <expected-beliefs.json> <run directory> [engine]"
            );
            std::process::exit(2);
        }
    };
    match outcome {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("Stage 4b acceptance failed: fabricated attributions or a violated no-attribution rule.");
            std::process::exit(3);
        }
        Err(error) => {
            eprintln!("stance-golden: {error}");
            std::process::exit(1);
        }
    }
}
