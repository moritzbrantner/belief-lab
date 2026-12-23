//! Attribution proposals from stance decisions, offline: a scripted engine stands in for the
//! model, so every reading in these tests is stated by the test itself (belief-lab#36).
use belief_cli::attribution::{compare, ComparisonInput, ScopedProposition};
use belief_cli::proposal::candidates::{Candidate, SourcePerson};
use belief_cli::proposal::document::{DocumentKind, DocumentSegment, SourceDocument, TimedSpan};
use belief_cli::proposal::stance::{
    statements, Excerpt, ProposalConfig, SourceProvenance, StanceDecision, StanceProposal, View,
    RUBRIC_REVISION,
};
use belief_cli::proposal::{
    propose_attributions, ProposalInput, ProposalRun, StoredDecisionsOnly, DEFAULT_MIN_OPTION_SCORE,
};
use belief_policy::PolicyConfig;
use semantic_decision::{
    AuthorizedDecisionRequest, DecisionEngineError, SemanticDecisionEngine, SemanticDecisionReceipt,
};
use serde_json::json;
use std::cell::RefCell;
use std::collections::BTreeMap;

const NARRATOR: &str =
    "Russell's position is that of an agnostic. Coppiston's position is that of a believer.";
const COPLESTON: &str = "I think the world has an explanation. Why shouldn't one ask for its cause? When Sartre says the world is gratuitous, he has not considered it.";
const RUSSELL: &str =
    "Then God exists. It will not be a statement that has meaning. The world has no explanation.";

fn people() -> Vec<SourcePerson> {
    [
        ("narrator", "Narrator (Russell Square announcer)"),
        ("copleston", "Frederick Copleston"),
        ("russell", "Bertrand Russell"),
    ]
    .into_iter()
    .map(|(id, display_name)| SourcePerson {
        id: id.into(),
        display_name: display_name.into(),
    })
    .collect()
}

fn propositions() -> Vec<ScopedProposition> {
    [
        ("god-exists", "God exists."),
        ("world-explained", "The world has an explanation."),
        ("world-gratuitous", "The world is gratuitous."),
    ]
    .into_iter()
    .map(|(id, text)| ScopedProposition {
        id: id.into(),
        text: text.into(),
        scope: "This debate".into(),
    })
    .collect()
}

/// Three turns, ten seconds each.
fn document() -> SourceDocument {
    let mut text = String::new();
    let mut segments = Vec::new();
    let mut timing = Vec::new();
    for (index, (speaker, words)) in [
        ("narrator", NARRATOR),
        ("copleston", COPLESTON),
        ("russell", RUSSELL),
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            text.push_str("\n\n");
        }
        let start = text.len();
        text.push_str(words);
        segments.push(DocumentSegment {
            id: format!("turn-{:03}", index + 1),
            speaker: Some(speaker.into()),
            start,
            end: text.len(),
        });
        timing.push(TimedSpan {
            start,
            end: text.len(),
            start_seconds: 10.0 * index as f64,
            end_seconds: 10.0 * (index + 1) as f64,
        });
    }
    SourceDocument {
        id: "debate".into(),
        kind: DocumentKind::Transcript,
        language: "en".into(),
        text,
        segments,
        timing,
    }
}

fn candidate(document: &SourceDocument, quote: &str, canonical: &str, cue: &str) -> Candidate {
    let start = document.text.find(quote).unwrap();
    let segment = document
        .segment_containing(start, start + quote.len())
        .unwrap();
    serde_json::from_value(json!({
        "canonicalText": canonical,
        "evidence": {"quote": quote, "start": start, "end": start + quote.len(), "segmentId": segment.id},
        "speaker": segment.speaker,
        "reporting": [],
        "stanceCue": cue,
    }))
    .unwrap()
}

