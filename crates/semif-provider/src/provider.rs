use crate::model::SemifModelPin;
use crate::output::parse_semif_output;
use crate::setup::semif_score_path;
use semantic_decision::{
    AuthorizedDecisionRequest, DecisionEngineError, SemanticDecisionEngine, SemanticDecisionReceipt,
};
use serde_json::json;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use wait_timeout::ChildExt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemifBackend {
    Torch,
    Mlx,
    LlamaCpp {
        gguf: PathBuf,
        threads: Option<usize>,
    },
}

impl SemifBackend {
    pub fn runtime_name(&self) -> &'static str {
        match self {
            Self::Torch => "torch",
            Self::Mlx => "mlx",
            Self::LlamaCpp { .. } => "llamacpp",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemifProvider {
    executable: PathBuf,
    model: SemifModelPin,
    backend: SemifBackend,
}

impl SemifProvider {
    pub fn new(
        executable: impl Into<PathBuf>,
        model: SemifModelPin,
        backend: SemifBackend,
    ) -> Self {
        Self {
            executable: executable.into(),
            model,
            backend,
        }
    }

    pub fn from_bootstrap(
        semif_directory: impl AsRef<Path>,
        model: SemifModelPin,
        backend: SemifBackend,
    ) -> Self {
        Self::new(semif_score_path(semif_directory.as_ref()), model, backend)
    }

    pub fn model(&self) -> SemifModelPin {
        self.model
    }

    pub fn backend(&self) -> &SemifBackend {
        &self.backend
    }

    fn command(&self, mode: &str, input: &Path, output: &Path) -> Command {
        let mut command = Command::new(&self.executable);
        command
            .arg("--mode")
            .arg(mode)
            .arg("--backend")
            .arg(self.backend.runtime_name())
            .arg("--model")
            .arg(self.model.source)
            .arg("--revision")
            .arg(self.model.source_revision)
            .arg("--input")
            .arg(input)
            .arg("--output")
            .arg(output);

        if let SemifBackend::LlamaCpp { gguf, threads } = &self.backend {
            command.env("HF_HUB_OFFLINE", "1").arg("--gguf").arg(gguf);
            if let Some(threads) = threads {
                command.arg("--llama-threads").arg(threads.to_string());
            }
        }

        command
    }
}

impl SemanticDecisionEngine for SemifProvider {
    fn name(&self) -> &'static str {
        "semif"
    }

    fn decide(
        &self,
        authorized: &AuthorizedDecisionRequest,
    ) -> Result<SemanticDecisionReceipt, DecisionEngineError> {
        let mut receipts = self.score("direct", &[authorized])?;
        Ok(receipts.remove(0))
    }

    /// One SemIf process for the whole batch: the model loads once, and consecutive requests
    /// with the same state reuse its prefix (SemIf `serial` mode). SemIf reports that readout in
    /// each result row, so a receipt never claims a fresh direct evaluation it did not get.
    fn decide_all(
        &self,
        requests: &[&AuthorizedDecisionRequest],
    ) -> Result<Vec<SemanticDecisionReceipt>, DecisionEngineError> {
        match requests {
            [] => Ok(Vec::new()),
            [one] => self.decide(one).map(|receipt| vec![receipt]),
            many => self.score("serial", many),
        }
    }
}

impl SemifProvider {
    /// Runs SemIf once over `requests` and returns their receipts in order.
    fn score(
        &self,
        mode: &str,
        requests: &[&AuthorizedDecisionRequest],
    ) -> Result<Vec<SemanticDecisionReceipt>, DecisionEngineError> {
        let exchange = tempfile::Builder::new()
            .prefix("belief-lab-semif-")
            .tempdir()
            .map_err(|error| engine_error("create secure SemIf exchange directory", error))?;
        let input = exchange.path().join("input.jsonl");
        let output = exchange.path().join("output.jsonl");

        let mut input_json = String::new();
        for authorized in requests {
            let request = authorized.request();
            let row = json!({
                "id": request.id(),
                "state": request.state(),
                "question": request.question(),
                "options": request.options().iter().map(|option| {
                    json!({
                        "id": option.id(),
                        "description": option.description(),
                    })
                }).collect::<Vec<_>>(),
            });
            input_json.push_str(
                &serde_json::to_string(&row)
                    .map_err(|error| engine_error("serialize SemIf request", error))?,
            );
            input_json.push('\n');
        }
        fs::write(&input, input_json)
            .map_err(|error| engine_error("write SemIf request", error))?;

        let process = bounded_output(
            &mut self.command(mode, &input, &output),
            execution_limit(requests.len()),
        );
        let process = process.map_err(|error| engine_error("start SemIf", error))?;
        if !process.status.success() {
            return Err(DecisionEngineError::new(format!(
                "SemIf exited with {}: {}",
                process.status,
                String::from_utf8_lossy(&process.stderr).trim()
            )));
        }

        let output_json = fs::read_to_string(&output)
            .map_err(|error| engine_error("read SemIf output", error))?;
        let rows: Vec<&str> = output_json
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        if rows.len() != requests.len() {
            return Err(DecisionEngineError::new(format!(
                "SemIf returned {} results for {} decisions",
                rows.len(),
                requests.len()
            )));
        }
        requests
            .iter()
            .zip(rows)
            .map(|(authorized, row)| {
                parse_semif_output(
                    authorized.request(),
                    self.model,
                    self.backend.runtime_name(),
                    row,
                )
                .map_err(|error| DecisionEngineError::new(error.to_string()))
            })
            .collect()
    }
}

/// Ten minutes to load the model and decide once, plus one minute per further decision.
fn execution_limit(decisions: usize) -> Duration {
    Duration::from_secs(600 + 60 * decisions.saturating_sub(1) as u64)
}

/// Files keep verbose native diagnostics from filling subprocess pipes while waiting.
fn bounded_output(command: &mut Command, limit: Duration) -> std::io::Result<std::process::Output> {
    use std::io::{Seek, SeekFrom};
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut child = command
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .spawn()?;
    let status = match child.wait_timeout(limit) {
        Ok(Some(status)) => status,
        result => {
            // Always reap the child, including wait errors and timeout.
            let kill = child.kill();
            let wait = child.wait();
            kill?;
            wait?;
            return match result {
                Err(error) => Err(error),
                _ => Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "SemIf exceeded its execution limit",
                )),
            };
        }
    };
    stdout.seek(SeekFrom::Start(0))?;
    stderr.seek(SeekFrom::Start(0))?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    stdout.read_to_end(&mut out)?;
    stderr.read_to_end(&mut err)?;
    Ok(std::process::Output {
        status,
        stdout: out,
        stderr: err,
    })
}

