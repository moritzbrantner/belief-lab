# Attribution proposals from a source

`belief propose` turns one source document, its producer claim candidates and an investigation's people and scoped propositions into **unreviewed person-belief attribution proposals**: who, according to which quoted words, endorses a proposition, endorses its negation, suspends judgment, reports someone else's position, or only mentions it. It implements the owner answers in belief-lab#36 (`Q2`: Belief Lab joins candidates to speakers; `Q3`: a policy-gated semantic decision proposes the stance) for the Atlas Decisions 1.2.2, 1.4.3 and 1.4.29.

A proposal is a suggestion with a decision receipt. It is never a finding that a proposition is true, and never an accepted attribution: the investigator reviews it in the people workbench.

## Pipeline

```text
producer transcript + speaker turns ─┐   (media: audio-analysis ASR, alignment, diarization)
prepared text ───────────────────────┴─> source document ─┐
producer claim candidates (proposition-api) ──────────────┤
investigation people and scoped propositions ─────────────┴─> statements
        policy admission (evidence class, descriptive inference, direct support)
        one semantic decision per statement, holder and proposition
        reading → proposal, or abstention
        belief_evidence_interchange batch + belief_person_attributions investigation
```

All of it is `belief_cli::proposal`: `document` (the speaker join), `candidates` (the producer contract), `stance` (statements, decisions, proposals, export) and the entry point `propose_attributions`, which the CLI, the golden run and the tests all call. A prepared text and a transcribed recording differ only in their document.

### Source document

A document is one text with speaker turns (`segments`, UTF-8 byte ranges with a source-local person id) and, for media, a byte → seconds `timing` table. `kind` is `transcript` (the default) or `text`; it decides the evidence class (`transcript` or `source_text`) and nothing else.

For media, `build_document` is Belief Lab's speaker join on media time. It votes **per sentence over aligned words**: a sentence's speaker is the mapped diarization label that overlaps its words longest, so a transcript segment that spans a speaker change is split where the speakers change. A segment the producer did not align is joined whole, and a sentence no diarization label overlaps has no speaker. Transcription, forced alignment and diarization stay producer truth (`audio-analysis`); the join never edits words or times.

### Statements

A claim candidate becomes a statement only when its quote is exactly the document's bytes, lies inside one speaker turn, and that turn's speaker is the candidate's speaker and a person of the investigation. Everything else is listed as unattributed with its reason.