fn candidates(document: &SourceDocument) -> Vec<Candidate> {
    vec![
        // 0: the narrator reports Russell.
        candidate(
            document,
            "Russell's position is that of an agnostic",
            "Russell is an agnostic.",
            "asserted",
        ),
        // 1: the narrator reports Copleston, whose name the transcript misspells.
        candidate(
            document,
            "Coppiston's position is that of a believer",
            "Copleston is a believer.",
            "asserted",
        ),
        // 2: Copleston's own assertion.
        candidate(
            document,
            "the world has an explanation",
            "The world has an explanation.",
            "asserted",
        ),
        // 3: Copleston's rhetorical question.
        candidate(
            document,
            "Why shouldn't one ask for its cause?",
            "One may ask for the cause of the world.",
            "questioned",
        ),
        // 4: Copleston quotes and criticizes Sartre.
        candidate(
            document,
            "Sartre says the world is gratuitous",
            "The world is gratuitous.",
            "asserted",
        ),
        // 5: Russell only supposes.
        candidate(document, "Then God exists", "God exists.", "asserted"),
        // 6: Russell denies.
        candidate(
            document,
            "The world has no explanation",
            "The world has an explanation.",
            "negated",
        ),
    ]
}

fn provenance() -> SourceProvenance {
    SourceProvenance {
        exporter_name: "belief-lab-test".into(),
        exporter_revision: "git:test".into(),
        source_repository: "test-corpus".into(),
        scope_id: "debate-1".into(),
        document_revision: "sha256:document".into(),
        producer_name: "proposition-api".into(),
        producer_revision: "git:producer".into(),
        producer_model: Some("draft-model.gguf".into()),
    }
}

fn policy(profile: &str) -> PolicyConfig {
    PolicyConfig::from_pairs([("BELIEF_POLICY_PROFILE", profile)]).unwrap()
}

