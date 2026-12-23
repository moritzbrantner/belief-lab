# Belief Lab

Source-grounded investigation of **which people express or hold which beliefs**, without deciding whether the propositions are objectively true. The legacy proposition-level baseline remains available as a separately labeled heuristic, not as an attribution score.

## Compare attributed beliefs

[Open the person-belief comparison](https://moritzbrantner.github.io/belief-lab/people/) to examine who endorses P, endorses not-P, explicitly suspends judgment or has no stance evidence for one scoped proposition, including conflicting and dated statements beside an explicitly uncertain current stance. Several differently worded propositions can be related by reviewable equivalence, one-way implication or partial-overlap suggestions, which never attribute the related proposition to anyone. Investigations are saved in the browser (or on disk by the local workbench) and move between devices as portable project files. The example distinguishes **confidence (observation)**, **confidence (person)**, and **conviction**, shows exact *supplied* source passages plus producer revisions, and leaves unsupported values unknown. You can record a new analyst annotation from an imported producer evidence reference.

This first slice works with prepared `belief_evidence_interchange@1` references and separately supplied excerpts/assessments. It does not fetch or verify the original source text, extract source claims, infer calibrated person confidence, create shared identities, or save complete portable investigations. Annotation revisions can be inspected, corrected, withdrawn and exported with their reasons; these remain investigator-supplied history, not a verified record of changes in a person’s mind. The example's numerical assessments are **scripted**, not independently derived; recording a real annotation marks its assessments as analyst-provided. These boundaries are deliberate pending the fuller work under issues #35–#37. See [Workbench](docs/WORKBENCH.md).

## Propose attributions from a source

`belief propose` reads a source document (a diarized transcript or a prepared text), the producer's claim candidates and an investigation's people and scoped propositions, and proposes **who holds what, according to which quoted words**: endorsements, denials, suspensions, positions reported about someone, and mere mentions. A pinned local model reads every verified statement against every proposition; each reading is stored with its receipt, and anything weak, context-dependent or not asserted is an abstention. The output is an evidence batch and an investigation for the people workbench.

```sh
cargo run --release -- propose \
  --document examples/proposals/essay/document.json \
  --candidates examples/proposals/essay/candidates.json \
  --seed examples/proposals/essay/seed.json \
  --provenance examples/proposals/essay/provenance.json \
  --out target/proposals/essay --profile semantic_research
```

On the 17-minute Russell–Copleston debate this recovers 6 of the 13 owner-approved attributions outright and 3 more in part, with 1 false attribution and the approved no-attribution rule kept; the earlier claim-similarity matcher recovered 2, with 2 false ones and that rule broken ([results](#stage-4-results)). Proposals are unreviewed suggestions, never accepted attributions and never a judgment that a proposition is true. See [Attribution proposals](docs/PROPOSALS.md).

## Try the workbench

[Open the evidence workbench](https://moritzbrantner.github.io/belief-lab/) to load examples or local JSON files and run the Rust policy → inference → explanation pipeline in your browser. Browser examples use scripted judgments and identify that explicitly.

For real model-backed analysis in a local browser UI, run from a fresh clone (needs [Bun](https://bun.sh) and `wasm-bindgen-cli`):

```sh
scripts/build-pages.sh
cargo run -- workbench
```

Open the printed URL, choose a model, and click **Run analysis**. The example is preloaded; the first analysis sets up the pinned provider/model. The [benchmarks page](https://moritzbrantner.github.io/belief-lab/benchmarks/) shows the scored debate run and what a growing investigation costs. See [Workbench and roadmap coverage](docs/WORKBENCH.md) for browser builds, downloadable inputs, and verification.

## Quick start

After cloning the repository, the default command is immediately runnable:

```bash
cargo run
```

That executes a deterministic offline demo of the complete evidence → judgment → policy → inference → store → explanation path. It does **not** require a `.env` file, Python, SemIf, or model weights.

To see what the pipeline does with a given evidence batch, without reading the code:

```bash
cargo run -q -- explain fixtures/explain/semantic-research/evidence.json \
  --judgments fixtures/explain/semantic-research/judgments.json --profile semantic_research
```

Golden outputs for every case in `fixtures/explain/` are checked by `cargo test --workspace`. See [Getting started](docs/GETTING_STARTED.md#explain-an-evidence-batch).

### Original-source golden test (Russell–Copleston, #63)

`fixtures/golden/russell-copleston-1948/` holds the owner-approved expectations and the committed original audio stream. `audio/source.json` records where the audio came from and its digest. `cargo test --workspace` checks those bytes and the scoring code offline. The real-model run is opt-in. It runs real producer code from audio-analysis: Whisper medium (native Candle) with CTC forced alignment for word times, and pyannote community-1 (native ONNX). It scores golden-excerpt recall in the transcript and speaker-turn agreement (overall and per speaker), drafts claim candidates with proposition-api, proposes attributions with `belief propose`, scores them against the approved expectations, and writes a per-stage report to `.local/golden/russell-copleston-1948/report.json`:

**One command** on your workstation (Python 3 standard library; no Python environment to install):

```bash
python3 scripts/russell_copleston_stage4.py --gpu                    # Whisper and the stance decisions on the GPU
python3 scripts/russell_copleston_stage4.py --stance-engine semif   # stance decisions with SemIf on the CPU
```

The stance stage makes about 2 600 decisions for this recording, read by default from the pinned Qwen3.5-9B GGUF through a local `llama-server`: 23 minutes on an RTX 3060 Ti, which holds only part of that model (9 minutes with `--stance-tier high-memory`, the 4B model, which fits). With `--stance-engine semif` on a CPU the same decisions take hours. Decisions are stored after every batch, so an interrupted run resumes.

To run Whisper medium on an NVIDIA GPU (recommended for the first 17-minute audio pass),
use a working CUDA toolkit and NVIDIA driver, then run:

```bash
nvidia-smi
nvcc --version
python3 scripts/russell_copleston_stage4.py --gpu
```

`--gpu` compiles the pinned `audio-analysis` dependency with its `cuda` feature, then
requests CUDA device 0 explicitly. Whisper uses FP16 on CUDA instead of CPU FP32.
It fails if CUDA cannot initialize instead of silently running Whisper on CPU.
The pyannote community-1 ONNX stage still uses its existing runtime; this flag
does not imply GPU acceleration for that stage or subsequent e5/NLI scoring.
The first CUDA build may take several minutes. Later runs reuse the compiled
artifact and cached stage outputs. To run only Stages 1–3 with CUDA:

```bash
cargo test --release --manifest-path crates/golden-media/Cargo.toml \
  --features cuda --test russell_copleston -- --ignored --nocapture
```

The runner validates the committed audio and each saved stage's source/model receipts.
It reuses the transcript and turns (only a run with word alignment), the pinned proposition-api
candidate drafts, and the stored stance decisions of the requested engine when their offline
replay succeeds. Missing stages run in order, never concurrently. It fetches proposition-api
at its **pinned commit** into `.local/producers/` when required, starts its pinned local
`llama-server`, and stops only that server when extraction ends. Interrupted Qwen draft windows
resume from their request-hash cache, and interrupted stance decisions from
`stance-decisions.json`. Re-running with complete inputs performs only the cheap offline replay.

To **require offline-only behavior** (no downloads or model execution), run:

```bash
python3 scripts/russell_copleston_stage4.py --replay-only
```

`--replay-only` scores the proposals in the run directory, which are those of the engine that ran last. `stance-decisions.json` keeps the decisions of every engine that has run. To score another engine's decisions offline, rebuild its proposals with the stage 4b `propose` command below plus `--tier <tier> --stored-only`, then run `stance-golden score`.

A completely fresh checkout contains the original audio but **not** the model weights or
intermediate inference results. The first full run needs Rust/Cargo, Bun, `llama-server` and
the pinned local model bundles from their owning producers. In particular,
`GOLDEN_PYANNOTE_BUNDLE` must point to the approved gated community-1 ONNX snapshot, and
`ORT_DYLIB_PATH` must resolve the compatible ONNX Runtime library if it is not installed in
the default search path. The Qwen3 model can be downloaded using the exact command printed
by proposition-api's `scripts/llama-server.sh --env`; `belief propose` prepares the pinned
stance model itself (`cargo run -- setup high-memory`). The runner fails with the missing
prerequisite instead of substituting heuristics or pretending the acceptance test passed. A new
machine without the gated assets cannot finish solely from a Git checkout. Once they are
prepared, the command is resumable and does not redownload or re-infer on subsequent runs.

When Stage 4 fails its acceptance (a false attribution or a violated no-attribution rule), the
runner still preserves the complete report and diagnostics. It prints the failed acceptance
warning separately from a model/runtime failure.

The individual stages are still available for troubleshooting:

```bash
M=crates/golden-media/Cargo.toml
# Stages 1-3: Whisper medium + pyannote. Persists transcript.json, speaker-turns.json and
# stage4-document.json, so stage 4 re-runs without re-transcribing.
ORT_DYLIB_PATH=/path/to/libonnxruntime.so GOLDEN_PYANNOTE_BUNDLE=/path/to/approved/community-1-onnx-snapshot \
  cargo test --release --manifest-path $M --test russell_copleston -- --ignored --nocapture

# Stage 4a: draft claims with proposition-api (main at the commit pinned in stage4/extract.ts)
# against its pinned Qwen3-8B llama-server; writes stage4-candidates.json.
(cd ../proposition-api && scripts/llama-server.sh) &
eval "$(../proposition-api/scripts/llama-server.sh --env)"
bun crates/golden-media/stage4/extract.ts ../proposition-api .local/golden/russell-copleston-1948

# Stage 4b: stance decisions and proposals with the product command, then the score.
G=fixtures/golden/russell-copleston-1948/expected-beliefs.json; R=.local/golden/russell-copleston-1948
cargo run -p golden-scoring --bin stance-golden -- prepare $G $R   # seed + provenance from the golden file
cargo run --release -- propose --document $R/stage4-document.json --candidates $R/stage4-candidates.json \
  --seed $R/stance-seed.json --provenance $R/stance-provenance.json --out $R \
  --profile semantic_research [--engine semif]
# Replays the stored decisions offline (no model), scores them, and writes the report, summary
# and diagnostics. Exit 3: scored, but the acceptance failed.
cargo run -p golden-scoring --bin stance-golden -- score $G $R

# Optional baseline: the earlier matcher (producer cues + e5 cosine + NLI) on the same document
# and candidates, written under $R/claim-similarity/ (GOLDEN_DOWNLOAD_MODELS=1 fetches the two
# pinned nlp-stack bundles). `--claim-similarity-baseline` on the runner does both steps.
cargo test --release --manifest-path $M --test russell_copleston_stage4 -- --ignored --nocapture
cargo run -p golden-scoring --bin stage4-diagnostics -- $G $R/claim-similarity
```

`crates/golden-media` sits outside the workspace, so ordinary builds never compile the model stacks. CI only resolves it against its lock file (`cargo metadata --locked`), so a dependency update that leaves its producer pins unresolvable fails the pull request; CI neither compiles nor runs it. Run outputs live in `.local/golden/`, not in `target/`, so a build-output cleanup does not delete transcripts, candidates and stored decisions. Whisper medium and the alignment model download on first use. `GOLDEN_THREADS` caps CPU threads (default 4); `--gpu` accelerates Whisper only, `--stance-engine llama-server` the stance decisions. The approved pyannote snapshot is the one audio-analysis's `loadCommunityDiarizationResources` materializes; its two gated PLDA inputs can come from a local Hugging Face cache of the pinned revision (the loader checks every digest).

Stage 4 follows the owner decisions for #63 and #36 (`Q2`: Belief Lab joins candidates to speakers; `Q3`: a policy-gated semantic decision proposes the stance):

- **Document.** The transcript text with one segment per speaker turn. The speaker join votes per sentence over the producer's aligned words: a sentence's speaker is the diarization label that overlaps its words longest, so a transcript segment that spans a speaker change is split where the speakers change (33 turns here; joining whole Whisper segments gave 29 and put, for example, Copleston's question at 831 s into Russell's turn). The label → person mapping is the one-to-one assignment with the most agreement against the golden turns, as in the stage-3 score. A byte offset's time is its aligned word's.
- **Statements.** A candidate is read only when its quote is exactly the transcript bytes at its offsets and its speaker is its turn's speaker.
- **Stance.** `belief propose` ([Attribution proposals](docs/PROPOSALS.md)) asks, for every statement, every person it may be about (its speaker and each golden person it names, tolerating a misspelled "Coppiston") and every golden proposition, which of `endorses`, `endorses_negation`, `suspends_judgment`, `mentions` or `unrelated` the statement shows, once in context and once alone. A stance is proposed only when both readings agree, the weaker option score reaches the floor (0.9), and proposition-api read the claim as `asserted` or `negated` (2026-11-04 stance map: `questioned`, `hedged` and `conditional` state no position). The speaker's own stance is an `explicit_endorsement`; a named person's stance is a `reported_position` `via` the speaker, who gets `no_stance` / `reported_position` with `aboutPerson` and `attributedStance`; a mention is `no_stance` / `quotation_or_criticism`.
- **Scoring.** Each proposal names its proposition, so scoring involves no model: an attribution is a hit when proposition, time (±30 s of `approxSeconds`), person, stance, kind, reporter (`via`/`aboutPerson`/`attributedStance`) and span (half the words of the shorter quote shared) all agree. `no_stance_evidence` entries and `expectedNoAttribution` rules are violated by an attributed stance; for the latter only from the person's own words. A fabricated attribution states a stance on a golden proposition that the golden file does not give that person. The golden file states a report from one side (the reporter's or the reported person's); the other side of that same report is expected, not fabricated.
- **Report.** `stance-decisions.json` (every decision with its receipt and option scores), `stance-proposals.json` (statements, proposals, abstentions with reasons), `attributions-report.json` (every expected entry with its best check, fabrications, and the option-score floor sweep), `attributions-summary.md`, `attributions-diagnostics.md` (for every entry that is not a hit, the decisions about its proposition near its time in both views), and `belief-lab-evidence.json` / `belief-lab-investigation.json` / `belief-lab-report.json` (the proposals as an investigation the people workbench opens).

#### Stage 4 results

Run of 2026-12-23: Whisper medium + wav2vec2 alignment + pyannote community-1 (turn agreement 0.978, golden excerpts found 0.977); proposition-api main `613ba4f`, draft-v4 on Qwen3-8B Q4_K_M (153 candidates, all verified; 2 quotes the draft had re-cased were located, 2 candidates rejected for a reporting cue outside the quote's sentence); stance decisions by the `llama-server` engine with SemIf's prompt (rubric `stance-v1`, 2 656 decisions in two views per model), profile `semantic_research`, floor 0.9.

| run | hit | partial | miss | false attributions | `expectedNoAttribution` held |
|---|---|---|---|---|---|
| claim-similarity matcher, per-segment speaker join (the state before, reproduced the same day on draft-v3 candidates) | 2 | 0 | 11 | 2 | no |
| claim-similarity matcher, word-level speaker join (draft-v3 candidates) | 1 | 0 | 12 | 2 | no |
| stance decisions, Qwen3.5-4B (`high-memory`) | 6 | 2 | 5 | 3 | yes |
| **stance decisions, Qwen3.5-9B (`workstation`, the default)** | **6** | **3** | **4** | **1** | **yes** |

Option-score floor sweep of the stored decisions (`calibration.minOptionScoreSweep`), as hit / partial / miss / false attributions:

| floor | Qwen3.5-4B | Qwen3.5-9B | 9B proposals |
|---|---|---|---|
| 0.50 | 9 / 2 / 2 / 7 (rule violated) | 8 / 4 / 1 / 2 | 203 |
| 0.70 | 7 / 3 / 3 / 3 | 8 / 4 / 1 / 2 | 123 |
| 0.80 | 6 / 4 / 3 / 3 | 7 / 4 / 2 / 2 | 96 |
| **0.90** | 6 / 2 / 5 / 3 | **6 / 3 / 4 / 1** | **62** |
| 0.95 | 5 / 0 / 8 / 2 | 5 / 3 / 5 / 1 | 39 |
| 0.98 | 3 / 0 / 10 / 1 | 5 / 0 / 8 / 0 | 15 |
| 0.99 | 2 / 0 / 11 / 1 | 4 / 0 / 9 / 0 | 10 |

The larger model is the default because it makes fewer false attributions at every floor, keeps the no-attribution rule at every floor, and finds about as many expected attributions; it was chosen on this recording, which is one data point. The floor (0.9) is the default of `belief propose`, approved by the owner on 2026-12-23 together with the agreement of the two views; it is not the best row of this table. The stage still fails its acceptance, which requires no false attribution.

An earlier run of the same day used proposition-api `d3613a0` (draft-v3, 150 candidates). Its outputs were lost when a cleanup removed `target/`, so it cannot be replayed. It scored the same at the default floor with the 9B model (6 / 3 / 4 / 1) and one false attribution fewer with the 4B model (6 / 2 / 5 / 2) and with the 9B model at floors up to 0.85. The additional false attribution comes from one sentence, described below.

What is wrong with the default run, recorded rather than worked around:

- **The false attribution** (181 s): from Copleston's "the totality of objects must have a reason external to itself" the model reads that he denies "The world is gratuitous" (0.98). The approved file gives him no stance on that proposition, only his criticism of Sartre.
- **A second false attribution below the floor** (1019 s): Copleston's "Your general point then, Lord Russell, is that it's illegitimate even to ask the question of the cause of the world" is read as Copleston's own denial (0.88 / 0.89). It is an abstention at 0.9 and a proposal at floors up to 0.85; the 4B model proposes it at the default floor (its third false attribution). proposition-api draft-v4 passes the sentence as Copleston's assertion without a reporting layer; draft-v3 had rejected it because the draft named Copleston as the reported holder.
- **#1** (the narrator on Russell): read as `suspends_judgment` in both views (0.79 / 0.75), below the floor; the partial comes from the narrator's next sentence. **#3** (the narrator on Copleston and provability): the views disagree.
- **#7** (Copleston, "has for me a definite meaning"): the denial has to be inferred; in context the model reads it weakly (0.40), alone not at all.
- **#10** (Copleston, "intrinsically unintelligible apart from the existence of God"): read as `endorses` in both views, but at 0.42 / 0.66.
- **#14** (Copleston on Sartre): read as a mention in both views (0.88 / 0.92), just below the floor.
- **#12** (Russell, "yes, that's my position"): diarization gives these two seconds to Copleston, and proposition-api rejects the candidate because the draft gives it a reporting cue from another sentence. Had it passed, it would count as Copleston's words. The hit is partial because Russell's denial is found in his preceding sentence instead.
- **#13** (Copleston's rhetorical question): proposition-api now drafts it as `questioned`; the model reads it as a mention (0.92 / 0.85), and no rule proposes an `inferred_belief` (owner, 2026-12-23).
- **Transcription:** Whisper drops "but if you say" before "Yes, God is the cause of the world … Then God exists", so the transcript reads as Russell asserting it. The 9B model does not take these for his position; the 4B model takes "Yes, God is the cause of the world" for it (532 s, one of its three false attributions). Its remaining one is Russell's "Certainly the question, does the cause of the world exist, is a question that has meaning" (524 s), read as endorsing that the question of the world's cause is legitimate.

The numbers are from one recording, and the abstention rules were developed on it; the essay example is the only other source the path has run on. Owner decision of 2026-12-23: the `llama-server` engine proposes stance by default (`#36.Q3` had named SemIf). SemIf itself was run end-to-end on the essay and on debate subsets only, because the full run takes hours on a CPU; on the essay's 42 decisions the two engines selected the same reading in 41 with the 4B model and proposed the same attributions.

#### Claim-similarity baseline

The earlier matcher maps proposition-api's stance cues directly (`asserted` → `endorses`, `negated` → `endorses_negation`, the rest → `no_stance`), links a claim to a golden proposition when the multilingual-e5-base cosine of the two texts is at least 0.92, and lets the pinned mDeBERTa NLI preset keep, flip or drop the stance (owner decision 2026-11-04). It stays runnable (`--claim-similarity-baseline`) for comparison. It misses most entries because the golden propositions are abstract paraphrases: e5 does not separate them (golden proposition pairs score 0.749–0.904 against each other), and NLI judges the supporting claims neutral.

For real local semantic scoring:

```bash
cargo run -- doctor
cargo run -- setup
cargo run -- semantic-demo
```

`setup` is retry-safe and idempotent. By default it installs the pinned SemIf revision under `.local/semif` with the CPU `llama.cpp` backend and downloads the phone-tier GGUF (~639 MB) under `.local/models`. A successful installation records the exact SemIf revision and backend beside the checkout. Re-running the command with a matching healthy environment reuses that receipt and skips `pip install`, so already-prepared provider resources can be reused offline. An incomplete environment, stale/corrupt receipt, or backend change is repaired instead. A dirty SemIf checkout is refused rather than silently attributed to the pinned revision.

Optional model tiers are `phone`, `desktop`, `high-memory` and `workstation`:

```bash
cargo run -- setup desktop
cargo run -- semantic-demo desktop
```

See [Getting started](docs/GETTING_STARTED.md) for prerequisites and recovery behavior.

## Architecture

The current foundation separates:

- `belief-core` — evidence, judgments, claims, beliefs, derivations, provenance, and score semantics;
- `belief-policy` — fail-closed authorization over evidence and inference classes;
- `evidence-interchange` — versioned, policy-admitted references to producer-owned evidence;
- `semantic-decision` — provider-neutral, policy-gated semantic judgments with explicit score semantics and receipts;
- `semif-provider` — pinned local SemIf adapter plus source/model bootstrap tooling;
- `inference-core` — the authorization boundary for inference execution;
- `inference-baseline` — deterministic, correlation-aware soft-truth reference inference;
- `belief-store` — explanation, import receipts, and transitive invalidation semantics.

See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), [`docs/POLICY.md`](docs/POLICY.md), [`docs/EVIDENCE_INTERCHANGE.md`](docs/EVIDENCE_INTERCHANGE.md), [`docs/SEMANTIC_DECISIONS.md`](docs/SEMANTIC_DECISIONS.md), [`docs/INFERENCE.md`](docs/INFERENCE.md), and [`docs/STORE.md`](docs/STORE.md).

## Safety-first policy boundary

Configuration is supplied through environment variables. See [`.env.example`](.env.example).

The shipped profiles are deliberately bounded:

- `observe_only` — no inference.
- `semantic_research` — non-biometric semantic evidence and low-risk inference.
- `multimodal_research` — may use producer-owned face/voice track references, corpus-local identity links, and cross-source association only when each is separately enabled.

Sensitive-trait inference and real-world identity resolution are not authorized by any shipped profile. They cannot be enabled by changing `.env` alone.

The policy layer does not own detector, ASR, OCR, NER, or scene truth. Those remain in their producer repositories; `belief-lab` consumes provenance-preserving references downstream.

## Local SemIf

The top-level CLI owns the normal setup flow:

```bash
cargo run -- setup
cargo run -- semantic-demo
```

The lower-level `belief-semif` helper remains available for development, but users do not need to know internal crate names. The adapter pins SemIf and model revisions and stores provider/model/prompt provenance with semantic judgments. SemIf option scores remain conditional option probabilities; only Belief Lab inference may produce belief semantics. See [`docs/SEMANTIC_DECISIONS.md`](docs/SEMANTIC_DECISIONS.md) and [`THIRD_PARTY.md`](THIRD_PARTY.md).

## Validate

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --quiet
```

Validation runs the same format, Clippy, and unit-test commands through a pinned reusable workflow on pull requests and pushes to `main`.
