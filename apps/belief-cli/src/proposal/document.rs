//! The source document attributions are proposed from: one text, its speaker turns and, for
//! media, a byte → seconds timing table. [`build_document`] is Belief Lab's speaker join of a
//! producer transcript with producer speaker turns on media time (belief-lab#36.Q2); a prepared
//! text is the same document with one turn per author and no timing.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// One producer-labelled speaker segment (e.g. pyannote `SPEAKER_00`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictedTurn {
    pub speaker: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// One timed transcript segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedText {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub text: String,
    /// The producer's forced-alignment words of this segment, in order. Empty when the producer
    /// did not align the segment; speakers are then joined per whole segment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<TimedWord>,
}

impl TimedText {
    /// A segment without aligned words.
    pub fn new(start_seconds: f64, end_seconds: f64, text: impl Into<String>) -> Self {
        Self {
            start_seconds,
            end_seconds,
            text: text.into(),
            words: Vec::new(),
        }
    }
}

/// One aligned word. Its text is the token as it appears in the segment text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedWord {
    pub text: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// One speaker turn of the document (proposition-api `ExtractionSegment`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSegment {
    pub id: String,
    /// Source-local person id, absent when no mapped diarization label overlaps the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    pub start: usize,
    pub end: usize,
}

/// The byte range of one transcript segment and its recorded media times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedSpan {
    pub start: usize,
    pub end: usize,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDocument {
    pub id: String,
    /// `transcript` unless stated: a prepared text names itself `text`.
    #[serde(default, skip_serializing_if = "DocumentKind::is_transcript")]
    pub kind: DocumentKind,
    pub language: String,
    pub text: String,
    pub segments: Vec<DocumentSegment>,
    /// Byte → media time, empty for a text without media.
    #[serde(default)]
    pub timing: Vec<TimedSpan>,
}

/// What the document text is, which decides the evidence class of references into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentKind {
    /// Transcribed speech with speaker turns.
    #[default]
    Transcript,
    /// Written source text; each segment's `speaker` is its author.
    Text,
}

impl DocumentKind {
    fn is_transcript(&self) -> bool {
        *self == Self::Transcript
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Transcript => "transcript",
            Self::Text => "text",
        }
    }

    /// The evidence-interchange class of a reference into a document of this kind.
    pub fn evidence_class(self) -> &'static str {
        match self {
            Self::Transcript => "transcript",
            Self::Text => "source_text",
        }
    }
}

impl SourceDocument {
    /// The proposition-api `PropositionExtractionInput` for this document.
    pub fn extraction_input(&self) -> Value {
        json!({
            "document": {
                "id": self.id,
                "kind": self.kind.as_str(),
                "language": self.language,
                "text": self.text,
                "segments": self.segments,
            }
        })
    }

    /// Media time of a byte offset: linear within the timed span (an aligned word or an
    /// unaligned transcript segment) that contains it, so it is exact at span boundaries only.
    /// A byte in the separator before a span has that span's start time.
    pub fn seconds_at(&self, byte: usize) -> Option<f64> {
        let span = self.timing.iter().find(|span| byte < span.end)?;
        if byte < span.start {
            return Some(span.start_seconds);
        }
        let share = (byte - span.start) as f64 / (span.end - span.start) as f64;
        Some(span.start_seconds + share * (span.end_seconds - span.start_seconds))
    }

    /// The speaker turn that contains the whole byte range.
    pub fn segment_containing(&self, start: usize, end: usize) -> Option<&DocumentSegment> {
        self.segments
            .iter()
            .find(|segment| start >= segment.start && end <= segment.end)
    }
}

/// The smallest timed piece of text the speaker join can place: an aligned word, or a whole
/// transcript segment when the producer did not align it.
struct TimedUnit<'a> {
    text: &'a str,
    start_seconds: f64,
    end_seconds: f64,
    /// The unit ends a sentence, so the next unit may belong to another speaker.
    closes_sentence: bool,
}