/// Reads `candidate|holder|proposition` → (reading, option score); everything else is
/// `unrelated`. Records the ids of every batch it is asked to decide.
#[derive(Default)]
struct Scripted {
    readings: BTreeMap<String, (&'static str, f64)>,
    batches: RefCell<Vec<Vec<String>>>,
}

impl Scripted {
    fn new(readings: &[(&str, &'static str, f64)]) -> Self {
        Self {
            readings: readings
                .iter()
                .map(|(key, reading, score)| ((*key).to_owned(), (*reading, *score)))
                .collect(),
            batches: RefCell::default(),
        }
    }

    fn receipt(&self, request: &AuthorizedDecisionRequest) -> SemanticDecisionReceipt {
        let request = request.request();
        // stance:<document>:e-c<candidate>:<holder>:<proposition>[:alone]
        let parts: Vec<&str> = request.id().split(':').collect();
        let candidate: usize = parts[2].trim_start_matches("e-c").parse().unwrap();
        let key = format!("{candidate}|{}|{}", parts[3], parts[4]);
        // A reading scripted for `…|alone` applies to the statement without its context only.
        let alone = parts
            .get(5)
            .and_then(|view| self.readings.get(&format!("{key}|{view}")));
        let (selected, score) = alone
            .or_else(|| self.readings.get(&key))
            .copied()
            .unwrap_or(("unrelated", 0.96));
        let rest = (1.0 - score) / (request.options().len() - 1) as f64;
        let scores = request
            .options()
            .iter()
            .map(|option| {
                let value = if option.id() == selected { score } else { rest };
                (option.id().to_owned(), value)
            })
            .collect();
        SemanticDecisionReceipt::new(
            request,
            "scripted",
            "scripted:v1",
            "scripted-model",
            "scripted-model:v1",
            "test",
            "prompt-digest",
            "scripted readout",
            scores,
        )
        .unwrap()
    }
}

impl SemanticDecisionEngine for Scripted {
    fn name(&self) -> &'static str {
        "scripted"
    }

    fn decide(
        &self,
        request: &AuthorizedDecisionRequest,
    ) -> Result<SemanticDecisionReceipt, DecisionEngineError> {
        Ok(self.decide_all(&[request])?.remove(0))
    }

    fn decide_all(
        &self,
        requests: &[&AuthorizedDecisionRequest],
    ) -> Result<Vec<SemanticDecisionReceipt>, DecisionEngineError> {
        self.batches.borrow_mut().push(
            requests
                .iter()
                .map(|request| request.request().id().to_owned())
                .collect(),
        );
        Ok(requests
            .iter()
            .map(|request| self.receipt(request))
            .collect())
    }
}

/// The readings a careful reader gives the seven statements.
fn debate_engine() -> Scripted {
    Scripted::new(&[
        ("0|russell|god-exists", "suspends_judgment", 0.95),
        ("0|narrator|god-exists", "mentions", 0.93),
        ("1|copleston|god-exists", "endorses", 0.97),
        ("1|narrator|god-exists", "mentions", 0.93),
        ("2|copleston|world-explained", "endorses", 0.99),
        ("3|copleston|world-explained", "endorses", 0.95),
        ("4|copleston|world-gratuitous", "mentions", 0.94),
        // In context "Then God exists" is only supposed; alone it reads as an assertion.
        ("5|russell|god-exists", "mentions", 0.92),
        ("5|russell|god-exists|alone", "endorses", 0.97),
        // Agreed by both views; the weaker score (alone) counts.
        ("6|russell|world-explained", "endorses_negation", 0.98),
        ("6|russell|world-explained|alone", "endorses_negation", 0.93),
        // A weak reading: proposed by nothing, listed as an abstention.
        ("6|russell|world-gratuitous", "endorses", 0.6),
    ])
}

fn run(
    document: &SourceDocument,
    engine: &dyn SemanticDecisionEngine,
    known: &[StanceDecision],
    policy: &PolicyConfig,
) -> Result<ProposalRun, Box<dyn std::error::Error>> {
    propose_attributions(
        &ProposalInput {
            document,
            people: &people(),
            propositions: &propositions(),
            candidates: &candidates(document),
            provenance: &provenance(),
            policy,
            config: ProposalConfig {
                min_option_score: DEFAULT_MIN_OPTION_SCORE,
            },
        },
        engine,
        "scripted:test",
        known,
        8,
        |_| Ok(()),
    )
}

/// `(person, proposition, stance, kind, via, aboutPerson, attributedStance)` of every proposal.
type Row<'a> = (
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
);

fn rows(proposals: &[StanceProposal]) -> Vec<Row<'_>> {
    proposals
        .iter()
        .map(|proposal| {
            (
                proposal.person.as_str(),
                proposal.proposition.as_str(),
                proposal.stance.as_str(),
                proposal.kind.as_str(),
                proposal.via.as_deref(),
                proposal.about_person.as_deref(),
                proposal.attributed_stance.as_deref(),
            )
        })
        .collect()
}