fn engine_error(context: &str, error: impl std::fmt::Display) -> DecisionEngineError {
    DecisionEngineError::new(format!("could not {context}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn provider_execution_has_a_finite_deadline() {
        let error = bounded_output(
            Command::new("sh").args(["-c", "exec sleep 5"]),
            Duration::from_millis(20),
        )
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
    }

    #[test]
    fn a_batch_gets_one_minute_per_further_decision() {
        assert_eq!(execution_limit(0), Duration::from_secs(600));
        assert_eq!(execution_limit(1), Duration::from_secs(600));
        assert_eq!(execution_limit(64), Duration::from_secs(600 + 63 * 60));
    }

    #[cfg(unix)]
    mod batches {
        use super::super::*;
        use crate::model::SemifModelTier;
        use belief_core::{
            EntityId, EvidenceClass, EvidenceFamilyId, EvidenceId, EvidencePurpose, EvidenceRef,
            InferenceClass, ProducerRef, Provenance, SourceRef,
        };
        use belief_policy::PolicyConfig;
        use semantic_decision::{DecisionEvidenceUse, DecisionOption, DecisionRequest};
        use std::os::unix::fs::PermissionsExt;

        fn request(id: &str) -> AuthorizedDecisionRequest {
            let evidence = EvidenceRef::new(
                EvidenceId::new("evidence:1").unwrap(),
                Some(EntityId::new("person:alice").unwrap()),
                EvidenceClass::Transcript,
                EvidenceFamilyId::new("family:1").unwrap(),
                None,
                Provenance::new(
                    SourceRef::new("corpus", "video:1", "segment:1", "sha256:source").unwrap(),
                    ProducerRef::new("producer", "commit:1", None, None).unwrap(),
                    [],
                ),
            );
            DecisionRequest::new(
                id,
                serde_json::Value::String("bounded transcript".into()),
                "Does this support the proposition?",
                ["supports", "contradicts", "unknown"]
                    .map(|option| DecisionOption::new(option, option).unwrap())
                    .to_vec(),
                InferenceClass::Descriptive,
                vec![DecisionEvidenceUse::new(
                    evidence,
                    EvidencePurpose::DirectSupport,
                )],
            )
            .unwrap()
            .authorize(
                &PolicyConfig::from_pairs([("BELIEF_POLICY_PROFILE", "semantic_research")])
                    .unwrap(),
            )
            .unwrap()
        }

        /// A stand-in `semif-score`: one result row per request row, naming the mode it was run
        /// in as its readout, and appending that mode to `runs.txt`. `skip` drops that many rows.
        fn fake_semif(directory: &Path, skip: usize) -> SemifProvider {
            let pin = SemifModelTier::Phone.pin();
            let script = directory.join("semif-score");
            let runs = directory.join("runs.txt");
            fs::write(
                &script,
                format!(
                    r#"#!/bin/sh
while [ $# -gt 0 ]; do
  case "$1" in --mode) mode=$2; shift;; --input) input=$2; shift;; --output) output=$2; shift;; esac
  shift
done
echo "$mode" >> '{runs}'
sed -n 's/^{{"id":"\([^"]*\)".*/\1/p' "$input" | tail -n +{first} | while read -r id; do
  printf '{{"id":"%s","option_ids":["supports","contradicts","unknown"],"probabilities":[0.7,0.2,0.1],"prompt_sha256":"abc","model":{{"source":"{source}","revision":"{revision}","gguf":{{"file":"{file}","bytes":{bytes},"sha256":"{sha256}"}}}},"readout":"%s readout"}}\n' "$id" "$mode" >> "$output"
done
"#,
                    runs = runs.display(),
                    first = skip + 1,
                    source = pin.source,
                    revision = pin.source_revision,
                    file = pin.gguf_file,
                    bytes = pin.gguf_bytes,
                    sha256 = pin.gguf_sha256,
                ),
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            SemifProvider::new(
                script,
                pin,
                SemifBackend::LlamaCpp {
                    gguf: directory.join("model.gguf"),
                    threads: Some(2),
                },
            )
        }

        #[test]
        fn a_batch_is_one_serial_run_with_a_receipt_per_request_in_order() {
            let directory = tempfile::tempdir().unwrap();
            let provider = fake_semif(directory.path(), 0);
            let requests = [request("d:1"), request("d:2"), request("d:3")];
            let receipts = provider
                .decide_all(&requests.iter().collect::<Vec<_>>())
                .unwrap();
            assert_eq!(
                receipts
                    .iter()
                    .map(|receipt| (receipt.request_id(), receipt.readout()))
                    .collect::<Vec<_>>(),
                vec![
                    ("d:1", "serial readout"),
                    ("d:2", "serial readout"),
                    ("d:3", "serial readout")
                ]
            );
            // A single decision, alone or as a batch of one, stays a fresh direct evaluation.
            assert_eq!(
                provider.decide(&requests[0]).unwrap().readout(),
                "direct readout"
            );
            assert_eq!(
                provider.decide_all(&[&requests[1]]).unwrap()[0].readout(),
                "direct readout"
            );
            assert!(provider.decide_all(&[]).unwrap().is_empty());
            assert_eq!(
                fs::read_to_string(directory.path().join("runs.txt")).unwrap(),
                "serial\ndirect\ndirect\n"
            );
        }

        #[test]
        fn a_batch_with_a_missing_result_fails_whole() {
            let directory = tempfile::tempdir().unwrap();
            let requests = [request("d:1"), request("d:2"), request("d:3")];
            let error = fake_semif(directory.path(), 1)
                .decide_all(&requests.iter().collect::<Vec<_>>())
                .unwrap_err();
            assert!(
                error.to_string().contains("2 results for 3 decisions"),
                "{error}"
            );
            // No partial result: a single decision whose row is missing fails as well.
            assert!(fake_semif(directory.path(), 1)
                .decide(&requests[0])
                .is_err());
        }
    }
}
