//! Stance decisions (belief-lab#36.Q3): what one verified statement shows about one person's
//! position on one scoped proposition.
//!
//! 1. [`statements`] verifies producer claim candidates against the document and gives each the
//!    excerpt a decision reads (the statement in spoken order with its neighbours) and the
//!    people whose position it may state: its speaker and every investigation person it names.
//! 2. [`stance_requests`] admits the statements as evidence under the caller's policy and builds
//!    one authorized semantic decision per statement, holder and proposition.
//! 3. [`decide`] runs the decisions the caller has no stored answer for and keeps every receipt.
//! 4. [`propose`] maps the readings to unreviewed attribution proposals, abstaining when the
//!    selected reading is weak.
//!
//! A proposal says what a statement shows about a person's position. It is not a finding that
//! the proposition is true, and the option scores stay conditional option probabilities: they
//! decide whether to abstain, and are never exported as a confidence.
use super::candidates::{words, ByteSpan, Candidate, SourcePerson, UnattributedCandidate};
use super::document::SourceDocument;
use crate::attribution::ScopedProposition;
use belief_core::{EvidencePurpose, EvidenceRef, InferenceClass};
use belief_policy::PolicyConfig;
use evidence_interchange::ValidatedEvidenceBatch;
use semantic_decision::{
    AuthorizedDecisionRequest, DecisionEvidenceUse, DecisionOption, DecisionRequest,
    SemanticDecisionEngine, SemanticDecisionReceipt,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

/// Revision of the question and option wording. A stored decision answers a request only when
/// it was made under the same revision.
pub const RUBRIC_REVISION: &str = "stance-v1";
/// Sentences of context shown on each side of a statement.
const CONTEXT_SENTENCES: usize = 2;
/// A name in a statement matches a person approximately (e.g. a transcription misspelling) at
/// this share of equal characters, for words of at least [`MIN_APPROXIMATE_LETTERS`] letters.
const MIN_NAME_SIMILARITY: f64 = 0.75;
const MIN_APPROXIMATE_LETTERS: usize = 6;
/// Name words shorter than this are too common to identify a person.
const MIN_NAME_LETTERS: usize = 4;

/// What a statement shows about a person's position on a proposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StanceReading {
    Endorses,
    EndorsesNegation,
    SuspendsJudgment,
    /// The statement bears on the proposition without stating the person's position on it.
    Mentions,
    Unrelated,
}

impl StanceReading {
    pub const ALL: [Self; 5] = [
        Self::Endorses,
        Self::EndorsesNegation,
        Self::SuspendsJudgment,
        Self::Mentions,
        Self::Unrelated,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Endorses => "endorses",
            Self::EndorsesNegation => "endorses_negation",
            Self::SuspendsJudgment => "suspends_judgment",
            Self::Mentions => "mentions",
            Self::Unrelated => "unrelated",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|reading| reading.as_str() == value)
    }

    /// The attributed stance this reading states, if it states one.
    fn stance(self) -> Option<&'static str> {
        match self {
            Self::Endorses | Self::EndorsesNegation | Self::SuspendsJudgment => Some(self.as_str()),
            Self::Mentions | Self::Unrelated => None,
        }
    }

    fn description(self, holder: &str) -> String {
        match self {
            Self::Endorses => {
                format!("According to the statement, {holder} holds this to be true.")
            }
            Self::EndorsesNegation => {
                format!("According to the statement, {holder} holds this to be false.")
            }
            Self::SuspendsJudgment => {
                format!("According to the statement, {holder} is undecided about this.")
            }
            Self::Mentions => format!(
                "The statement brings this up (asks, supposes, quotes or criticizes it) without saying what {holder} holds."
            ),
            Self::Unrelated => "The statement is about something else.".to_owned(),
        }
    }
}

fn question(holder: &str, proposition: &ScopedProposition) -> String {
    format!(
        "Judging only what the statement itself says (the rest is context), what is {holder}'s position on the proposition: \"{}\"",
        proposition.text
    )
}

/// Where the source text and its claim candidates come from; written into every evidence
/// reference so a proposal keeps its producer revisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceProvenance {
    pub exporter_name: String,
    pub exporter_revision: String,
    pub source_repository: String,
    pub scope_id: String,
    /// Immutable revision of the document text (e.g. `sha256:<digest>`).
    pub document_revision: String,
    /// Producer of the claim candidates.
    pub producer_name: String,
    pub producer_revision: String,
    #[serde(default)]
    pub producer_model: Option<String>,
}