#[test]
fn statements_read_in_spoken_order_and_name_the_people_they_are_about() {
    let document = document();
    let set = statements(&document, &people(), &candidates(&document));
    assert_eq!(set.statements.len(), 7);

    // The speaker comes first; a named person follows, even under a transcription misspelling.
    let holders = |candidate: usize| -> Vec<(&str, Option<&str>, bool)> {
        set.statements[candidate]
            .holders
            .iter()
            .map(|holder| {
                (
                    holder.person.as_str(),
                    holder.mention.as_deref(),
                    holder.approximate,
                )
            })
            .collect()
    };
    assert_eq!(
        holders(0),
        vec![
            ("narrator", None, false),
            ("russell", Some("russell"), false)
        ]
    );
    assert_eq!(
        holders(1),
        vec![
            ("narrator", None, false),
            ("copleston", Some("coppiston"), true)
        ]
    );
    // "Sartre" is nobody of this investigation, and a role in parentheses is not a name:
    // "Russell Square announcer" does not make the narrator a holder of Russell's statements.
    assert_eq!(holders(4), vec![("copleston", None, false)]);
    assert_eq!(holders(5), vec![("russell", None, false)]);

    // The excerpt: the quoted words are the statement; its whole sentence and the sentences
    // around it (the previous speaker's last ones at the start of a turn) are context.
    assert_eq!(
        set.statements[2].excerpt,
        Excerpt {
            before: vec![format!("Narrator: {NARRATOR}")],
            sentence: Some("I think the world has an explanation.".into()),
            speaker: "Frederick Copleston".into(),
            statement: "the world has an explanation".into(),
            after: vec!["Frederick Copleston: Why shouldn't one ask for its cause? When Sartre says the world is gratuitous, he has not considered it.".into()],
        }
    );
    assert_eq!(
        set.statements[5].excerpt,
        Excerpt {
            before: vec!["Frederick Copleston: Why shouldn't one ask for its cause? When Sartre says the world is gratuitous, he has not considered it.".into()],
            sentence: Some("Then God exists.".into()),
            speaker: "Bertrand Russell".into(),
            statement: "Then God exists".into(),
            after: vec!["Bertrand Russell: It will not be a statement that has meaning. The world has no explanation.".into()],
        }
    );
    // An engine reads the fields in name order: the statement comes last, after its context.
    assert_eq!(
        serde_json::to_value(&set.statements[3].excerpt)
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["after", "before", "speaker", "statement"],
        "a statement that is its whole sentence repeats no sentence"
    );
    // Media time comes from the document's timing table.
    assert!((set.statements[5].seconds.unwrap() - 20.0).abs() < 1e-9);
}

#[test]
fn a_candidate_that_does_not_verify_is_never_decided() {
    let document = document();
    let mut candidates = candidates(&document);
    candidates[2].evidence.as_mut().unwrap().quote = "the world has no explanation".into();
    candidates[5].speaker = Some("copleston".into());
    candidates[6].evidence = None;
    let set = statements(&document, &people(), &candidates);
    let reasons: Vec<(usize, &str)> = set
        .unattributed
        .iter()
        .map(|rejected| (rejected.candidate, rejected.reason.as_str()))
        .collect();
    assert_eq!(
        reasons,
        vec![
            (2, "quote_not_transcript_bytes"),
            (5, "speaker_or_segment_mismatch"),
            (6, "no_evidence"),
        ]
    );
    assert_eq!(set.statements.len(), 4);

    // A speaker who is not a person of the investigation is not decided either.
    let strangers: Vec<SourcePerson> = people().into_iter().skip(1).collect();
    let set = statements(&document, &strangers, &candidates);
    assert!(set
        .unattributed
        .iter()
        .any(|rejected| rejected.reason == "speaker_not_in_investigation"));
}

