//! A second semantic decision engine: option-letter readout from a local `llama-server`.
//!
//! It serves the same pinned GGUF artifacts as the SemIf adapter, on the GPU when the installed
//! llama.cpp build has one, so a batch of decisions takes seconds instead of minutes. It puts
//! the same question to the same model as SemIf does: the prompt is SemIf's direct prompt (its
//! system instruction and its JSON payload, see THIRD_PARTY.md). Only the readout path differs,
//! so it is its own provider with its own receipts: nothing here claims to be SemIf, its scores
//! differ slightly from SemIf's, and they are equally conditional option probabilities, never a
//! confidence.
//!
//! One decision is one forward pass: the chat prompt ends where the model would answer, and the
//! scores are the first-token log-probabilities of the option letters, renormalized over the
//! declared options. No text is sampled.
use semantic_decision::{
    AuthorizedDecisionRequest, DecisionEngineError, SemanticDecisionEngine, SemanticDecisionReceipt,
};
use semif_provider::SemifModelPin;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const LETTERS: &str = "ABCDEFGHIJKLMNOP";
/// Revision of the prompt below; part of every receipt's readout identity.
const PROMPT_REVISION: &str = "semif-direct-prompt-v1";
/// SemIf's direct system instruction, verbatim (MIT, pinned revision in `semif-provider`).
const SYSTEM: &str = "Apply the supplied criterion to the supplied evidence. Choose exactly one listed option. Respond with only its uppercase letter, with no explanation or reasoning.";
/// Tokens whose log-probabilities the server reports for the answer position.
const TOP_TOKENS: usize = 64;

/// How this engine reads a decision out; stored in every receipt. A stored decision with another
/// readout was made by another version of this engine and is not reused.
pub fn readout() -> String {
    format!(
        "{PROMPT_REVISION}: first-token log-probabilities of the option letters among the top {TOP_TOKENS} tokens, renormalized over the options; no sampled text"
    )
}
const START_LIMIT: Duration = Duration::from_secs(180);
const REQUEST_LIMIT: Duration = Duration::from_secs(120);

fn engine_error(context: &str, error: impl std::fmt::Display) -> DecisionEngineError {
    DecisionEngineError::new(format!("llama-server {context}: {error}"))
}

/// One blocking `POST` of a JSON body to a loopback server, HTTP/1.0 so the reply is a single
/// length-delimited body on a connection the server closes.
fn post(address: SocketAddr, path: &str, body: &Value) -> Result<Value, String> {
    let body = body.to_string();
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5))
        .map_err(|error| format!("connect: {error}"))?;
    stream
        .set_read_timeout(Some(REQUEST_LIMIT))
        .and_then(|()| stream.set_write_timeout(Some(REQUEST_LIMIT)))
        .map_err(|error| error.to_string())?;
    write!(
        stream,
        "POST {path} HTTP/1.0\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .map_err(|error| format!("send: {error}"))?;
    let mut reply = Vec::new();
    stream
        .read_to_end(&mut reply)
        .map_err(|error| format!("read: {error}"))?;
    let reply = String::from_utf8(reply).map_err(|error| error.to_string())?;
    let (head, payload) = reply.split_once("\r\n\r\n").ok_or("malformed HTTP reply")?;
    let status = head.lines().next().unwrap_or_default();
    if !status.split(' ').nth(1).is_some_and(|code| code == "200") {
        return Err(format!("{status}: {}", payload.trim()));
    }
    serde_json::from_str(payload).map_err(|error| format!("reply is not JSON: {error}"))
}

/// JSON text as Python's `json.dumps(value, ensure_ascii=False)` writes it (`, ` and `: `
/// separators), which is how SemIf serializes its payload.
fn python_json(value: &Value, out: &mut String) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                python_json(item, out);
            }
            out.push(']');
        }
        Value::Object(fields) => {
            out.push('{');
            for (index, (key, field)) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push_str(": ");
                python_json(field, out);
            }
            out.push('}');
        }
        scalar => out.push_str(&scalar.to_string()),
    }
}