/// A person whose position a statement may state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holder {
    pub person: String,
    /// The word of the statement that names the person; none for the speaker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention: Option<String>,
    /// The mention only resembles the person's name (e.g. a transcription misspelling).
    pub approximate: bool,
}

/// A verified claim candidate, ready for stance decisions.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    pub candidate: usize,
    pub evidence_id: String,
    pub speaker: String,
    pub segment_id: String,
    pub quote: String,
    pub span: ByteSpan,
    /// Media time of the quote, for a document with timing.
    pub seconds: Option<f64>,
    pub end_seconds: Option<f64>,
    pub canonical_text: String,
    /// The producer's reading of how the claim is presented (asserted, questioned, …).
    pub stance_cue: Option<String>,
    /// The sentence or sentences of the speaker's turn that contain the quote.
    pub sentence: ByteSpan,
    /// The speaker first, then every other investigation person the statement names.
    pub holders: Vec<Holder>,
    /// What a decision reads.
    pub excerpt: Excerpt,
}

/// The bounded state of a stance decision: the quoted statement and the source words around it.
/// Fields serialize in name order, so the statement is the last thing an engine reads before
/// the question and the context stays visibly apart from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Excerpt {
    /// What follows the statement's sentence, each line prefixed with who says it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    /// What precedes the statement's sentence, each line prefixed with who says it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    /// The whole sentence, when the statement is only part of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentence: Option<String>,
    /// Who says the statement.
    pub speaker: String,
    /// The candidate's quote: exactly the source words an observation will cite.
    pub statement: String,
}

impl Excerpt {
    /// The same statement without the sentences around it.
    fn alone(&self) -> Self {
        Self {
            after: Vec::new(),
            before: Vec::new(),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementSet {
    pub candidates: usize,
    pub statements: Vec<Statement>,
    pub unattributed: Vec<UnattributedCandidate>,
}

/// A display name without a parenthesized role, e.g. `Narrator (BBC announcer)` → `Narrator`.
fn plain_name(person: &SourcePerson) -> &str {
    person
        .display_name
        .split('(')
        .next()
        .unwrap_or_default()
        .trim()
}

fn name_of<'a>(people: &'a [SourcePerson], id: Option<&str>) -> &'a str {
    id.and_then(|id| people.iter().find(|person| person.id == id))
        .map(plain_name)
        .filter(|name| !name.is_empty())
        .unwrap_or("Another speaker")
}

/// Verifies every candidate against the document and prepares it for stance decisions.
///
/// A candidate needs a quote that is exactly the document's bytes, inside one speaker turn whose
/// speaker is the candidate's speaker and a person of the investigation.
pub fn statements(
    document: &SourceDocument,
    people: &[SourcePerson],
    candidates: &[Candidate],
) -> StatementSet {
    let mut set = StatementSet {
        candidates: candidates.len(),
        statements: Vec::new(),
        unattributed: Vec::new(),
    };
    for (index, candidate) in candidates.iter().enumerate() {
        match statement(document, people, index, candidate) {
            Ok(statement) => set.statements.push(statement),
            Err(reason) => set.unattributed.push(UnattributedCandidate {
                candidate: index,
                canonical_text: candidate.canonical_text.clone(),
                reason: reason.to_owned(),
            }),
        }
    }
    set
}

fn statement(
    document: &SourceDocument,
    people: &[SourcePerson],
    index: usize,
    candidate: &Candidate,
) -> Result<Statement, &'static str> {
    let evidence = candidate.evidence.as_ref().ok_or("no_evidence")?;
    if evidence.start >= evidence.end || evidence.quote.trim().is_empty() {
        return Err("empty_evidence");
    }
    if document.text.get(evidence.start..evidence.end) != Some(evidence.quote.as_str()) {
        return Err("quote_not_transcript_bytes");
    }
    let position = document
        .segments
        .iter()
        .position(|segment| evidence.start >= segment.start && evidence.end <= segment.end)
        .ok_or("speaker_or_segment_mismatch")?;
    let segment = &document.segments[position];
    let speaker = match (&segment.speaker, &candidate.speaker) {
        (Some(turn), Some(claimed))
            if turn == claimed && evidence.segment_id.as_deref() == Some(segment.id.as_str()) =>
        {
            turn
        }
        _ => return Err("speaker_or_segment_mismatch"),
    };
    if !people.iter().any(|person| &person.id == speaker) {
        return Err("speaker_not_in_investigation");
    }