#[test]
fn readings_map_to_the_attribution_kinds() {
    let document = document();
    let engine = debate_engine();
    let run = run(&document, &engine, &[], &policy("semantic_research")).unwrap();

    assert_eq!(
        rows(&run.proposals.proposals),
        vec![
            // The narrator reports Russell's suspension: the reporter's entry, then the holder's.
            (
                "narrator",
                "god-exists",
                "no_stance",
                "reported_position",
                None,
                Some("russell"),
                Some("suspends_judgment")
            ),
            (
                "russell",
                "god-exists",
                "suspends_judgment",
                "reported_position",
                Some("narrator"),
                None,
                None
            ),
            (
                "narrator",
                "god-exists",
                "no_stance",
                "reported_position",
                None,
                Some("copleston"),
                Some("endorses")
            ),
            (
                "copleston",
                "god-exists",
                "endorses",
                "reported_position",
                Some("narrator"),
                None,
                None
            ),
            // An asserted claim is an explicit endorsement. Copleston's question (candidate 3)
            // proposes nothing, whatever it suggests.
            (
                "copleston",
                "world-explained",
                "endorses",
                "explicit_endorsement",
                None,
                None,
                None
            ),
            // Quoting and criticizing Sartre is no stance of Copleston's.
            (
                "copleston",
                "world-gratuitous",
                "no_stance",
                "quotation_or_criticism",
                None,
                None,
                None
            ),
            (
                "russell",
                "world-explained",
                "endorses_negation",
                "explicit_endorsement",
                None,
                None,
                None
            ),
        ]
    );
    // The narrator's own `mentions` reading adds nothing to a report already proposed.
    assert_eq!(
        run.proposals
            .proposals
            .iter()
            .filter(|proposal| proposal.person == "narrator")
            .count(),
        2
    );
    // Everything else is an abstention with its reason, never an attribution.
    assert_eq!(
        run.proposals
            .abstained
            .iter()
            .map(|abstained| (
                abstained.candidate,
                abstained.proposition.as_str(),
                abstained.selected.as_str(),
                abstained.alone.as_deref(),
                abstained.reason
            ))
            .collect::<Vec<_>>(),
        vec![
            // A question states no position, even when both views read a view into it.
            (
                3,
                "world-explained",
                "endorses",
                Some("endorses"),
                "claim_not_asserted"
            ),
            // The views disagree: the supposition is neither a stance nor a mention.
            (
                5,
                "god-exists",
                "mentions",
                Some("endorses"),
                "context_dependent"
            ),
            (
                6,
                "world-gratuitous",
                "endorses",
                Some("endorses"),
                "weak_reading"
            ),
        ]
    );
    assert!((run.proposals.abstained[2].option_score - 0.6).abs() < 1e-9);
    // Russell's denial is proposed with both views behind it.
    let denial = run.proposals.proposals.last().unwrap();
    assert!(run.decisions.iter().any(|decision| {
        decision.id == format!("{}:alone", denial.decision)
            && decision.view == View::Alone
            && decision.state.get("before").is_none()
            && decision.state.get("after").is_none()
    }));

    // Every proposal names the decision it rests on, and that decision keeps its receipt.
    for proposal in &run.proposals.proposals {
        let decision = run
            .decisions
            .iter()
            .find(|decision| decision.id == proposal.decision)
            .expect("proposal without a stored decision");
        assert_eq!(decision.rubric, RUBRIC_REVISION);
        assert_eq!(decision.provider, "scripted");
        assert_eq!(decision.option_scores.len(), 5);
    }
    // Two views per statement, holder and proposition: (7 speakers + 2 named) × 3 × 2.
    assert_eq!(run.decisions.len(), 54);
}

#[test]
fn the_export_is_an_investigation_belief_lab_accepts_without_confidences() {
    let document = document();
    let run = run(
        &document,
        &debate_engine(),
        &[],
        &policy("semantic_research"),
    )
    .unwrap();
    let investigation = run.investigation.to_string();
    assert!(!investigation.contains("confidence"));
    let report = serde_json::to_value(
        compare(&ComparisonInput {
            evidence_json: &run.evidence.to_string(),
            attributions_json: &investigation,
            policy: BTreeMap::from([("BELIEF_POLICY_PROFILE".into(), "semantic_research".into())]),
        })
        .expect("belief-lab accepts the proposed investigation"),
    )
    .unwrap()
    .to_string();
    assert!(report.contains("reported_position") && report.contains("quotation_or_criticism"));

    // A reported person's evidence is bound to that person and descends from the statement.
    let evidence = run.evidence["evidence"].as_array().unwrap();
    let reported = evidence
        .iter()
        .find(|record| record["id"] == "e-c0000-russell")
        .unwrap();
    assert_eq!(reported["subject"], "russell");
    assert_eq!(reported["parentEvidenceIds"], json!(["e-c0000"]));
    assert_eq!(reported["class"], "transcript");
    assert_eq!(reported["mediaSpan"]["start"]["pts"], 0);
    assert_eq!(reported["producer"]["model"], "draft-model.gguf");
}