Each statement carries the **excerpt** a decision reads: the quoted words as `statement`, its whole sentence when the quote is only part of it, and up to two sentences `before` and `after` (the neighbouring speaker's when the statement starts or ends a turn), each prefixed with who says it. Fields serialize in name order, so the statement is the last thing an engine reads before the question.

Its **holders** are the people whose position it may state: the speaker, and every other investigation person the sentence names by a word of their name. A word shared by two people names nobody, a parenthesized role (`Narrator (BBC announcer)`) is not a name, and a word that only resembles a name (a transcription's `Coppiston` for `Copleston`) is an *approximate* mention, recorded as such. Pronouns are never resolved to a person.

### Decisions

Every statement is admitted as an evidence reference (bound to its speaker, with source and producer revisions and its media span) through `ValidatedEvidenceBatch::authorize`, and every decision is an `AuthorizedDecisionRequest` of class `descriptive` using that reference for `direct_support`. A profile that does not allow this refuses the run before any engine is asked (`observe_only` does; `semantic_research` allows it). Policy comes only from `--profile` and `--policy`.

Each statement is read in two **views**: `in_context` (the whole excerpt) and `alone` (the statement and its own sentence, without `before` and `after`). A statement without context has one view. A reading counts only when both views select it. Context alone then cannot put a position into a statement that does not state it (a neighbouring sentence "bleeding" into the judgment), and a supposition that reads as an assertion out of context is not taken for one.

One decision asks what the statement itself says about one holder's position on one proposition, with five readings (rubric `stance-v1`):

| reading | meaning |
| --- | --- |
| `endorses` | according to the statement, the holder holds the proposition to be true |
| `endorses_negation` | … holds it to be false |
| `suspends_judgment` | … is undecided about it |
| `mentions` | the statement brings it up (asks, supposes, quotes, criticizes) without saying what the holder holds |
| `unrelated` | the statement is about something else |

Every decision is stored with its receipt in `stance-decisions.json`: engine, provider and provider revision, model and model revision (with the GGUF digest), runtime, prompt digest, readout, the exact state and question, and all five option scores. The scores are **conditional option probabilities of that engine**. They decide abstention and are never exported as `confidence (observation)`; the investigation's observations carry no confidence at all.

Decisions are saved after every engine call. A rerun decides only requests without a stored answer by the same engine under the same rubric over the same excerpt, and `--stored-only` replays a run without any model (a missing decision is an error, not a silent model call). Another engine's stored decisions stay in the file untouched.

### Engines

| `--engine` | what runs | speed |
| --- | --- | --- |
| `semif` | the pinned SemIf adapter (`semif-provider`), one process per batch in SemIf's prefix-reusing `serial` mode, on the CPU | about 5 s per decision on a loaded 8-core CPU |
| `llama-server` (default) | option-letter readout from a local `llama-server` serving the **same pinned GGUF** (digest verified before the server starts), on the GPU when the installed llama.cpp build has one | on an RTX 3060 Ti about 4 decisions per second with the 4B model and 2 with the 9B model, which that card holds only in part |

Both read the first answer position without sampling text; both use the tiers of `cargo run -- setup` (`--tier`, default `workstation`, Qwen3.5-9B; `high-memory` is the 4B model of SemIf's own ladder). The second engine writes SemIf's own prompt, so both put the same question to the same model, but they are different providers with different readouts and receipts and their scores differ slightly: on the essay example's 42 decisions (see "Run it") they selected the same reading in 41 with the 4B model and produced the same proposals. A decision by one never answers a request for the other. `llama-server` must be on `PATH` for the second engine; Belief Lab starts it on a free loopback port and stops it when the run ends.

Owner decision of 2026-12-23: the `llama-server` engine proposes stance by default. `#36.Q3` had named SemIf; a recording of this size needs about 2 600 decisions, which take hours with SemIf on a CPU, and the readout engine puts SemIf's question to the same pinned model. SemIf stays available with `--engine semif`.

### Proposals

A reading is proposed only when all three hold; otherwise it is listed under `abstained` with its reason. Unknown is a valid outcome.

| condition | abstention reason |
| --- | --- |
| both views select the reading | `context_dependent` |
| the weaker of the two option scores reaches `--min-option-score` (default 0.9) | `weak_reading` |
| for a stance: the producer read the claim as `asserted` or `negated` | `claim_not_asserted` |

The third condition is the owner's stance map (belief-lab#63, 2026-11-04): a claim that is questioned, only supposed or hedged states no position, and a hedge never becomes a suspension. Two independent readers, the claim producer and the stance engine, must both take the statement for an assertion. The first two conditions and the default floor were approved by the owner on 2026-12-23.

| reading | holder | proposal |
| --- | --- | --- |
| a stance | the speaker | that stance as `explicit_endorsement` |
| a stance | another named person | that person gets the stance as `reported_position` `via` the speaker; the speaker gets `no_stance` / `reported_position` about that person |
| `mentions` | the speaker | `no_stance` / `quotation_or_criticism`, unless the same statement already reports someone's position on the proposition |
| `mentions` | another person | nothing: what a statement leaves open about someone is no observation of them |
| `unrelated` | anyone | nothing |

`inferred_belief` is not proposed (owner, 2026-12-23): a belief that a rhetorical question or an argument only implies has no approved rule yet.

The export is an evidence batch plus a `belief_person_attributions` v3 investigation that `belief_cli::attribution::compare` accepts (`belief-lab-report.json` is its output). A reported person's evidence is bound to that person and lists the reporter's statement as its parent.

## Run it

```sh
cargo run --release -- propose \
  --document examples/proposals/essay/document.json \
  --candidates examples/proposals/essay/candidates.json \
  --seed examples/proposals/essay/seed.json \
  --provenance examples/proposals/essay/provenance.json \
  --out target/proposals/essay --profile semantic_research [--engine semif]
```

- `--candidates` is a bare array of proposition-api candidates or a producer result with a `candidates` array. The example's candidates are hand-written in that contract so it needs no extraction model.
- `--seed` holds `people` (`id`, `displayName`) and `propositions` (`id`, `text`, `scope`).
- `--provenance` names the exporter, source repository, scope, the immutable document revision and the candidate producer; it is written into every evidence reference.
- The command prints the proposals per proposition and person and writes `stance-decisions.json`, `stance-proposals.json` (statements, proposals, abstentions), `belief-lab-evidence.json`, `belief-lab-investigation.json` and `belief-lab-report.json`. Load the evidence and investigation files in the [people workbench](WORKBENCH.md).
- Exit 0: proposals written. Exit 2: an input was malformed or the policy refused it (nothing was decided). Exit 1: usage, I/O or engine failure.

`python3 scripts/russell_copleston_stage4.py` runs the same command on the Russell–Copleston recording after transcription and claim drafting, then scores it (README, "Original-source golden test").

## Extend it

- **Another source kind**: produce a `SourceDocument` (a text with segments and, for media, timing) and the producer's candidates. Nothing else changes.
- **Another engine**: implement `semantic_decision::SemanticDecisionEngine` (`decide`, optionally `decide_all` to share work) and give it an engine key. Stored decisions are keyed by engine, so engines can be compared on the same statements.
- **Other wording**: change the reading descriptions or the question in `stance.rs` and bump `RUBRIC_REVISION`; stored decisions of the old rubric are then decided again.

## Limits

- Proposals are only as good as the source text. A transcription that drops a conditional ("but if you say …") leaves a sentence that reads as an assertion, and a diarization error puts a short reply into the other speaker's turn. Neither is corrected here (producer truth).
- A candidate the producer rejects (for example an unverifiable reporting layer) never reaches a decision.
- Sentence boundaries are punctuation-based. Initials such as `F.C.` and a short list of English titles and abbreviations (`Dr.`, `Mr.`, `Prof.`, `e.g.` …) do not end a sentence; other abbreviations do. Boundaries decide which words vote together for a speaker and which context an excerpt shows.
- The decision models are small local models. Their readings shift with context and wording; the stored decisions and the option-score floor sweep of the golden run show how much.
- No conviction, no `confidence (observation)` and no `confidence (person)` is derived.