    let sentences = sentence_spans(&document.text, segment.start, segment.end);
    let covering: Vec<usize> = sentences
        .iter()
        .enumerate()
        .filter(|(_, span)| span.start < evidence.end && span.end > evidence.start)
        .map(|(index, _)| index)
        .collect();
    let (Some(&first), Some(&last)) = (covering.first(), covering.last()) else {
        return Err("empty_evidence");
    };
    let sentence = ByteSpan {
        start: sentences[first].start,
        end: sentences[last].end,
    };
    let text_of = |spans: &[ByteSpan]| -> Option<String> {
        let (first, last) = (spans.first()?, spans.last()?);
        Some(document.text[first.start..last.end].to_owned())
    };
    let speaker_name = name_of(people, Some(speaker));
    let mut before = Vec::new();
    let preceding = &sentences[first.saturating_sub(CONTEXT_SENTENCES)..first];
    if preceding.len() < CONTEXT_SENTENCES && position > 0 {
        let previous = &document.segments[position - 1];
        let spans = sentence_spans(&document.text, previous.start, previous.end);
        if let Some(text) = text_of(&spans[spans.len().saturating_sub(CONTEXT_SENTENCES)..]) {
            let name = name_of(people, previous.speaker.as_deref());
            before.push(format!("{name}: {text}"));
        }
    }
    if let Some(text) = text_of(preceding) {
        before.push(format!("{speaker_name}: {text}"));
    }
    let mut after = Vec::new();
    let following = &sentences[last + 1..sentences.len().min(last + 1 + CONTEXT_SENTENCES)];
    if let Some(text) = text_of(following) {
        after.push(format!("{speaker_name}: {text}"));
    }
    if following.len() < CONTEXT_SENTENCES {
        if let Some(next) = document.segments.get(position + 1) {
            let spans = sentence_spans(&document.text, next.start, next.end);
            if let Some(text) = text_of(&spans[..spans.len().min(CONTEXT_SENTENCES)]) {
                let name = name_of(people, next.speaker.as_deref());
                after.push(format!("{name}: {text}"));
            }
        }
    }
    let sentence_text = &document.text[sentence.start..sentence.end];
    let excerpt = Excerpt {
        after,
        before,
        sentence: (sentence_text.trim() != evidence.quote.trim()).then(|| sentence_text.to_owned()),
        speaker: speaker_name.to_owned(),
        statement: evidence.quote.clone(),
    };

    let mut holders = vec![Holder {
        person: speaker.clone(),
        mention: None,
        approximate: false,
    }];
    // A person named anywhere in the sentence may be the one the quoted words are about.
    holders.extend(named_people(sentence_text, speaker, people));
    Ok(Statement {
        candidate: index,
        evidence_id: format!("e-c{index:04}"),
        speaker: speaker.clone(),
        segment_id: segment.id.clone(),
        quote: evidence.quote.clone(),
        span: ByteSpan {
            start: evidence.start,
            end: evidence.end,
        },
        seconds: document.seconds_at(evidence.start),
        end_seconds: document.seconds_at(evidence.end.saturating_sub(1)),
        canonical_text: candidate.canonical_text.clone(),
        stance_cue: candidate.stance_cue.clone(),
        sentence,
        holders,
        excerpt,
    })
}

/// Byte spans of the sentences in `text[start..end]`. A sentence ends at `.`, `?` or `!` before
/// whitespace, except after initials such as `F.C.` or `T.` (which would split a name).
fn sentence_spans(text: &str, start: usize, end: usize) -> Vec<ByteSpan> {
    let body = &text[start..end];
    let mut spans = Vec::new();
    let mut open = 0;
    let mut characters = body.char_indices().peekable();
    while let Some((offset, character)) = characters.next() {
        let Some(&(next_offset, next)) = characters.peek() else {
            break;
        };
        if !matches!(character, '.' | '?' | '!') || !next.is_whitespace() {
            continue;
        }
        let word = body[open..offset]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default();
        let initials = character == '.'
            && !word.is_empty()
            && word.chars().count() <= 5
            && word
                .split('.')
                .all(|part| part.chars().count() == 1 && part.chars().all(char::is_uppercase));
        if initials {
            continue;
        }
        spans.push(ByteSpan {
            start: start + open,
            end: start + next_offset,
        });
        open = next_offset + body[next_offset..].len() - body[next_offset..].trim_start().len();
        while characters.peek().is_some_and(|(at, _)| *at < open) {
            characters.next();
        }
    }
    if open < body.len() {
        spans.push(ByteSpan {
            start: start + open,
            end,
        });
    }
    spans
}