/// The user message of one decision, byte for byte SemIf's direct payload: the bounded state as
/// `evidence`, the question as `criterion`, then the lettered option descriptions.
fn user_message(request: &AuthorizedDecisionRequest) -> String {
    let request = request.request();
    let mut message = String::from("{\"evidence\": ");
    python_json(request.state(), &mut message);
    message.push_str(", \"criterion\": ");
    python_json(&json!(request.question()), &mut message);
    message.push_str(", \"options\": [");
    for (index, (option, letter)) in request.options().iter().zip(LETTERS.chars()).enumerate() {
        if index > 0 {
            message.push_str(", ");
        }
        message.push_str(&format!("{{\"letter\": \"{letter}\", \"description\": "));
        python_json(&json!(option.description()), &mut message);
        message.push('}');
    }
    message.push_str("]}");
    message
}

/// Option scores from the answer position's reported tokens: each option's letter may appear
/// as several tokens (with or without a leading space), whose probabilities add up. A letter
/// outside the reported tokens scores zero; no reported letter at all is an error.
fn option_scores(
    request: &AuthorizedDecisionRequest,
    top_logprobs: &Value,
) -> Result<BTreeMap<String, f64>, String> {
    let options = request.request().options();
    let mut mass = vec![0.0_f64; options.len()];
    for entry in top_logprobs
        .as_array()
        .ok_or("no token log-probabilities")?
    {
        let (Some(token), Some(logprob)) = (entry["token"].as_str(), entry["logprob"].as_f64())
        else {
            continue;
        };
        let mut characters = token.trim().chars();
        if let (Some(letter), None) = (characters.next(), characters.next()) {
            if let Some(index) = LETTERS.find(letter).filter(|index| *index < options.len()) {
                mass[index] += logprob.exp();
            }
        }
    }
    let total: f64 = mass.iter().sum();
    if !(total.is_finite() && total > 0.0) {
        return Err("no option letter among the reported answer tokens".into());
    }
    Ok(options
        .iter()
        .zip(mass)
        .map(|(option, mass)| (option.id().to_owned(), mass / total))
        .collect())
}

/// A decision engine over one already running `llama-server`.
pub struct LlamaReadout {
    address: SocketAddr,
    model: SemifModelPin,
    build: String,
}

impl LlamaReadout {
    /// Connects to a server and checks that it serves exactly the pinned GGUF file name.
    /// The caller verifies that file's digest before starting the server.
    pub fn connect(address: SocketAddr, model: SemifModelPin) -> Result<Self, DecisionEngineError> {
        let properties = get(address, "/props").map_err(|error| engine_error("/props", error))?;
        let served = properties["model_path"].as_str().unwrap_or_default();
        if Path::new(served).file_name().and_then(|name| name.to_str()) != Some(model.gguf_file) {
            return Err(engine_error(
                "model",
                format!("serves {served:?}, expected the pinned {}", model.gguf_file),
            ));
        }
        let build = properties["build_info"]
            .as_str()
            .filter(|build| !build.is_empty())
            .ok_or_else(|| engine_error("/props", "no build_info"))?
            .to_owned();
        Ok(Self {
            address,
            model,
            build,
        })
    }
}

