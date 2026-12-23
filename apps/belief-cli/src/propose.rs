//! `belief propose`: attribution proposals from a source document, its producer claim
//! candidates and an investigation's people and propositions, decided by a pinned local SemIf
//! model. Decisions are stored after every engine call, so a run resumes and replays.
use crate::llama_readout::{LlamaReadout, LlamaServer};
use belief_cli::attribution::{compare, ComparisonInput};
use belief_cli::proposal::candidates::Candidate;
use belief_cli::proposal::document::SourceDocument;
use belief_cli::proposal::stance::{
    stance_requests, statements, ProposalConfig, SourceProvenance, StanceDecision,
};
use belief_cli::proposal::{
    propose_attributions, summary_text, InvestigationSeed, ProposalInput, StoredDecisionsOnly,
    DEFAULT_BATCH_SIZE, DEFAULT_MIN_OPTION_SCORE,
};
use belief_policy::{PolicyConfig, POLICY_KEYS};
use semantic_decision::SemanticDecisionEngine;
use semif_provider::{download_model, model_path, SemifBackend, SemifModelTier, SemifProvider};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const DECISIONS_FILE: &str = "stance-decisions.json";
const DECISIONS_SCHEMA: &str = "belief_stance_decisions";

#[derive(Debug, PartialEq)]
struct Options {
    document: PathBuf,
    candidates: PathBuf,
    seed: PathBuf,
    provenance: PathBuf,
    out: PathBuf,
    tier: SemifModelTier,
    policy: BTreeMap<String, String>,
    min_option_score: f64,
    threads: Option<usize>,
    stored_only: bool,
    engine: Engine,
}

/// Which decision engine reads the stance. Both serve the same pinned GGUF tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Engine {
    /// The pinned SemIf adapter on the CPU.
    Semif,
    /// Option-letter readout from a local `llama-server`, on the GPU when its build has one
    /// (the default: same pinned model and prompt as SemIf, owner decision 2026-12-23).
    LlamaServer,
}

impl Engine {
    fn as_str(self) -> &'static str {
        match self {
            Self::Semif => "semif",
            Self::LlamaServer => "llama-server",
        }
    }
}

impl Options {
    fn parse(args: &[String]) -> Result<Self, Box<dyn Error>> {
        let mut paths = BTreeMap::<&str, PathBuf>::new();
        let mut tier = SemifModelTier::Workstation;
        let mut policy = BTreeMap::new();
        let mut min_option_score = DEFAULT_MIN_OPTION_SCORE;
        let mut threads = None;
        let mut stored_only = false;
        let mut engine = Engine::LlamaServer;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = |what: &str| {
                args.next()
                    .ok_or_else(|| crate::app_error(format!("{arg} requires {what}")))
            };
            match arg.as_str() {
                "--document" | "--candidates" | "--seed" | "--provenance" | "--out" => {
                    let path = PathBuf::from(value("a path")?);
                    let key = match arg.as_str() {
                        "--document" => "document",
                        "--candidates" => "candidates",
                        "--seed" => "seed",
                        "--provenance" => "provenance",
                        _ => "out",
                    };
                    if paths.insert(key, path).is_some() {
                        return Err(crate::app_error(format!("{arg} may be given once")));
                    }
                }
                "--tier" => tier = crate::parse_tier(value("a model tier")?)?,
                "--profile" => {
                    crate::insert_policy(
                        &mut policy,
                        "BELIEF_POLICY_PROFILE",
                        value("a profile name")?,
                    )?;
                }
                "--policy" => {
                    let pair = value("KEY=VALUE")?;
                    let (key, value) = pair.split_once('=').ok_or_else(|| {
                        crate::app_error(format!("--policy expects KEY=VALUE, got {pair:?}"))
                    })?;
                    if key == "BELIEF_POLICY_PROFILE" || !POLICY_KEYS.contains(&key) {
                        return Err(crate::app_error(format!(
                            "--policy takes one of {} (use --profile for the profile)",
                            POLICY_KEYS.join(", ")
                        )));
                    }
                    crate::insert_policy(&mut policy, key, value)?;
                }
                "--min-option-score" => {
                    min_option_score = value("a number between 0 and 1")?
                        .parse()
                        .ok()
                        .filter(|score: &f64| (0.0..=1.0).contains(score))
                        .ok_or("--min-option-score requires a number between 0 and 1")?;
                }
                "--threads" => {
                    threads = Some(
                        value("a positive number")?
                            .parse()
                            .ok()
                            .filter(|threads: &usize| *threads > 0)
                            .ok_or("--threads requires a positive number")?,
                    );
                }
                "--stored-only" => stored_only = true,
                "--engine" => {
                    engine = match value("semif or llama-server")?.as_str() {
                        "semif" => Engine::Semif,
                        "llama-server" => Engine::LlamaServer,
                        other => {
                            return Err(crate::app_error(format!(
                                "unknown engine {other:?}; use semif or llama-server"
                            )))
                        }
                    };
                }
                other => {
                    return Err(crate::app_error(format!("unknown propose option {other}")));
                }
            }
        }
        let mut path = |key: &str| {
            paths
                .remove(key)
                .ok_or_else(|| crate::app_error(format!("propose requires --{key} <path>")))
        };
        Ok(Self {
            document: path("document")?,
            candidates: path("candidates")?,
            seed: path("seed")?,
            provenance: path("provenance")?,
            out: path("out")?,
            tier,
            policy,
            min_option_score,
            threads,
            stored_only,
            engine,
        })
    }
}