/// Every investigation person other than the speaker that the statement names by a word of
/// their name or id. A word shared by two people names nobody, and a word that only resembles a
/// name is an approximate mention.
fn named_people(statement: &str, speaker: &str, people: &[SourcePerson]) -> Vec<Holder> {
    let names: Vec<(&SourcePerson, Vec<String>)> = people
        .iter()
        .map(|person| {
            let mut tokens = words(plain_name(person));
            tokens.push(person.id.to_lowercase());
            tokens.retain(|token| token.chars().count() >= MIN_NAME_LETTERS);
            (person, tokens)
        })
        .collect();
    let owners = |token: &str| {
        names
            .iter()
            .filter(|(_, tokens)| tokens.iter().any(|candidate| candidate == token))
            .count()
    };
    let spoken: Vec<String> = words(statement)
        .into_iter()
        .map(|word| word.trim_end_matches("'s").to_owned())
        .collect();
    let mut holders = Vec::new();
    for (person, tokens) in &names {
        if person.id == speaker {
            continue;
        }
        let tokens: Vec<&String> = tokens.iter().filter(|token| owners(token) == 1).collect();
        let exact = spoken.iter().find(|word| tokens.contains(word));
        let approximate = || {
            spoken.iter().find(|word| {
                tokens.iter().any(|token| resembles(word, token))
                    // The word must not resemble another person's name as well.
                    && !names.iter().any(|(other, others)| {
                        other.id != person.id && others.iter().any(|token| resembles(word, token))
                    })
            })
        };
        if let Some(mention) = exact {
            holders.push(Holder {
                person: person.id.clone(),
                mention: Some(mention.clone()),
                approximate: false,
            });
        } else if let Some(mention) = approximate() {
            holders.push(Holder {
                person: person.id.clone(),
                mention: Some(mention.clone()),
                approximate: true,
            });
        }
    }
    holders
}

/// Two words of at least [`MIN_APPROXIMATE_LETTERS`] letters that start alike and differ in at
/// most a quarter of their letters.
fn resembles(word: &str, name: &str) -> bool {
    let (word, name): (Vec<char>, Vec<char>) = (word.chars().collect(), name.chars().collect());
    if word.len().min(name.len()) < MIN_APPROXIMATE_LETTERS || word.first() != name.first() {
        return false;
    }
    let mut row: Vec<usize> = (0..=name.len()).collect();
    for (i, a) in word.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, b) in name.iter().enumerate() {
            let substitution = diagonal + usize::from(a != b);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    let distance = row[name.len()] as f64;
    1.0 - distance / word.len().max(name.len()) as f64 >= MIN_NAME_SIMILARITY
}

// ---------------------------------------------------------------------------------------------
// Evidence and decision requests
// ---------------------------------------------------------------------------------------------

fn media_span(statement: &Statement) -> Option<Value> {
    let start = (statement.seconds? * 1000.0).round().max(0.0) as i64;
    let end = ((statement.end_seconds.unwrap_or(statement.seconds?) * 1000.0).round() as i64)
        .max(start + 1);
    Some(json!({
        "start": {"pts": start, "timebase": {"num": 1, "den": 1000}},
        "end": {"pts": end, "timebase": {"num": 1, "den": 1000}},
    }))
}

/// One evidence-interchange reference to a statement, bound to `subject`.
fn evidence_record(
    document: &SourceDocument,
    statement: &Statement,
    provenance: &SourceProvenance,
    id: &str,
    subject: &str,
    parents: &[&str],
) -> Value {
    let mut record = json!({
        "id": id,
        "subject": subject,
        "class": document.kind.evidence_class(),
        "familyId": format!("{}:candidate-{}", provenance.scope_id, statement.candidate),
        "source": {
            "repository": provenance.source_repository,
            "scopeId": provenance.scope_id,
            "recordId": format!(
                "{}:bytes-{}-{}", statement.segment_id, statement.span.start, statement.span.end
            ),
            "revision": provenance.document_revision,
        },
        "producer": {
            "name": provenance.producer_name,
            "revision": provenance.producer_revision,
        },
        "parentEvidenceIds": parents,
    });
    if let Some(model) = &provenance.producer_model {
        record["producer"]["model"] = json!(model);
    }
    if let Some(span) = media_span(statement) {
        record["mediaSpan"] = span;
    }
    record
}