fn get(address: SocketAddr, path: &str) -> Result<Value, String> {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| format!("connect: {error}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| error.to_string())?;
    write!(stream, "GET {path} HTTP/1.0\r\nHost: {address}\r\n\r\n")
        .map_err(|error| format!("send: {error}"))?;
    let mut reply = String::new();
    stream
        .read_to_string(&mut reply)
        .map_err(|error| format!("read: {error}"))?;
    let (head, payload) = reply.split_once("\r\n\r\n").ok_or("malformed HTTP reply")?;
    if !head
        .lines()
        .next()
        .is_some_and(|status| status.contains(" 200"))
    {
        return Err(head.lines().next().unwrap_or_default().to_owned());
    }
    serde_json::from_str(payload).map_err(|error| format!("reply is not JSON: {error}"))
}

impl SemanticDecisionEngine for LlamaReadout {
    fn name(&self) -> &'static str {
        "llama-server"
    }

    fn decide(
        &self,
        request: &AuthorizedDecisionRequest,
    ) -> Result<SemanticDecisionReceipt, DecisionEngineError> {
        let templated = post(
            self.address,
            "/apply-template",
            &json!({
                "messages": [
                    {"role": "system", "content": SYSTEM},
                    {"role": "user", "content": user_message(request)},
                ],
                "chat_template_kwargs": {"enable_thinking": false},
            }),
        )
        .map_err(|error| engine_error("/apply-template", error))?;
        let prompt = templated["prompt"]
            .as_str()
            .ok_or_else(|| engine_error("/apply-template", "no prompt"))?;
        let completion = post(
            self.address,
            "/completion",
            &json!({
                "prompt": prompt,
                "n_predict": 1,
                "n_probs": TOP_TOKENS,
                "post_sampling_probs": false,
                "temperature": 0.0,
                "seed": 0,
                "cache_prompt": true,
            }),
        )
        .map_err(|error| engine_error("/completion", error))?;
        let scores = option_scores(
            request,
            &completion["completion_probabilities"][0]["top_logprobs"],
        )
        .map_err(|error| engine_error("readout", error))?;
        let prompt_sha256: String = Sha256::digest(prompt.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        SemanticDecisionReceipt::new(
            request.request(),
            self.name(),
            format!("llama.cpp:{}", self.build),
            self.model.source,
            format!(
                "{}+gguf-sha256:{}",
                self.model.source_revision, self.model.gguf_sha256
            ),
            "llama-server",
            prompt_sha256,
            readout(),
            scores,
        )
        .map_err(|error| engine_error("receipt", error))
    }
}

/// A `llama-server` this process started for one pinned GGUF and stops when dropped.
pub struct LlamaServer {
    process: Child,
    pub address: SocketAddr,
}

impl LlamaServer {
    /// Starts `llama-server` from `PATH` on a free loopback port and waits until it is healthy.
    /// The number of GPU layers is left to the server, which fits the model to the free device
    /// memory; a model larger than that memory runs partly on the CPU. The server's output goes
    /// to `log`.
    pub fn start(gguf: &Path, log: &Path) -> Result<Self, DecisionEngineError> {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|listener| listener.local_addr())
            .map_err(|error| engine_error("port", error))?
            .port();
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let output = std::fs::File::create(log).map_err(|error| engine_error("log", error))?;
        let errors = output
            .try_clone()
            .map_err(|error| engine_error("log", error))?;
        let process = Command::new("llama-server")
            .arg("-m")
            .arg(gguf)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-c", "8192", "--jinja", "--no-webui"])
            .stdout(Stdio::from(output))
            .stderr(Stdio::from(errors))
            .spawn()
            .map_err(|error| {
                engine_error(
                    "start",
                    format!(
                        "{error} (put a llama.cpp release's llama-server on PATH, or use --engine semif)"
                    ),
                )
            })?;
        let mut server = Self { process, address };
        let started = Instant::now();
        loop {
            if let Some(status) = server
                .process
                .try_wait()
                .map_err(|error| engine_error("start", error))?
            {
                return Err(engine_error(
                    "start",
                    format!("exited with {status}; see {}", log.display()),
                ));
            }
            if get(address, "/health").is_ok_and(|health| health["status"] == "ok") {
                return Ok(server);
            }
            if started.elapsed() > START_LIMIT {
                return Err(engine_error(
                    "start",
                    format!("did not become healthy in time; see {}", log.display()),
                ));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

impl Drop for LlamaServer {
    fn drop(&mut self) {
        // Always reap the child this process started.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use belief_core::{
        EntityId, EvidenceClass, EvidenceFamilyId, EvidenceId, EvidencePurpose, EvidenceRef,
        InferenceClass, ProducerRef, Provenance, SourceRef,
    };
    use belief_policy::PolicyConfig;
    use semantic_decision::{DecisionEvidenceUse, DecisionOption, DecisionRequest};
    use semif_provider::SemifModelTier;
    use std::io::{BufRead, BufReader};

    fn request() -> AuthorizedDecisionRequest {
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
            "decision:1",
            json!({"speaker": "Alice", "statement": "I prefer tea."}),
            "What is Alice's position?",
            ["endorses", "endorses_negation", "unrelated"]
                .map(|option| DecisionOption::new(option, format!("{option}.")).unwrap())
                .to_vec(),
            InferenceClass::Descriptive,
            vec![DecisionEvidenceUse::new(
                evidence,
                EvidencePurpose::DirectSupport,
            )],
        )
        .unwrap()
        .authorize(
            &PolicyConfig::from_pairs([("BELIEF_POLICY_PROFILE", "semantic_research")]).unwrap(),
        )
        .unwrap()
    }

    fn tokens(pairs: &[(&str, f64)]) -> Value {
        json!(pairs
            .iter()
            .map(|(token, probability)| json!({"token": token, "logprob": probability.ln()}))
            .collect::<Vec<_>>())
    }

    #[test]
    fn letters_are_renormalized_over_the_declared_options() {
        // " A" and "A" are the same option; "D" is no option of a three-way decision; "Al" and
        // other text is no letter.
        let scores = option_scores(
            &request(),
            &tokens(&[
                ("A", 0.5),
                (" A", 0.1),
                ("B", 0.2),
                ("D", 0.1),
                ("Al", 0.05),
            ]),
        )
        .unwrap();
        assert!((scores["endorses"] - 0.75).abs() < 1e-9);
        assert!((scores["endorses_negation"] - 0.25).abs() < 1e-9);
        assert_eq!(scores["unrelated"], 0.0, "an unreported letter scores zero");
        assert!((scores.values().sum::<f64>() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn an_answer_without_any_option_letter_is_an_error() {
        assert!(option_scores(&request(), &tokens(&[("Yes", 0.9), ("D", 0.1)])).is_err());
        assert!(option_scores(&request(), &Value::Null).is_err());
    }

    #[test]
    fn the_prompt_carries_the_state_the_question_and_lettered_options() {
        // Exactly what SemIf's `json.dumps(payload, ensure_ascii=False)` writes for this row.
        assert_eq!(
            user_message(&request()),
            r#"{"evidence": {"speaker": "Alice", "statement": "I prefer tea."}, "criterion": "What is Alice's position?", "options": [{"letter": "A", "description": "endorses."}, {"letter": "B", "description": "endorses_negation."}, {"letter": "C", "description": "unrelated."}]}"#
        );
    }

    #[test]
    fn the_payload_is_written_like_python_json() {
        let mut out = String::new();
        python_json(
            &json!({"after": ["Zoë: \"quoted\"\nnext"], "n": 1, "none": null}),
            &mut out,
        );
        assert_eq!(
            out,
            r#"{"after": ["Zoë: \"quoted\"\nnext"], "n": 1, "none": null}"#
        );
    }

    /// A stand-in server: answers each request on its own connection, like `llama-server`.
    fn serve(model_path: &'static str) -> SocketAddr {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
                let mut length = 0;
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line == "\r\n" {
                        break;
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let reply = match path.as_str() {
                    "/props" => json!({"model_path": model_path, "build_info": "b1-test"}),
                    "/apply-template" => {
                        let request: Value = serde_json::from_slice(&body).unwrap();
                        assert_eq!(request["chat_template_kwargs"]["enable_thinking"], false);
                        json!({"prompt": format!("<prompt>{}", request["messages"][1]["content"])})
                    }
                    "/completion" => {
                        let request: Value = serde_json::from_slice(&body).unwrap();
                        assert_eq!(request["n_predict"], 1);
                        json!({"completion_probabilities": [{"top_logprobs": [
                            {"token": "B", "logprob": 0.6_f64.ln()},
                            {"token": "A", "logprob": 0.3_f64.ln()},
                            {"token": "C", "logprob": 0.1_f64.ln()},
                        ]}]})
                    }
                    _ => json!({"error": "not found"}),
                }
                .to_string();
                write!(
                    stream,
                    "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                )
                .unwrap();
            }
        });
        address
    }

    #[test]
    fn a_decision_is_read_from_the_served_model_with_a_full_receipt() {
        let pin = SemifModelTier::HighMemory.pin();
        let address = serve("/models/Qwen_Qwen3.5-4B-Q4_K_M.gguf");
        let engine = LlamaReadout::connect(address, pin).unwrap();
        let receipt = engine.decide(&request()).unwrap();
        assert_eq!(receipt.selected_option(), "endorses_negation");
        assert!((receipt.scores()["endorses"] - 0.3).abs() < 1e-9);
        assert_eq!(receipt.provider(), "llama-server");
        assert_eq!(receipt.provider_revision(), "llama.cpp:b1-test");
        assert_eq!(receipt.model(), pin.source);
        assert!(receipt.model_revision().ends_with(pin.gguf_sha256));
        assert_eq!(receipt.prompt_sha256().len(), 64);
        assert!(receipt.readout().starts_with(PROMPT_REVISION));
    }

    #[test]
    fn a_server_with_another_model_is_refused() {
        let error = LlamaReadout::connect(
            serve("/models/some-other-model.gguf"),
            SemifModelTier::HighMemory.pin(),
        )
        .err()
        .expect("a different model file must be refused");
        assert!(error.to_string().contains("expected the pinned"), "{error}");
    }
}
