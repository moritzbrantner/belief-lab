# Evidence interchange v1 and v2

`belief_evidence_interchange@1` is the import boundary between corpus/analysis systems and `belief-lab`.

It is intentionally a **reference contract**, not a universal media schema.

## Why references instead of copied payloads

Producer repositories remain authoritative for their own data:

- `audio-analysis` owns ASR/speaker outputs;
- `visual-analysis` owns object/OCR/face outputs;
- `scenedetect-rs` owns scene detection;
- `nlp-stack` owns named entities and semantic analysis;
- corpus repositories such as `youtube-corpus` own aligned persistence and stable record identities.

The interchange therefore does not copy transcript text, bounding boxes, embeddings, detector-specific metadata, or semantic graph payloads into a new belief-specific representation.

Each evidence item carries only enough information for `belief-lab` to identify and reason about the evidence safely:

- stable evidence id;
- optional corpus-local subject id;
- evidence class;
- correlation/evidence family;
- exact source repository, scope, record id, and revision;
- exact producer revision plus optional model/config identity;
- optional score with explicit semantics;
- parent evidence ids for derived evidence.

Future evidence-bundle resolvers can retrieve bounded source content when a Jev or other judgment provider actually needs it.

For semantic-map evidence, the referenced object remains scoped to its producer corpus and map revision. A corpus-local concept or semantic region is evidence about what that source material expresses; importing the reference does not promote it to a global concept identity or a world-level truth claim. Cross-source proposition normalization and belief formation remain downstream `belief-lab` responsibilities.

## Document text references

`source_text` identifies producer-owned document text. It is distinct from a speech
`transcript`, `ocr`, metadata, and an investigator's `user_assertion`. Imported source
text does not assert that an author endorses a proposition or that the proposition
is true. Philosophical candidates and extraction-confidence scores remain in their
producer contract; they do not become source text, person-confidence or conviction.

The reference-only envelope carries the same immutable provenance and parentage
as other evidence classes. Text and locators stay in the producer artifact; bounded
excerpts for a judgment are separate inputs. Semantic and multimodal research may
admit these references under their existing purposes; observe-only denies them.
Explicit evidence/purpose restrictions and the non-biometric confirmation rules
apply normally. Older v1 consumers that do not recognize this class fail closed.

## Envelope

A v1 batch uses:

```json
{
  "schema": "belief_evidence_interchange",
  "schemaVersion": 1,
  "exporter": {
    "name": "youtube-corpus",
    "revision": "git:<exact exporter revision>"
  },
  "revision": "<exact batch revision>",
  "evidence": []
}
```

Unknown schema/version combinations are rejected.

The exporter revision is separate from every source and producer revision. This lets a consumer distinguish:

1. the code that exported the batch;
2. the revision of the source record being referenced;
3. the revision/model/configuration that produced that source record.

## Media spans and covering scenes (version 2, #60)

`schemaVersion: 2` is version 1 plus two optional per-reference fields. Version-1 exports keep importing unchanged, and a version-1 document that uses either field is refused.

```json
"mediaSpan": {
  "start": {"pts": 1500, "timebase": {"num": 1, "den": 1000}},
  "end":   {"pts": 4200, "timebase": {"num": 1, "den": 1000}}
},
"sceneIds": ["scene:3", "scene:4"]
```

- `mediaSpan` is a half-open range of the referenced media in the canonical rational media-time wire form (`moenarch-foundation` media-core): `pts` ticks of `num/den` seconds. Timebases must be positive, the start non-negative and strictly before the end, compared exactly across timebases. No derived seconds are stored; the workbench computes seconds for display only.
- `sceneIds` names producer scene records that cover the span (for youtube-corpus, scene evidence from visual-analysis/`scenedetect-core`). They must be unique and non-empty, and they require a `mediaSpan`.
- Belief Lab stores and shows these fields in observation provenance and project files. It never derives a span or detects scenes. youtube-corpus#115 adds them to the corpus export; #61 later uses them to bundle producer-cut scene clips, audio excerpts and keyframes.

## Parentage and ordering

`parentEvidenceIds` records derivation between imported evidence records.

For v1, parent references must be self-contained within the batch. The importer:

- rejects missing parents;
- rejects cycles;
- topologically orders evidence before returning it.

This lets a store insert parents before derived records without guessing about dependency order.

## Score semantics

Imported evidence may currently carry:

- `detector_confidence`;
- `model_confidence`;
- `similarity`.

The importer rejects:

- `soft_truth`;
- `posterior_probability`.

Those are inference-result semantics and may only be created inside `belief-lab` by an inference engine with an authorized request.

A numeric value such as `0.9` therefore cannot silently change meaning when it crosses a repository boundary.

## Policy admission

Parsing and validating a batch does not itself authorize the data for the active process.

A validated batch must be admitted through `belief-policy`. The selected profile controls which evidence classes may enter:

- `semantic_research` rejects face/voice-track references;
- `multimodal_research` still rejects them unless `BELIEF_BIOMETRIC_EVIDENCE=reference_only` is explicitly enabled.

`ValidatedEvidenceBatch::admission` reports the decision for each record: the purposes it is admitted for, and the policy reason for each denied purpose. `authorize` uses the same report. Import stays all-or-nothing: if any record is admissible for no purpose, the whole batch is refused.

Successful admission issues an `EvidenceImportReceipt` containing the policy profile, exporter revision, batch revision, imported evidence ids, and evidence classes.

## Store semantics

`belief-store` accepts an `AuthorizedEvidenceBatch`.

Imports are idempotent:

- importing the same evidence again is a no-op for already-present identical records;
- the import receipt is retained;
- reusing the same evidence id with different provenance or source revision is rejected;
- invalidated evidence is never silently reactivated.

This creates a stable contract for a future PostgreSQL implementation.

## Relationship to other interchange contracts

`philosophy-extractor` already experiments with `source_span_interchange@1` and media-specific evidence structures. Those contracts preserve text/media details for philosophical extraction.

`belief_evidence_interchange@1` is deliberately narrower. An adapter may map those richer contracts into belief evidence references, but `belief-lab` does not copy their domain schemas or become authoritative for them.

The illustrative fixture at `fixtures/evidence-interchange/youtube-multimodal-v1.json`
demonstrates references to transcript, NER, scene, OCR, face-track and voice-track
evidence. It is not real producer compatibility evidence.

`fixtures/evidence-interchange/youtube-corpus-export-v1.json` is an unmodified
producer-owned deterministic transcript export, pinned to youtube-corpus commit
`ae69211c175eb8817f467559a4cb936b7a39de2d`. Its fixture README records its origin
and checksum. The real CLI golden case and `producer_compatibility` integration
test exercise parsing, policy admission, exact reference/receipt storage and
idempotent re-import, entirely offline. No producer payload schemas or algorithms
are copied. `youtube-corpus-export-v2.json` is the producer's current export of the
same fixture (schema version 2, producer commit
`e1730d0dcd901630f4c29842fab7a2b059cb3f6a`) and runs through the same test and its
own CLI golden case, which shows the declared schema version. The companion
`philosophy-extractor-export-v1.json` fixture exercises the producer's real
corpus-core/source-span adapter: representation metadata and source-text segments
retain native document-search IDs/revisions and independent extraction/segmentation
receipts. Its source and checksum are recorded in the fixture README. Philosophical
interpretations and scores stay outside the reference contract.

The v1 envelope and reference records reject unknown fields. Producer payloads such as transcript text, embeddings, bounding boxes, and detector-specific objects must remain in producer-owned data. Bounded content for a semantic decision travels separately as request state with explicit evidence references; it does not extend the evidence interchange schema.