fn evidence_batch(provenance: &SourceProvenance, evidence: Vec<Value>) -> Value {
    json!({
        "schema": "belief_evidence_interchange",
        "schemaVersion": 2,
        "exporter": {"name": provenance.exporter_name, "revision": provenance.exporter_revision},
        "revision": provenance.document_revision,
        "evidence": evidence,
    })
}

/// One authorized stance decision.
#[derive(Debug, Clone)]
pub struct StanceRequest {
    /// Index into [`StatementSet::statements`].
    pub statement: usize,
    pub holder: String,
    pub proposition: String,
    pub view: View,
    pub request: AuthorizedDecisionRequest,
}

/// How much of the source a decision sees. A reading is proposed only when both views of a
/// statement select it, so it rests on the quoted words and survives their context: context
/// alone cannot put a position into a statement that does not state it, and a supposition that
/// reads as an assertion out of context is not taken for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// The statement with the sentences around it.
    #[default]
    InContext,
    /// The statement and its own sentence only.
    Alone,
}

impl View {
    fn id_suffix(self) -> &'static str {
        match self {
            Self::InContext => "",
            Self::Alone => ":alone",
        }
    }
}

/// Admits every statement as evidence under `policy` and builds the authorized decisions: per
/// statement, holder and proposition one in context and, when the statement has context, one
/// alone. Requests of one statement and view are consecutive and share their state, so an
/// engine can reuse it. Fails closed: a policy denial yields no requests.
pub fn stance_requests(
    document: &SourceDocument,
    people: &[SourcePerson],
    propositions: &[ScopedProposition],
    set: &StatementSet,
    provenance: &SourceProvenance,
    policy: &PolicyConfig,
) -> Result<Vec<StanceRequest>, Box<dyn Error>> {
    if set.statements.is_empty() || propositions.is_empty() {
        return Ok(Vec::new());
    }
    let records = set
        .statements
        .iter()
        .map(|statement| {
            evidence_record(
                document,
                statement,
                provenance,
                &statement.evidence_id,
                &statement.speaker,
                &[],
            )
        })
        .collect();
    let batch =
        ValidatedEvidenceBatch::parse_json(&evidence_batch(provenance, records).to_string())?
            .authorize(policy)?;
    let admitted: BTreeMap<&str, &EvidenceRef> = batch
        .evidence()
        .iter()
        .map(|evidence| (evidence.id.as_str(), evidence))
        .collect();

    let mut requests = Vec::new();
    for (index, statement) in set.statements.iter().enumerate() {
        let evidence = admitted
            .get(statement.evidence_id.as_str())
            .ok_or("statement evidence was not admitted")?;
        let alone = statement.excerpt.alone();
        // A statement without context has one view; otherwise it is read in context and alone.
        let views = [
            Some((View::InContext, &statement.excerpt)),
            (alone != statement.excerpt).then_some((View::Alone, &alone)),
        ];
        for (view, excerpt) in views.into_iter().flatten() {
            let state = serde_json::to_value(excerpt)?;
            for holder in &statement.holders {
                let holder_name = name_of(people, Some(&holder.person));
                for proposition in propositions {
                    let options = StanceReading::ALL
                        .into_iter()
                        .map(|reading| {
                            DecisionOption::new(reading.as_str(), reading.description(holder_name))
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    let request = DecisionRequest::new(
                        format!(
                            "stance:{}:{}:{}:{}{}",
                            document.id,
                            statement.evidence_id,
                            holder.person,
                            proposition.id,
                            view.id_suffix()
                        ),
                        state.clone(),
                        question(holder_name, proposition),
                        options,
                        InferenceClass::Descriptive,
                        vec![DecisionEvidenceUse::new(
                            (*evidence).clone(),
                            EvidencePurpose::DirectSupport,
                        )],
                    )?
                    .authorize(policy)?;
                    requests.push(StanceRequest {
                        statement: index,
                        holder: holder.person.clone(),
                        proposition: proposition.id.clone(),
                        view,
                        request,
                    });
                }
            }
        }
    }
    Ok(requests)
}

// ---------------------------------------------------------------------------------------------
// Decisions
// ---------------------------------------------------------------------------------------------

/// One stance decision with its receipt, as stored beside a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StanceDecision {
    pub id: String,
    pub candidate: usize,
    pub holder: String,
    pub proposition: String,
    /// Whether the engine saw the statement in context or alone.
    #[serde(default)]
    pub view: View,
    pub rubric: String,
    /// The caller's name for the engine and model that decided (e.g. `semif:high-memory`).
    pub engine: String,
    pub state: Value,
    pub question: String,
    pub provider: String,
    pub provider_revision: String,
    pub model: String,
    pub model_revision: String,
    pub runtime: String,
    pub prompt_sha256: String,
    pub readout: String,
    /// The engine's conditional option probabilities. Never a confidence about the person.
    pub option_scores: BTreeMap<String, f64>,
    pub selected: String,
}

impl StanceDecision {
    fn new(
        request: &StanceRequest,
        candidate: usize,
        engine: &str,
        receipt: &SemanticDecisionReceipt,
    ) -> Self {
        Self {
            id: receipt.request_id().to_owned(),
            candidate,
            holder: request.holder.clone(),
            proposition: request.proposition.clone(),
            view: request.view,
            rubric: RUBRIC_REVISION.to_owned(),
            engine: engine.to_owned(),
            state: receipt.request().state().clone(),
            question: receipt.request().question().to_owned(),
            provider: receipt.provider().to_owned(),
            provider_revision: receipt.provider_revision().to_owned(),
            model: receipt.model().to_owned(),
            model_revision: receipt.model_revision().to_owned(),
            runtime: receipt.runtime().to_owned(),
            prompt_sha256: receipt.prompt_sha256().to_owned(),
            readout: receipt.readout().to_owned(),
            option_scores: receipt.scores().clone(),
            selected: receipt.selected_option().to_owned(),
        }
    }

    /// The stored decision answers exactly this request, by this engine, under this rubric.
    fn answers(&self, request: &StanceRequest, engine: &str) -> bool {
        let wanted = request.request.request();
        self.id == wanted.id()
            && self.engine == engine
            && self.rubric == RUBRIC_REVISION
            && &self.state == wanted.state()
            && self.question == wanted.question()
    }

    pub fn reading(&self) -> Option<StanceReading> {
        StanceReading::parse(&self.selected)
    }

    pub fn selected_score(&self) -> f64 {
        self.option_scores
            .get(&self.selected)
            .copied()
            .unwrap_or(0.0)
    }
}

/// Decides every request, in request order. A request with a stored answer in `known` (same
/// request, engine and rubric) is not decided again; the rest run in batches of `batch_size`,
/// and `saved` receives every decision made so far after each batch, so an interrupted run
/// resumes where it stopped.
pub fn decide(
    engine: &dyn SemanticDecisionEngine,
    engine_key: &str,
    statements: &[Statement],
    requests: &[StanceRequest],
    known: &[StanceDecision],
    batch_size: usize,
    mut saved: impl FnMut(&[StanceDecision]) -> Result<(), Box<dyn Error>>,
) -> Result<Vec<StanceDecision>, Box<dyn Error>> {
    let known: BTreeMap<&str, &StanceDecision> = known
        .iter()
        .map(|decision| (decision.id.as_str(), decision))
        .collect();
    let mut decided: BTreeMap<String, StanceDecision> = BTreeMap::new();
    let mut pending = Vec::new();
    for request in requests {
        let id = request.request.request().id();
        match known.get(id) {
            Some(decision) if decision.answers(request, engine_key) => {
                decided.insert(id.to_owned(), (*decision).clone());
            }
            _ => pending.push(request),
        }
    }
    let in_order = |decided: &BTreeMap<String, StanceDecision>| -> Vec<StanceDecision> {
        requests
            .iter()
            .filter_map(|request| decided.get(request.request.request().id()).cloned())
            .collect()
    };
    for batch in pending.chunks(batch_size.max(1)) {
        let authorized: Vec<&AuthorizedDecisionRequest> =
            batch.iter().map(|request| &request.request).collect();
        let receipts = engine.decide_all(&authorized)?;
        if receipts.len() != batch.len() {
            return Err("the decision engine returned a different number of receipts".into());
        }
        for (request, receipt) in batch.iter().zip(&receipts) {
            let candidate = statements[request.statement].candidate;
            decided.insert(
                receipt.request_id().to_owned(),
                StanceDecision::new(request, candidate, engine_key, receipt),
            );
        }
        saved(&in_order(&decided))?;
    }
    Ok(in_order(&decided))
}

// ---------------------------------------------------------------------------------------------
// Proposals
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProposalConfig {
    /// A reading is proposed only when its option score is at least this; otherwise the
    /// decision is an abstention.
    pub min_option_score: f64,
}

/// An unreviewed attribution proposed from one stance decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StanceProposal {
    pub candidate: usize,
    pub proposition: String,
    pub person: String,
    pub stance: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about_person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributed_stance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// The producer marked the claim as hedged.
    pub hedged: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    pub quote: String,
    pub span: ByteSpan,
    pub segment_id: String,
    pub canonical_text: String,
    /// The decision this proposal rests on.
    pub decision: String,
    /// The statement evidence that decision read.
    pub statement_evidence_id: String,
}

