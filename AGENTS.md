# Agent Instructions

Provenance-first experiments for turning heterogeneous evidence into explainable beliefs.
Rust workspace with a static Next.js site that runs the same Rust code as WebAssembly; `cargo run` executes a deterministic offline demo of the full evidence → judgment → policy → inference → store → explanation path.

## Read first

- `docs/DECISION_ATLAS.md` is the owner-approved product-intent authority. Preserve its stable Question/Decision IDs; consult it before feature design and never infer owner approval from implemented behavior.
- `README.md`, then the doc for the area you change: `docs/ARCHITECTURE.md`, `docs/POLICY.md`, `docs/EVIDENCE_INTERCHANGE.md`, `docs/SEMANTIC_DECISIONS.md`, `docs/INFERENCE.md`, `docs/STORE.md`, `docs/PROPOSALS.md`.

## Layout

| Crate | Role |
| --- | --- |
| `apps/belief-cli` | Top-level CLI (`cargo run`, `explain`, `decide`, `propose`, `suggest-relationships`, `doctor`, `setup`, `semantic-demo`, `workbench`) and `belief_cli::proposal`, the path from a source document to unreviewed attribution proposals |
| `belief-core` | Evidence, judgments, claims, beliefs, derivations, provenance, score semantics |
| `belief-policy` | Fail-closed authorization over evidence and inference classes |
| `evidence-interchange` | Versioned, policy-admitted references to producer-owned evidence |
| `semantic-decision` | Provider-neutral, policy-gated semantic judgments with receipts |
| `semif-provider` | Pinned local SemIf adapter plus source/model bootstrap |
| `inference-core` | Authorization boundary for inference execution |
| `inference-baseline` | Deterministic, correlation-aware soft-truth reference inference |
| `belief-store` | Explanation, import receipts, transitive invalidation |
| `golden-scoring` | Scores real-model output against owner-approved `fixtures/golden/` expectations |
| `golden-media` (outside the workspace) | Opt-in real-model golden runs over committed source media |

## Commands

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --quiet        # offline demo; CI runs it, must stay green without network or models
scripts/performance.py check   # exact work counts; `update` only after an intended change

# Site (Bun, wasm-bindgen-cli 0.2.130, Rust target wasm32-unknown-unknown)
scripts/build-pages.sh                        # WebAssembly, dependencies and the site in web/out
cd web && bun run check                       # format, lint, types, unit tests, build
cd web && bun run test:browser --workers=2    # desktop, phone and the native workbench

# See what the pipeline does for an input instead of reading the code (offline, deterministic):
cargo run -q -- explain <evidence.json> [--judgments <script.json>] [--profile <name>] \
  [--policy BELIEF_KEY=VALUE]... [--json]
# e.g. cargo run -q -- explain fixtures/explain/semantic-research/evidence.json \
#        --judgments fixtures/explain/semantic-research/judgments.json --profile semantic_research

# Golden outputs for fixtures/explain/<case>/ run in `cargo test --workspace`; after an intended change:
BELIEF_UPDATE_FIXTURES=1 cargo test -p belief-cli --test explain_fixtures   # then review the diff

# Opt-in real-model golden run (outside the workspace; see README "Original-source golden test"):
GOLDEN_PYANNOTE_BUNDLE=<snapshot> cargo test --release --manifest-path crates/golden-media/Cargo.toml -- --ignored --nocapture
```

`explain` exits 0 when it produced an explanation (policy refusals included), 2 when an input was malformed or unsupported (fail-closed), and 1 on usage or I/O errors. It reads no policy from the environment; pass `--profile` and `--policy` explicitly. Add a case directory under `fixtures/explain/` for new behavior (see `docs/GETTING_STARTED.md`).

`cargo run -- setup` / `semantic-demo` download SemIf and a ~639 MB model into `.local/`. Run them when a task needs real semantic scoring; reuse an existing `.local/`.

## Invariants

- Policy is fail-closed. Sensitive-trait inference and real-world identity resolution are not authorized by any shipped profile and must not become enableable through `.env` alone.
- belief-lab does not own detector, ASR, OCR, NER or scene truth; it consumes provenance-preserving references from producer repositories.
- SemIf option scores are conditional option probabilities. Only belief-lab inference produces belief semantics; never relabel one as the other.
- Every judgment keeps provider/model/prompt provenance. SemIf and model revisions stay pinned; a dirty or mismatched environment is refused, not silently accepted.
- The default path (`cargo run`, tests) stays deterministic and offline.

## Shared conventions

General engineering rules (git and merging, commits, testing, ADRs, docs, dependencies, Rust style, …) come from the current `coding-agent-conventions` source; `conventions.json` selects the modules and no copy is kept here. List the rules with `coding-tooling conventions resolve` and read the ones that cover your change before implementing. Rules below are repository-specific additions or exceptions.

## Evidence producers

- Producers are checked out beside this repo: `youtube-corpus`, `audio-analysis`, `visual-analysis`, `nlp-stack`. Fix producer-side defects there and update the reference here (DEP-003); never take over producer truth.

## Done means

- Format, Clippy, `cargo test --workspace`, `cargo run --quiet` and `scripts/performance.py check` pass.
- After a change in `web/` or in what it shows: `bun run check` and `bun run test:browser` pass.
- The relevant `docs/*.md` is updated when semantics or boundaries change.

## Site and workbench

`web/` is a Next.js static export with `@moritzbrantner/ui`, `charts` and `tables`. Use their components instead of own CSS. The framework builds every page; never add an own page build. `cargo run -- workbench` serves the same build from `web/out` and adds local models and file storage.

- Rust decides. TypeScript builds requests and shows reports; it never repeats a policy, inference or attribution rule.
- Pages read committed files (`fixtures/explain/`, `examples/`, `.performance/`) at build time. Never copy a number or an example into `web/`.
- `/`, `/people/` and `/local/` keep their addresses, and `/people.html` keeps forwarding to `/people/`. Evidence and Local model exist in English, German and Spanish, so a new text there needs all three.
- `web/test/journeys/model.ts` describes what a visitor can do. A new page or control needs a line there.
- Label scripted judgments as scripted. A scripted score is never a model result.

See `docs/WORKBENCH.md`.