/// A malformed or refused input: the run failed closed without asking a model anything.
struct Rejected(String);

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, Rejected> {
    let text = fs::read_to_string(path)
        .map_err(|error| Rejected(format!("cannot read {}: {error}", path.display())))?;
    serde_json::from_str(&text).map_err(|error| Rejected(format!("{}: {error}", path.display())))
}

/// Claim candidates as a bare array or as a producer result with a `candidates` array.
fn read_candidates(path: &Path) -> Result<Vec<Candidate>, Rejected> {
    let value: Value = read_json(path)?;
    let list = match value {
        Value::Object(mut fields) => fields.remove("candidates").unwrap_or(Value::Null),
        other => other,
    };
    serde_json::from_value(list)
        .map_err(|error| Rejected(format!("{}: candidates: {error}", path.display())))
}

fn write_json(path: &Path, value: &Value) -> Result<(), Box<dyn Error>> {
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(value)? + "\n")?;
    fs::rename(&temporary, path)?;
    Ok(())
}

fn stored_decisions(path: &Path, engine: &str) -> Result<Vec<StanceDecision>, Rejected> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let stored: Value = read_json(path)?;
    if stored["schema"] != DECISIONS_SCHEMA || stored["schemaVersion"] != 1 {
        return Err(Rejected(format!(
            "{} is not a {DECISIONS_SCHEMA}@1 file",
            path.display()
        )));
    }
    let decisions: Vec<StanceDecision> = serde_json::from_value(stored["decisions"].clone())
        .map_err(|error| Rejected(format!("{}: {error}", path.display())))?;
    eprintln!(
        "Found {} stored decisions ({} by {engine}).",
        decisions.len(),
        decisions
            .iter()
            .filter(|decision| decision.engine == engine)
            .count()
    );
    Ok(decisions)
}

pub fn run(args: &[String]) -> Result<ExitCode, Box<dyn Error>> {
    let options = Options::parse(args)?;
    match propose(&options) {
        Ok(Ok(())) => Ok(ExitCode::SUCCESS),
        Ok(Err(Rejected(reason))) => {
            eprintln!("belief propose: rejected: {reason}");
            Ok(ExitCode::from(crate::EXIT_INPUT_REJECTED))
        }
        Err(error) => Err(error),
    }
}