/// A reading that proposes nothing, with the reason.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Abstention {
    /// The in-context decision.
    pub decision: String,
    pub candidate: usize,
    pub holder: String,
    pub proposition: String,
    /// The reading selected in context.
    pub selected: String,
    /// The reading selected for the statement alone, when it has context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alone: Option<String>,
    /// The weaker option score of the views' selected readings.
    pub option_score: f64,
    /// `context_dependent` (the views select different readings), `weak_reading` (below the
    /// floor) or `claim_not_asserted` (the producer read the claim as questioned, supposed or
    /// hedged, so it states no position).
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposals {
    pub proposals: Vec<StanceProposal>,
    pub abstained: Vec<Abstention>,
}

/// Maps decisions to proposals.
///
/// A reading is proposed only when
/// * the statement's two views agree on it (in context and alone; a statement without context
///   has one view),
/// * the weaker of their option scores reaches `config.min_option_score`, and,
/// * for a stance, the producer read the claim as `asserted` or `negated`: a question, a
///   supposition or a hedge states no position (owner stance map, belief-lab#63).
///
/// Everything else is listed as an abstention with its reason. Unknown is a valid outcome.
///
/// * The speaker's own position (`endorses`, `endorses_negation`, `suspends_judgment`) is an
///   `explicit_endorsement`.
/// * Another named person's position: that person gets the stance as a `reported_position` `via`
///   the speaker, and the speaker gets `no_stance` / `reported_position` with `aboutPerson` and
///   `attributedStance`.
/// * The speaker only mentions the proposition (asks, supposes, quotes, criticizes) and reports
///   nobody's position on it: `no_stance` / `quotation_or_criticism`.
pub fn propose(
    statements: &[Statement],
    decisions: &[StanceDecision],
    config: ProposalConfig,
) -> Proposals {
    let by_candidate: BTreeMap<usize, &Statement> = statements
        .iter()
        .map(|statement| (statement.candidate, statement))
        .collect();
    let alone: BTreeMap<(usize, &str, &str), &StanceDecision> = decisions
        .iter()
        .filter(|decision| decision.view == View::Alone)
        .map(|decision| {
            (
                (
                    decision.candidate,
                    decision.holder.as_str(),
                    decision.proposition.as_str(),
                ),
                decision,
            )
        })
        .collect();
    let mut proposals = Vec::new();
    let mut abstained = Vec::new();
    // (candidate, proposition) pairs in which the speaker reports someone's position.
    let mut reported = BTreeSet::new();
    let mut mentions = Vec::new();
    for decision in decisions
        .iter()
        .filter(|decision| decision.view == View::InContext)
    {
        let (Some(statement), Some(reading)) =
            (by_candidate.get(&decision.candidate), decision.reading())
        else {
            continue;
        };
        let alone = alone
            .get(&(
                decision.candidate,
                decision.holder.as_str(),
                decision.proposition.as_str(),
            ))
            .copied();
        let agreed = alone.is_none_or(|alone| alone.selected == decision.selected);
        if reading == StanceReading::Unrelated && agreed {
            continue;
        }
        let option_score = alone.map_or(decision.selected_score(), |alone| {
            alone.selected_score().min(decision.selected_score())
        });
        let cue = statement.stance_cue.as_deref();
        let reason = if !agreed {
            Some("context_dependent")
        } else if option_score < config.min_option_score {
            Some("weak_reading")
        } else if reading.stance().is_some() && !matches!(cue, Some("asserted" | "negated")) {
            Some("claim_not_asserted")
        } else {
            None
        };
        if let Some(reason) = reason {
            abstained.push(Abstention {
                decision: decision.id.clone(),
                candidate: decision.candidate,
                holder: decision.holder.clone(),
                proposition: decision.proposition.clone(),
                selected: decision.selected.clone(),
                alone: alone.map(|alone| alone.selected.clone()),
                option_score,
                reason,
            });
            continue;
        }
        let base = StanceProposal {
            candidate: statement.candidate,
            proposition: decision.proposition.clone(),
            person: statement.speaker.clone(),
            stance: "no_stance".to_owned(),
            kind: "quotation_or_criticism".to_owned(),
            about_person: None,
            attributed_stance: None,
            via: None,
            hedged: cue == Some("hedged"),
            seconds: statement.seconds,
            quote: statement.quote.clone(),
            span: statement.span,
            segment_id: statement.segment_id.clone(),
            canonical_text: statement.canonical_text.clone(),
            decision: decision.id.clone(),
            statement_evidence_id: statement.evidence_id.clone(),
        };
        let own = decision.holder == statement.speaker;
        match (reading.stance(), own) {
            (Some(stance), true) => proposals.push(StanceProposal {
                stance: stance.to_owned(),
                kind: "explicit_endorsement".to_owned(),
                ..base
            }),
            (Some(stance), false) => {
                reported.insert((statement.candidate, decision.proposition.clone()));
                // The reporter precedes the holder, so exported evidence parents come first.
                proposals.push(StanceProposal {
                    kind: "reported_position".to_owned(),
                    about_person: Some(decision.holder.clone()),
                    attributed_stance: Some(stance.to_owned()),
                    ..base.clone()
                });
                proposals.push(StanceProposal {
                    person: decision.holder.clone(),
                    stance: stance.to_owned(),
                    kind: "reported_position".to_owned(),
                    via: Some(statement.speaker.clone()),
                    ..base
                });
            }
            (None, true) => mentions.push(base),
            // What a statement leaves open about another person is no observation of them.
            (None, false) => {}
        }
    }
    proposals.extend(
        mentions.into_iter().filter(|mention| {
            !reported.contains(&(mention.candidate, mention.proposition.clone()))
        }),
    );
    proposals.sort_by(|a, b| {
        (a.candidate, &a.proposition)
            .cmp(&(b.candidate, &b.proposition))
            .then(a.via.is_some().cmp(&b.via.is_some()))
    });
    Proposals {
        proposals,
        abstained,
    }
}