#[test]
fn policy_refuses_before_any_decision_is_made() {
    let document = document();
    let engine = debate_engine();
    let error = run(&document, &engine, &[], &policy("observe_only")).unwrap_err();
    assert!(
        error.to_string().contains("transcript"),
        "the refusal names the denied evidence: {error}"
    );
    assert!(engine.batches.borrow().is_empty());
}

#[test]
fn stored_decisions_are_reused_and_stale_ones_are_decided_again() {
    let document = document();
    let first_engine = debate_engine();
    let first = run(&document, &first_engine, &[], &policy("semantic_research")).unwrap();
    // 54 decisions in batches of 8.
    assert_eq!(
        first_engine
            .batches
            .borrow()
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![8, 8, 8, 8, 8, 8, 6]
    );

    // Everything stored: the engine is not asked, and a replay needs no engine at all.
    let idle = debate_engine();
    let again = run(
        &document,
        &idle,
        &first.decisions,
        &policy("semantic_research"),
    )
    .unwrap();
    assert!(idle.batches.borrow().is_empty());
    assert_eq!(again, first);
    let replayed = run(
        &document,
        &StoredDecisionsOnly,
        &first.decisions,
        &policy("semantic_research"),
    )
    .unwrap();
    assert_eq!(replayed, first);

    // A decision made under another rubric, by another engine, or over another excerpt does
    // not answer today's request.
    let mut stale = first.decisions.clone();
    stale[0].rubric = "stance-v0".into();
    stale[1].engine = "scripted:other-model".into();
    stale[2].state = json!({"speaker": "Narrator", "statement": "something else"});
    let partial = debate_engine();
    let rerun = run(&document, &partial, &stale, &policy("semantic_research")).unwrap();
    assert_eq!(partial.batches.borrow().concat().len(), 3);
    assert_eq!(rerun, first);

    // A replay refuses instead of running a model for the missing decisions.
    let error = run(
        &document,
        &StoredDecisionsOnly,
        &first.decisions[1..],
        &policy("semantic_research"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("no stored decision"));
}

#[test]
fn decisions_are_saved_after_every_engine_call() {
    let document = document();
    let mut saved = Vec::new();
    propose_attributions(
        &ProposalInput {
            document: &document,
            people: &people(),
            propositions: &propositions(),
            candidates: &candidates(&document),
            provenance: &provenance(),
            policy: &policy("semantic_research"),
            config: ProposalConfig {
                min_option_score: DEFAULT_MIN_OPTION_SCORE,
            },
        },
        &debate_engine(),
        "scripted:test",
        &[],
        10,
        |decisions| {
            saved.push(decisions.len());
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(saved, vec![10, 20, 30, 40, 50, 54]);
}

/// The second source kind: a prepared written text with one author and no media time goes
/// through the same entry point and yields source-text evidence without a media span.
#[test]
fn a_prepared_text_uses_the_same_path() {
    let text = "Dr. A. A. Lovelace argues that the engine can compose music. I doubt that it can originate anything.";
    let document = SourceDocument {
        id: "essay".into(),
        kind: DocumentKind::Text,
        language: "en".into(),
        text: text.into(),
        segments: vec![DocumentSegment {
            id: "paragraph-001".into(),
            speaker: Some("author".into()),
            start: 0,
            end: text.len(),
        }],
        timing: Vec::new(),
    };
    let people = vec![
        SourcePerson {
            id: "author".into(),
            display_name: "The essay's author".into(),
        },
        SourcePerson {
            id: "lovelace".into(),
            display_name: "Ada Lovelace".into(),
        },
    ];
    let propositions = vec![ScopedProposition {
        id: "engine-originates".into(),
        text: "The engine can originate new work.".into(),
        scope: "The analytical engine".into(),
    }];
    let candidates = vec![
        candidate(
            &document,
            "the engine can compose music",
            "The engine can compose music.",
            "asserted",
        ),
        candidate(
            &document,
            "I doubt that it can originate anything",
            "The engine can originate something.",
            "hedged",
        ),
    ];
    let engine = Scripted::new(&[
        ("0|lovelace|engine-originates", "endorses", 0.94),
        ("1|author|engine-originates", "endorses_negation", 0.91),
    ]);
    let run = propose_attributions(
        &ProposalInput {
            document: &document,
            people: &people,
            propositions: &propositions,
            candidates: &candidates,
            provenance: &provenance(),
            policy: &policy("semantic_research"),
            config: ProposalConfig {
                min_option_score: DEFAULT_MIN_OPTION_SCORE,
            },
        },
        &engine,
        "scripted:test",
        &[],
        8,
        |_| Ok(()),
    )
    .unwrap();

    // "Dr. A. A. Lovelace argues …" is one sentence, not four: a title and initials do not end
    // a sentence.
    assert_eq!(
        run.statements.statements[0].excerpt,
        Excerpt {
            before: Vec::new(),
            sentence: Some("Dr. A. A. Lovelace argues that the engine can compose music.".into()),
            speaker: "The essay's author".into(),
            statement: "the engine can compose music".into(),
            after: vec!["The essay's author: I doubt that it can originate anything.".into()],
        }
    );
    assert_eq!(
        rows(&run.proposals.proposals),
        vec![
            (
                "author",
                "engine-originates",
                "no_stance",
                "reported_position",
                None,
                Some("lovelace"),
                Some("endorses")
            ),
            (
                "lovelace",
                "engine-originates",
                "endorses",
                "reported_position",
                Some("author"),
                None,
                None
            ),
        ]
    );
    // The author's doubt is hedged: it proposes no denial, and never a suspension.
    assert_eq!(
        run.proposals
            .abstained
            .iter()
            .map(|abstained| (abstained.holder.as_str(), abstained.reason))
            .collect::<Vec<_>>(),
        vec![("author", "claim_not_asserted")]
    );
    assert!(run
        .proposals
        .proposals
        .iter()
        .all(|proposal| proposal.seconds.is_none()));
    let evidence = run.evidence["evidence"].as_array().unwrap();
    assert!(evidence
        .iter()
        .all(|record| record["class"] == "source_text" && record.get("mediaSpan").is_none()));
    compare(&ComparisonInput {
        evidence_json: &run.evidence.to_string(),
        attributions_json: &run.investigation.to_string(),
        policy: BTreeMap::from([("BELIEF_POLICY_PROFILE".into(), "semantic_research".into())]),
    })
    .expect("belief-lab accepts the proposed investigation");
}

/// The committed prepared-text example stays a valid input of `belief propose`: every candidate
/// verifies against the essay, and the people it names become holders.
#[test]
fn the_committed_essay_example_verifies() {
    let document: SourceDocument = serde_json::from_str(include_str!(
        "../../../examples/proposals/essay/document.json"
    ))
    .unwrap();
    let candidates: Vec<Candidate> = serde_json::from_value(
        serde_json::from_str::<serde_json::Value>(include_str!(
            "../../../examples/proposals/essay/candidates.json"
        ))
        .unwrap()["candidates"]
            .clone(),
    )
    .unwrap();
    let seed: belief_cli::proposal::InvestigationSeed =
        serde_json::from_str(include_str!("../../../examples/proposals/essay/seed.json")).unwrap();
    let provenance: SourceProvenance = serde_json::from_str(include_str!(
        "../../../examples/proposals/essay/provenance.json"
    ))
    .unwrap();
    assert_eq!(document.kind, DocumentKind::Text);
    assert_eq!(provenance.scope_id, document.id);

    let set = statements(&document, &seed.people, &candidates);
    assert!(set.unattributed.is_empty(), "{:?}", set.unattributed);
    let named = |candidate: usize| -> Vec<&str> {
        set.statements[candidate]
            .holders
            .iter()
            .map(|holder| holder.person.as_str())
            .collect()
    };
    assert_eq!(named(0), ["essayist", "lindqvist"]);
    assert_eq!(named(3), ["essayist", "feld"]);
    assert_eq!(named(4), ["essayist"]);
}