fn propose(options: &Options) -> Result<Result<(), Rejected>, Box<dyn Error>> {
    macro_rules! accept {
        ($result:expr) => {
            match $result {
                Ok(value) => value,
                Err(rejected) => return Ok(Err(rejected)),
            }
        };
    }
    let document: SourceDocument = accept!(read_json(&options.document));
    let candidates = accept!(read_candidates(&options.candidates));
    let seed: InvestigationSeed = accept!(read_json(&options.seed));
    let provenance: SourceProvenance = accept!(read_json(&options.provenance));
    let policy = accept!(PolicyConfig::from_pairs(
        options
            .policy
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    )
    .map_err(|error| Rejected(error.to_string())));

    // Malformed evidence and policy refusals reject the run before any model is prepared.
    let statements = statements(&document, &seed.people, &candidates);
    accept!(stance_requests(
        &document,
        &seed.people,
        &seed.propositions,
        &statements,
        &provenance,
        &policy,
    )
    .map_err(|error| Rejected(error.to_string())));

    fs::create_dir_all(&options.out)?;
    let decisions_path = options.out.join(DECISIONS_FILE);
    let engine_key = format!("{}:{}", options.engine.as_str(), options.tier.as_str());
    let stored = accept!(stored_decisions(&decisions_path, &engine_key));
    // Another engine's stored decisions stay in the file untouched.
    let foreign: Vec<StanceDecision> = stored
        .iter()
        .filter(|decision| decision.engine != engine_key)
        .cloned()
        .collect();
    // This engine's stored decisions count only if today's engine would write the same kind of
    // receipt: the pinned SemIf revision, or this build's llama-server prompt and readout.
    let known: Vec<StanceDecision> = stored
        .into_iter()
        .filter(|decision| match options.engine {
            Engine::Semif => decision.provider_revision == semif_provider::SEMIF_SOURCE_REVISION,
            Engine::LlamaServer => decision.readout == crate::llama_readout::readout(),
        })
        .collect();
    // A started llama-server lives until the run ends.
    let mut _server = None;
    let paths = crate::LocalPaths::default();
    let engine: Box<dyn SemanticDecisionEngine> = match options.engine {
        _ if options.stored_only => Box::new(StoredDecisionsOnly),
        Engine::Semif => {
            crate::setup(options.tier)?;
            Box::new(SemifProvider::from_bootstrap(
                &paths.semif,
                options.tier.pin(),
                SemifBackend::LlamaCpp {
                    gguf: model_path(options.tier, &paths.models),
                    threads: options.threads,
                },
            ))
        }
        Engine::LlamaServer => {
            // Verifies the pinned GGUF's size and digest before any server reads it.
            let gguf = download_model(options.tier, &paths.models)?;
            eprintln!(
                "Starting llama-server with {}...",
                options.tier.pin().gguf_file
            );
            let server = _server.insert(LlamaServer::start(
                &gguf,
                &options.out.join("llama-server-readout.log"),
            )?);
            Box::new(LlamaReadout::connect(server.address, options.tier.pin())?)
        }
    };

    let save = |decisions: &[StanceDecision]| -> Result<(), Box<dyn Error>> {
        let stored: Vec<&StanceDecision> = decisions.iter().chain(&foreign).collect();
        write_json(
            &decisions_path,
            &json!({
                "schema": DECISIONS_SCHEMA,
                "schemaVersion": 1,
                "note": "optionScores are conditional option probabilities of the reading options, not confidences",
                "decisions": stored,
            }),
        )?;
        eprintln!("Stored {} decisions by {engine_key}.", decisions.len());
        Ok(())
    };
    let input = ProposalInput {
        document: &document,
        people: &seed.people,
        propositions: &seed.propositions,
        candidates: &candidates,
        provenance: &provenance,
        policy: &policy,
        config: ProposalConfig {
            min_option_score: options.min_option_score,
        },
    };
    let run = propose_attributions(
        &input,
        engine.as_ref(),
        &engine_key,
        &known,
        DEFAULT_BATCH_SIZE,
        save,
    )?;
    save(&run.decisions)?;

    write_json(
        &options.out.join("stance-proposals.json"),
        &json!({
            "schema": "belief_stance_proposals",
            "schemaVersion": 1,
            "engine": engine_key,
            "config": input.config,
            "statements": run.statements,
            "proposals": run.proposals.proposals,
            "abstained": run.proposals.abstained,
        }),
    )?;
    write_json(&options.out.join("belief-lab-evidence.json"), &run.evidence)?;
    write_json(
        &options.out.join("belief-lab-investigation.json"),
        &run.investigation,
    )?;
    // The proposals must be an investigation Belief Lab's own attribution report accepts.
    let report = compare(&ComparisonInput {
        evidence_json: &run.evidence.to_string(),
        attributions_json: &run.investigation.to_string(),
        policy: options.policy.clone(),
    })?;
    write_json(
        &options.out.join("belief-lab-report.json"),
        &serde_json::to_value(report)?,
    )?;
    print!("{}", summary_text(&run, &seed.people, &seed.propositions));
    println!(
        "\nWrote {} (open belief-lab-evidence.json and belief-lab-investigation.json in the people workbench).",
        options.out.display()
    );
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        Options::parse(&args).map_err(|error| error.to_string())
    }

    const PATHS: [&str; 10] = [
        "--document",
        "d.json",
        "--candidates",
        "c.json",
        "--seed",
        "s.json",
        "--provenance",
        "p.json",
        "--out",
        "out",
    ];

    #[test]
    fn options_default_to_the_strongest_pinned_tier_and_no_ambient_policy() {
        let options = parse(&PATHS).unwrap();
        assert_eq!(options.tier, SemifModelTier::Workstation);
        assert_eq!(options.engine, Engine::LlamaServer);
        assert_eq!(
            parse(&[&PATHS[..], &["--engine", "semif"]].concat())
                .unwrap()
                .engine,
            Engine::Semif
        );
        assert!(parse(&[&PATHS[..], &["--engine", "other"]].concat()).is_err());
        assert!(
            options.policy.is_empty(),
            "no profile unless --profile is given"
        );
        assert_eq!(options.min_option_score, DEFAULT_MIN_OPTION_SCORE);
        assert!(!options.stored_only && options.threads.is_none());
    }

    #[test]
    fn options_refuse_missing_paths_unknown_flags_and_bad_numbers() {
        assert!(parse(&PATHS[..8]).unwrap_err().contains("--out"));
        let with = |extra: &[&str]| parse(&[&PATHS[..], extra].concat());
        assert!(with(&["--fast"]).unwrap_err().contains("unknown"));
        assert!(with(&["--min-option-score", "1.5"]).is_err());
        assert!(with(&["--threads", "0"]).is_err());
        assert!(with(&["--policy", "BELIEF_POLICY_PROFILE=semantic_research"]).is_err());
        assert!(with(&["--document", "again.json"])
            .unwrap_err()
            .contains("once"));
        let options = with(&[
            "--profile",
            "semantic_research",
            "--tier",
            "desktop",
            "--stored-only",
            "--threads",
            "6",
        ])
        .unwrap();
        assert_eq!(options.policy["BELIEF_POLICY_PROFILE"], "semantic_research");
        assert_eq!(options.tier, SemifModelTier::Desktop);
        assert!(options.stored_only);
        assert_eq!(options.threads, Some(6));
    }
}