// ---------------------------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------------------------

/// Expresses proposals in Belief Lab's own contracts: a `belief_evidence_interchange` v2 batch
/// and a `belief_person_attributions` v3 investigation that [`crate::attribution::compare`]
/// accepts. Each observation references evidence bound to the attributed person; a reported
/// person's evidence lists the reporter's statement as its parent. Observations carry no
/// confidence: a decision's option scores stay in the stored decisions.
pub fn export_investigation(
    document: &SourceDocument,
    people: &[SourcePerson],
    propositions: &[ScopedProposition],
    statements: &[Statement],
    proposals: &[StanceProposal],
    provenance: &SourceProvenance,
    reason: &str,
) -> (Value, Value) {
    let by_candidate: BTreeMap<usize, &Statement> = statements
        .iter()
        .map(|statement| (statement.candidate, statement))
        .collect();
    let mut evidence = BTreeMap::<String, Value>::new();
    let mut observations = Vec::new();
    for (index, proposal) in proposals.iter().enumerate() {
        let Some(statement) = by_candidate.get(&proposal.candidate) else {
            continue;
        };
        let spoken = statement.evidence_id.as_str();
        evidence.entry(spoken.to_owned()).or_insert_with(|| {
            evidence_record(
                document,
                statement,
                provenance,
                spoken,
                &statement.speaker,
                &[],
            )
        });
        let evidence_id = if proposal.person == statement.speaker {
            spoken.to_owned()
        } else {
            let id = format!("{spoken}-{}", proposal.person);
            evidence.entry(id.clone()).or_insert_with(|| {
                evidence_record(
                    document,
                    statement,
                    provenance,
                    &id,
                    &proposal.person,
                    &[spoken],
                )
            });
            id
        };
        observations.push(json!({
            "id": format!("o-{:04}", index + 1),
            "propositionId": proposal.proposition,
            "personId": proposal.person,
            "evidenceId": evidence_id,
            "kind": proposal.kind,
            "stance": proposal.stance,
            "passage": proposal.quote,
            "span": {"start": proposal.span.start, "end": proposal.span.end},
        }));
    }
    let people: Vec<Value> = people
        .iter()
        .map(|person| {
            json!({
                "id": person.id,
                "displayName": person.display_name,
                "subjectId": person.id,
                "sourceRepository": provenance.source_repository,
                "scopeId": provenance.scope_id,
            })
        })
        .collect();
    let investigation = json!({
        "schema": "belief_person_attributions",
        "schemaVersion": 3,
        "revisions": [{
            "reason": reason,
            "document": {
                "propositions": propositions,
                "people": people,
                "observations": observations,
            },
        }],
    });
    (
        evidence_batch(provenance, evidence.into_values().collect()),
        investigation,
    )
}