/// Builds the extraction document: the speaker join on media time (belief-lab#36.Q2).
///
/// The join votes per sentence. A sentence is a run of aligned words up to one that ends in
/// `.`, `?` or `!`; it may cross transcript segments. Its speaker is the mapped diarization label
/// that overlaps its words longest, so a segment that spans a speaker change is split where the
/// speakers change, not attributed whole to its longest speaker. A transcript segment without
/// aligned words is one sentence of its own (the join is then per segment). A sentence no
/// diarization label overlaps has no speaker.
///
/// Consecutive sentences of one speaker form one turn. Units join with a space inside a turn and
/// turns with a blank line.
pub fn build_document(
    id: &str,
    language: &str,
    transcript: &[TimedText],
    turns: &[PredictedTurn],
    label_mapping: &BTreeMap<String, String>,
) -> SourceDocument {
    let mut units: Vec<TimedUnit> = Vec::new();
    for piece in transcript {
        let trimmed = piece.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        if words_spell_the_segment(piece) {
            units.extend(piece.words.iter().map(|word| TimedUnit {
                text: word.text.trim(),
                start_seconds: word.start_seconds,
                end_seconds: word.end_seconds,
                closes_sentence: ends_sentence(&word.text),
            }));
        } else {
            if let Some(previous) = units.last_mut() {
                previous.closes_sentence = true;
            }
            units.push(TimedUnit {
                text: trimmed,
                start_seconds: piece.start_seconds,
                end_seconds: piece.end_seconds,
                closes_sentence: true,
            });
        }
    }

    let mut text = String::new();
    let mut segments: Vec<DocumentSegment> = Vec::new();
    let mut timing = Vec::new();
    for sentence in units.chunk_by(|previous, _| !previous.closes_sentence) {
        let speaker = speaker_of(sentence, turns, label_mapping);
        let continues = segments
            .last()
            .is_some_and(|segment| segment.speaker == speaker);
        for (position, unit) in sentence.iter().enumerate() {
            if position > 0 || continues {
                text.push(' ');
            } else if !text.is_empty() {
                text.push_str("\n\n");
            }
            let start = text.len();
            text.push_str(unit.text);
            timing.push(TimedSpan {
                start,
                end: text.len(),
                start_seconds: unit.start_seconds,
                end_seconds: unit.end_seconds,
            });
        }
        let start = timing[timing.len() - sentence.len()].start;
        match segments.last_mut() {
            Some(segment) if continues => segment.end = text.len(),
            _ => segments.push(DocumentSegment {
                id: format!("turn-{:03}", segments.len() + 1),
                speaker,
                start,
                end: text.len(),
            }),
        }
    }
    SourceDocument {
        id: id.to_owned(),
        kind: DocumentKind::Transcript,
        language: language.to_owned(),
        text,
        segments,
        timing,
    }
}

/// The aligned words are exactly the segment's whitespace-separated tokens, in order. Anything
/// else (no alignment, or words the aligner normalized) falls back to the whole segment, so the
/// document text is always the producer's transcript text.
fn words_spell_the_segment(piece: &TimedText) -> bool {
    !piece.words.is_empty()
        && piece
            .words
            .iter()
            .all(|word| word.text.split_whitespace().count() == 1)
        && piece
            .words
            .iter()
            .map(|word| word.text.trim())
            .eq(piece.text.split_whitespace())
}

fn ends_sentence(word: &str) -> bool {
    let word = word
        .trim()
        .trim_end_matches(['"', '\'', '”', '’', ')', ']']);
    match word.strip_suffix('.') {
        Some(stem) => !abbreviates(stem),
        None => word.ends_with(['?', '!']),
    }
}

/// Titles and abbreviations whose period belongs to the word and does not end a sentence.
const ABBREVIATIONS: [&str; 14] = [
    "mr", "mrs", "ms", "dr", "prof", "fr", "rev", "st", "sr", "jr", "vs", "cf", "e.g", "i.e",
];

/// True when the period after `stem` (a word without that period) belongs to the word: a title
/// such as `Dr`, or initials such as `F.C` or `T`. A lone `I` is the pronoun, not an initial.
pub(crate) fn abbreviates(stem: &str) -> bool {
    let stem = stem.trim_start_matches(|character: char| !character.is_alphanumeric());
    if stem.is_empty() || stem == "I" {
        return false;
    }
    let initials = stem.chars().count() <= 5
        && stem
            .split('.')
            .all(|part| part.chars().count() == 1 && part.chars().all(char::is_uppercase));
    initials || ABBREVIATIONS.contains(&stem.to_lowercase().as_str())
}

/// The mapped diarization label that overlaps the units longest.
fn speaker_of(
    units: &[TimedUnit],
    turns: &[PredictedTurn],
    label_mapping: &BTreeMap<String, String>,
) -> Option<String> {
    let mut overlap = BTreeMap::<&str, f64>::new();
    for unit in units {
        for turn in turns {
            let seconds =
                turn.end_seconds.min(unit.end_seconds) - turn.start_seconds.max(unit.start_seconds);
            if seconds > 0.0 {
                *overlap.entry(turn.speaker.as_str()).or_default() += seconds;
            }
        }
    }
    let label = overlap.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
    label_mapping.get(label).cloned()
}
