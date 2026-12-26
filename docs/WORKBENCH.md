# Evidence workbench

The [GitHub Pages workbench](https://moritzbrantner.github.io/belief-lab/) loads downloadable evidence and judgment JSON, runs the actual Rust explanation pipeline through WebAssembly, and shows admission decisions, beliefs, correlated judgments, and provenance. Files are processed in the browser and are not uploaded. The example selector supports shareable `?example=correlated-evidence` URLs.

Choosing another policy, or switching off a piece of evidence, runs the pipeline again at once. Evidence that is switched off leaves the request together with the records derived from it and every judgment made from it; Rust then decides about the remaining file as about any other. The JSON files, their upload and download, and the structured report are under **For developers: edit the input files**. `web/lib/words.ts` holds the page's words for policies, evidence classes and the reasons Rust reports; a unit test requires them for every committed example.

Examples are deliberately scripted: their scores are not live model predictions. The local `workbench` and `decide` commands execute real models; Pages offers its request file and accepts the saved result for inspection. Raw audio/video extraction remains the producer repositories' responsibility. Upload evidence-interchange JSON, not arbitrary media.

## Run models interactively

```sh
scripts/build-pages.sh      # once, and again after the site changes
cargo run -- workbench
```

Building the site needs [Bun](https://bun.sh), the Rust target `wasm32-unknown-unknown` and `wasm-bindgen-cli` 0.2.130 (see below). Open the complete URL printed by the command. The request is preloaded; select a model and click **Run analysis**. You can edit the request, upload a downloaded request JSON file, inspect scores and source provenance, and download the result. The interface supports English, German, Spanish, light/dark themes, and mobile layouts.

Startup does not acquire models. The first authorized model request prepares the pinned SemIf environment and chosen model, with progress in the terminal. Subsequent requests reuse those resources. Select the explicitly scripted provider to exercise the same pipeline without models or network access.

The server binds only to `127.0.0.1` on an available port. Its session URL carries a random capability in the fragment; POST requests require that token and the exact local origin. The server serves only the built site (`web/out`, or `--site DIR`), bounds uploads to 1 MiB and 15 seconds, and permits one analysis at a time. Without a built site the command says so and only answers requests. Closing the tab does not cancel an in-flight model operation; stop the command with Ctrl+C. The local adapter invokes the same validation, authorization, provider resolution, and execution function as `decide`; it is not a remotely hosted inference service.

## Run a model on a file

From a fresh clone:

```sh
cargo run -- decide examples/decisions/preference.json > result.json
```

This authorizes the request before installing or invoking SemIf. First use downloads the pinned provider and phone-tier model. Later calls reuse them. Progress goes to stderr; stdout contains exactly one JSON result. Open `result.json` in the workbench to inspect it. Change `provider.tier` to `desktop` or `high-memory` to select another pinned model. `examples/decisions/fixture.json` runs the same boundary entirely offline with explicitly simulated scores.

## Build and verify Pages locally

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/build-pages.sh
cd web && bun run preview    # http://localhost:4187/belief-lab/
```

The build writes `web/out`; no generated file is committed. The pages publish the committed files of `fixtures/explain/` and `examples/` for download. The browser tests start their own servers, and one group starts the native workbench with the scripted provider:

```sh
cargo build -p belief-cli
cd web
bunx playwright install chromium
bun run check
bun run test:browser --workers=2
# With a real model (prepares missing resources):
BELIEF_REAL_MODEL=1 bun run test:browser --project=native
```

- `test/browser/journeys.spec.ts` follows a state machine of what a visitor can do through every address, choice, language, reload and step back.
- `test/browser/site.spec.ts` compares every committed `explain` case in the browser with the output the command line is tested against.
- `test/browser/people.spec.ts` covers attribution, history, relationships, context review and project files.
- `test/unit/annotations.test.ts` sends random sequences of edits through the revision builder and has Rust read each result.

CI builds and tests pull requests and deploys `main` after these checks pass.

## Roadmap coverage

- #11: declared ownership in `repository-purpose.json`, strict reference-only imports, offline core, checksum-verified setup, and an intentional Pages workbench. Real producer-owned youtube-corpus and Philosophy Extractor reference exports now run through the actual parser, policy and store in offline native tests and CLI golden cases. The separate multimodal example remains illustrative; this does not implement original-source upload or automatic proposition extraction.
- #13: exact-target model panels, deterministic descriptive summaries, source-family correlation through `panel_bases`, and preservation of all members in store explanations. Panels do not schedule providers or turn votes into probabilities.
- #14: versioned one-decision JSON/stdio command with validation and authorization before provider resolution, stable errors, exact provenance, and offline fixture-provider tests.

Verification convention source revision: `e6acb5310afaf15c0cba24f87108f5f4ad1bedc3`. This records the policy used for this implementation; it does not pin future policy consumption.

Real-provider acceptance (explicitly downloads any missing resources, then executes all three CPU model tiers):

```sh
cargo test -p belief-cli --test real_models -- --ignored --nocapture
```

After setup, repeat with `HF_HUB_OFFLINE=1 PIP_NO_INDEX=1` to verify reuse of the prepared resources. The ordinary workspace test command skips this acceptance test.

## Person-belief comparison on Pages

Open **People** (`/people/`) in the workbench. The prepared `examples/person-attributions/` fixture contains a single scoped proposition, two distinct source-local people, explicit, reported, inferred, and quotation-only observations, exact investigator-supplied passages with offsets, and a three-score separation example. The people disagree, but the report contains **no truth verdict**.

The browser form records a new observation from an already imported evidence reference; it requires a source-local subject, scope, passage and offsets. Confidence (observation) and confidence (person) are separately assessed, conviction is self-reported or inferred, and empty values stay unknown. Recording a new observation invalidates the person's previous overall assessment instead of trusting it on changed evidence. Provenance shows source/producer revisions and the admitted evidence purpose. No JavaScript inference is performed.

This is a prepared-source attribution surface, not a live producer integration or provenance verification service. The excerpt text/offsets are annotations supplied by the user, not independently matched to upstream bytes. The scripted fixture scores are demonstrative, not empirical or calibrated. The old `soft_truth` workbench remains a distinct historical/reference view. Identity linking, full source bundles and missing-source recovery are not implemented yet; saved investigations, project files and investigator-entered context review are described below. Annotation correction, withdrawal and reassessment history are supported as described below.

Person annotations bind to the tuple `(sourceRepository, scopeId, subjectId)`. Identical names or subject tokens from different repositories never implicitly unify; the browser creates separate view records for collisions.

After recording, **Download editable annotations** saves the source-linked annotation JSON (including revisions and manually added observations) for later reimport; **Download comparison** saves the validated Rust report. No account or server-side investigation storage is implied.


## Stance states, conflict and dated history (#37)

Each observation records one of four stance meanings (Atlas Decision 1.4.29): **endorses P**, **endorses not-P**, **explicitly suspends judgment** (`suspends_judgment`, only for an explicit or reported expression and never with a conviction), or **no stance in this passage** (`no_stance`, required for quotations and criticism). Version-1/2 files remain readable: `disputes` reads as endorses not-P and `undetermined` as no stance (owner answer, 2026-10-22).

Observations may carry `expressedAt`, `publishedAt` and `discoveredAt` as `YYYY`, `YYYY-MM` or `YYYY-MM-DD`. Each date keeps the precision the source supports; missing dates stay unknown, and publication cannot precede expression. A coarse date covers an interval, so two dates are ordered only when their intervals do not overlap.

The Rust report derives each person's `assessment_status`:

- `no_stance_evidence`: no attributed observation. This is unknown, not indecision.
- `unassessed`: stance evidence exists without a reviewed assessment.
- `conflicted`: endorses P and endorses not-P from observations whose dates are unknown or may overlap. Both sides are kept and no side is chosen (Decision 1.4.31). A numerical assessment requires `reviewedConflicts`.
- `differs_over_time`: the opposing stances have distinct known dates. This is history, not by itself proof of a change of mind.
- `assessed`: a reviewed documented assessment exists. Any conflict stays visible.

`last_documented` shows the latest dated attributed stance and lists undated observations, which cannot be ordered. The `current_stance` is `unknown` unless an investigator adds an assessment with `timeScope: "current"`, a required `rationale`, cited observations and an optional `asOf` date (Decisions 1.4.25/1.4.27). It is a tentative estimate: it never replaces the documented stance, there is no automatic suggestion, and elapsed time is not treated as evidence. Recording new evidence for a person invalidates both kinds of assessment.


## Several propositions and semantic relationships (#37, Decision 1.4.33)

Adding a second proposition or a relationship on the People page upgrades the annotations to **version 3** (owner answer, 2026-10-22). A version-3 file is a revision history whose snapshots hold `propositions`, `people`, `observations` and `assessments` (each bound to a `propositionId`), and `relationships`. Version-1/2 files stay single-proposition files until then. **Active proposition** selects which proposition is recorded, assessed and compared. Each proposition keeps its own history from the revision that introduced it; propositions are immutable and cannot be removed.

A relationship joins two distinct propositions:

- `kind` is `equivalence` (paraphrase or contextual equivalence), `implication` (from → to only, never the reverse) or `partial_overlap`.
- Each relationship requires a `context` and source-grounded `reasoning`. `confidenceRelation` is optional. `suggestedBy` is `analyst`, `scripted_example` or `model`; a `model` suggestion carries a `receipt` (see below) and no other kind may.
- `review.status` is `suggested`, `accepted` or `rejected`, with an optional note. Accepting or rejecting changes only the review. Changing the claim is a correction under a new id with `supersedes`; the original stays in `relationship_history`.

A relationship never merges propositions or creates, moves or supports a person attribution. An assessment of Q may cite only Q's observations, so "A endorses P" and "P implies Q" never become "A endorses Q".

### Model-suggested relationships (native only)

```sh
cargo run -- suggest-relationships <id>.belief-project.json --tier phone \
  --profile multimodal_research --policy BELIEF_ALLOW_CROSS_SOURCE_JOIN=true --output suggested.json
```

The command reads an exported project (or a saved one from the native data directory) whose annotations are version 3. For every pair of current propositions that no relationship joins yet (including rejected ones), it asks SemIf one question with five options: `equivalence`, `a_implies_b`, `b_implies_a`, `partial_overlap` and `unrelated`. The state holds only the two propositions' wording and scope. The request cites the evidence of both propositions' current observations and passes the normal policy check first; a pair with no observations, or one the policy refuses (for example a cross-source join under `semantic_research`), is skipped and no model is prepared for it.

- `unrelated`, or a selected option scored below `--min-score` (default 0.5), suggests nothing. Absent support leaves the pair unresolved.
- Otherwise one revision (reason from `--reason`) adds each suggestion as `link-N` with `suggestedBy: "model"`, `review.status: "suggested"`, the two scopes as `context`, a reasoning line naming the model and the selected option, and a `receipt`: request id, the propositions asked about as A and B, provider, model and their revisions, runtime, prompt SHA-256, readout, policy profile, evidence ids, all option scores and the selected option.
- The receipt is checked whenever the project is opened: scores must be normalized over exactly those options, the selected option must be the first highest-scored one, the relationship kind and direction must match it, every evidence id must be imported, and a model suggestion has no `confidenceRelation`. Option scores are conditional option probabilities, never relationship confidence.
- Import the output on the People page to review it. The card shows the model, the selected option, every score and the authorized evidence. Accepting or rejecting keeps the receipt; **Correct** creates an analyst relationship that supersedes it.

`--fixture-scores <file>` applies one explicitly simulated score map to every pair for offline use. Context-distinction suggestions are still investigator-entered only.


## Context review (#37, Decision 1.3.4)

When people seem to disagree about P but may mean different things, the investigator flags a **possible context mismatch** in `contextDistinctions` of a version-3 snapshot (owner answers on #37, 2026-10-22: investigator-entered only, no model suggestions yet).

- A distinction names P (`propositionId`), a `dimension` (`time`, `population`, `location`, `condition` or `term_meaning`), the `supportingObservationIds` of P whose passages point to different contexts, `reasoning`, an optional `confidenceDistinction`, and at least two `scopes`. Each scope proposes a new scoped proposition and lists which of P's observations belong to it; unassigned observations stay on P.
- `suggestedBy` and `review` follow the relationship rules. Reviewing changes only the review; changing the claim is a correction under a new id with `supersedes`. A distinction cannot be removed, only rejected or corrected.
- **While suggested**, P's comparison, assessments and any conflict are unchanged. The report lists the distinction in P's `context_review`, and the People page shows “Possible context mismatch under review” with a link to it.
- **Accepting** must happen in a later revision than the suggestion. That revision adds every scoped proposition exactly as suggested and moves each assigned observation as a correction: a new id on the scoped proposition, otherwise identical, with `supersedes` pointing at the original on P. No other correction may cross propositions. P's history keeps the originals, and P's assessments of the moved people become stale (the workbench removes them; they stay in P's history). The report records `accepted_in_revision` and `moved_observations`, and each scoped proposition names the distinction in `scoped_from`. An accepted distinction is final.
- Rejecting moves nothing. Earlier states stay in `context_distinction_history`.

A distinction is neither a proven contradiction nor proof that the sources agree; it never edits producer text or stored historical explanations.


## Saved investigations and project files (#35, slice 1)

The People page keeps several separate investigations (Decisions 1.1.4 and 1.1.6). Each has a name, one or more imported producer **evidence batches**, and its annotation history. Adding evidence imports another batch; a batch reusing an evidence id with different content is refused, and identical records count as already present. The legacy `soft_truth` explain workbench is not part of an investigation (owner answers on #35, 2026-10-22).

- **Pages** saves investigations in the browser (IndexedDB). They never leave the device unless exported.
- **Native:** `cargo run -- workbench [--site web/out] [--data-dir DIR]` prints a second URL, `/belief-lab/people/#token=…`, on stderr. It serves the same built site as Pages. Investigations are saved as `<id>.json` files in the platform data directory (`~/.local/share/belief-lab/investigations/` on Linux) or `--data-dir`. Storage requests need the session token; writes also need the exact origin. A file is written only after the shared Rust rules accept the whole project.
- **Export project** downloads `<id>.belief-project.json` (`belief_investigation_project`, version 1). It holds the investigation's evidence references and its full annotation history, but not original source files: full bundles and source recovery come in the next slice.
- **Import project** replays the file through the same import, policy and attribution rules, so a malformed or tampered file (for example a rewritten earlier revision) is refused and the current state is kept. The import works offline once the page is loaded. If an investigation with the same id is already saved, the user chooses to replace it or to keep both.

The Rust boundary is `belief_cli::project::open_project` (WASM: `open_project_json`). Opening a saved, imported or exported project gives exactly the analysis that its evidence and annotations produce today.


## Attribution revision history

On the People page, provide a **Revision reason** before recording, correcting or withdrawing
an observation, or reassessing a person. **Correct <observation ID>** loads that annotation
into the form; recording creates a new ID with an explicit supersession link. Withdrawal
removes the observation from the current comparison while retaining its earlier passage,
offsets, provenance and assessment in history. These actions invalidate the affected person's
previous confidence. Other source-local people keep their existing assessments.

Use **Reassess person and compare** to record an explicit new assessment with selected
supporting observations, confidence and conflict review. Unknown values stay unknown.
Each current and historical card identifies which observations contribute to its assessment.
An unchanged numerical score can be recorded as a fresh explicit review; a reason by itself
cannot refresh a stale carried-forward assessment.

**Attribution history** opens earlier snapshots, labeled investigator-supplied and not current.
Revision order records changes in annotations or interpretation, not the dates of the person's
expressions or proof of a change of mind. No expression dates, timestamps, truth scores or
authenticated audit history are invented. The original reason for imported version-1 annotations
is labeled unknown rather than attributed to an investigator.

**Download editable annotations** now preserves the ordered revision log. Reimport that file
with the original evidence references, inspect its history, add another revision, and export
again. Invalid file imports leave the current editable annotations and comparison intact.
Manual edits in the advanced editor remain uncommitted input until comparison succeeds.
This transfers annotation history only: complete portable investigations, source recovery,
workspace identity links and cross-investigation comparisons remain in #35–#37.

The version-1 annotation schema remains accepted with its existing report. Version 2 uses
`{"schema":"belief_person_attributions","schemaVersion":2,"revisions":[...]}`.
Each revision has a nonempty `reason` and a full version-1 `document`. Optional
`reassessedPersonIds` marks an explicit review retaining unchanged assessment values;
optional `supersedes` maps each new observation ID to the prior ID it corrects.
Reports contain current `revision`/`revision_reason`, optional current `supersedes`, and
historical `history` entries with revision, reason, people and supersession links.

The Rust comparison validates every snapshot under the supplied evidence and **current**
policy, importing that evidence once per comparison. Earlier snapshots are not independent
historical authorization receipts. Keep the relevant historical evidence references available;
an invalid old snapshot cannot be hidden behind a valid latest one. History requires 1–100
revisions, one unchanged scoped proposition, stable source-person identities and immutable
observation IDs. Corrections need new IDs. Imported history is investigator-supplied and may
have been edited outside Belief Lab; validation does not authenticate its origin or verify
original producer bytes.

Independent preimplementation scenarios and recorded baseline results are in
`docs/acceptance/attribution-history.md`. Rust acceptance runs in the workspace suite; the
real-WASM browser suite covers correction, withdrawal, reassessment, invalid imports and two
round trips of downloaded history, and captures history/correction views under `target/`.
