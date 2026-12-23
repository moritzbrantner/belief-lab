//! Scores real-model output against an owner-approved golden expectations file
//! (`fixtures/golden/<case>/expected-beliefs.json`).
//!
//! Scoring is pure and deterministic, so it runs offline in `cargo test --workspace`.
//! The model runs that feed it are opt-in (`crates/golden-media`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod interchange;
pub mod stage4;
pub mod stage4_diagnostics;

/// Frame step used for every time-based comparison.
pub const FRAME_SECONDS: f64 = 0.01;

/// The parts of a golden expectations file this crate scores.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenExpectations {
    pub status: String,
    pub source: GoldenSource,
    pub speaker_turns: Vec<GoldenTurn>,
    #[serde(default)]
    pub people: Vec<GoldenPerson>,
    #[serde(default)]
    pub propositions: Vec<GoldenProposition>,
    #[serde(default)]
    pub expected_attributions: Vec<GoldenAttribution>,
    #[serde(default)]
    pub expected_no_attribution: Vec<GoldenNoAttribution>,
}

/// A golden person is a source-local person of the investigation.
pub use belief_cli::proposal::candidates::SourcePerson as GoldenPerson;

/// A golden proposition is a scoped proposition of the investigation.
pub use belief_cli::attribution::ScopedProposition as GoldenProposition;

/// One approved attribution. `stance` is a belief-core stance or `no_stance_evidence`
/// (no observation of a stance should exist). Reported positions name the reporter either as
/// `via` (on the holder's entry) or as the entry's `person` with `aboutPerson` and
/// `attributedStance` (on the reporter's entry).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenAttribution {
    pub person: String,
    pub proposition: String,
    pub stance: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about_person: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributed_stance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approx_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenNoAttribution {
    pub person: String,
    pub proposition: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenSource {
    pub url: String,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenTurn {
    pub speaker: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub evidence: String,
}

impl GoldenExpectations {
    pub fn parse(json: &str) -> Result<Self, String> {
        let golden: Self = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if golden.speaker_turns.is_empty() {
            return Err("golden file has no speaker turns".into());
        }
        for turn in &golden.speaker_turns {
            if turn.end_seconds <= turn.start_seconds {
                return Err(format!(
                    "golden turn {}..{} is empty",
                    turn.start_seconds, turn.end_seconds
                ));
            }
        }
        Ok(golden)
    }

    pub fn is_approved(&self) -> bool {
        self.status == "approved"
    }
}

pub use belief_cli::proposal::document::{PredictedTurn, TimedText, TimedWord};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeakerAgreement {
    /// Seconds in which the golden file names this speaker and diarization detects speech.
    pub detected_seconds: f64,
    /// Share of `detected_seconds` where a mapped producer label equals this speaker.
    pub agreement: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnScore {
    /// Producer label → golden speaker, chosen to maximize agreement (one-to-one).
    /// Labels mapped to no golden speaker are listed in `unmappedLabels`.
    pub label_mapping: BTreeMap<String, String>,
    pub unmapped_labels: Vec<String>,
    /// Share of golden speech time in which diarization detects any speech.
    pub speech_coverage: f64,
    /// Share of detected golden speech time with the right (mapped) speaker.
    pub agreement: f64,
    pub per_speaker: BTreeMap<String, SpeakerAgreement>,
}

/// Scores diarized turns against the golden speaker turns.
///
/// Golden turns are contiguous and include pauses, so only frames in which diarization
/// detects speech are compared; `speechCoverage` reports how much golden time that is.
/// A frame agrees when any active producer label maps to the golden speaker. The mapping
/// from producer labels to golden speakers is the one-to-one assignment with the most
/// agreeing frames, so label names and order carry no meaning.
pub fn score_turns(golden: &GoldenExpectations, predicted: &[PredictedTurn]) -> TurnScore {
    let mut speakers: Vec<&str> = golden
        .speaker_turns
        .iter()
        .map(|turn| turn.speaker.as_str())
        .collect();
    speakers.sort_unstable();
    speakers.dedup();
    let mut labels: Vec<&str> = predicted.iter().map(|turn| turn.speaker.as_str()).collect();
    labels.sort_unstable();
    labels.dedup();

    let frames = (golden.source.duration_seconds / FRAME_SECONDS).ceil() as usize;
    // overlap[label][speaker] = frames where the label is active and golden names the speaker.
    let mut overlap = vec![vec![0usize; speakers.len()]; labels.len()];
    let mut golden_frames = vec![0usize; speakers.len()];
    let mut detected = vec![0usize; speakers.len()];
    let mut frame_labels: Vec<Vec<usize>> = Vec::with_capacity(frames);
    let mut frame_speaker: Vec<Option<usize>> = Vec::with_capacity(frames);
    for frame in 0..frames {
        let time = (frame as f64 + 0.5) * FRAME_SECONDS;
        let speaker = golden
            .speaker_turns
            .iter()
            .find(|turn| time >= turn.start_seconds && time < turn.end_seconds)
            .map(|turn| speakers.binary_search(&turn.speaker.as_str()).unwrap());
        let mut active: Vec<usize> = predicted
            .iter()
            .filter(|turn| time >= turn.start_seconds && time < turn.end_seconds)
            .map(|turn| labels.binary_search(&turn.speaker.as_str()).unwrap())
            .collect();
        active.sort_unstable();
        active.dedup();
        if let Some(speaker) = speaker {
            golden_frames[speaker] += 1;
            if !active.is_empty() {
                detected[speaker] += 1;
            }
            for &label in &active {
                overlap[label][speaker] += 1;
            }
        }
        frame_labels.push(active);
        frame_speaker.push(speaker);
    }

    let assignment = best_assignment(&overlap, speakers.len());
    let mut agreeing = vec![0usize; speakers.len()];
    for (active, speaker) in frame_labels.iter().zip(&frame_speaker) {
        if let Some(speaker) = *speaker {
            if active
                .iter()
                .any(|&label| assignment[label] == Some(speaker))
            {
                agreeing[speaker] += 1;
            }
        }
    }

    let ratio = |part: usize, whole: usize| {
        if whole == 0 {
            0.0
        } else {
            part as f64 / whole as f64
        }
    };
    let mut label_mapping = BTreeMap::new();
    let mut unmapped_labels = Vec::new();
    for (label, mapped) in labels.iter().zip(&assignment) {
        match mapped {
            Some(speaker) => {
                label_mapping.insert((*label).to_string(), speakers[*speaker].to_string());
            }
            None => unmapped_labels.push((*label).to_string()),
        }
    }
    let per_speaker = speakers
        .iter()
        .enumerate()
        .map(|(index, speaker)| {
            (
                (*speaker).to_string(),
                SpeakerAgreement {
                    detected_seconds: detected[index] as f64 * FRAME_SECONDS,
                    agreement: ratio(agreeing[index], detected[index]),
                },
            )
        })
        .collect();
    TurnScore {
        label_mapping,
        unmapped_labels,
        speech_coverage: ratio(detected.iter().sum(), golden_frames.iter().sum()),
        agreement: ratio(agreeing.iter().sum(), detected.iter().sum()),
        per_speaker,
    }
}

/// Exhaustive one-to-one assignment of labels to speakers (or to none) maximizing overlap.
/// Label and speaker counts are tiny (a handful), so exhaustive search is exact and cheap.
fn best_assignment(overlap: &[Vec<usize>], speakers: usize) -> Vec<Option<usize>> {
    fn search(
        label: usize,
        overlap: &[Vec<usize>],
        used: &mut Vec<bool>,
        current: &mut Vec<Option<usize>>,
        best: &mut (usize, Vec<Option<usize>>),
        total: usize,
    ) {
        if label == overlap.len() {
            if total > best.0 || best.1.is_empty() {
                *best = (total, current.clone());
            }
            return;
        }
        current.push(None);
        search(label + 1, overlap, used, current, best, total);
        current.pop();
        for speaker in 0..used.len() {
            if !used[speaker] {
                used[speaker] = true;
                current.push(Some(speaker));
                search(
                    label + 1,
                    overlap,
                    used,
                    current,
                    best,
                    total + overlap[label][speaker],
                );
                current.pop();
                used[speaker] = false;
            }
        }
    }
    if overlap.is_empty() {
        return Vec::new();
    }
    let mut best = (0, Vec::new());
    search(
        0,
        overlap,
        &mut vec![false; speakers],
        &mut Vec::new(),
        &mut best,
        0,
    );
    best.1
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcerptMatch {
    pub speaker: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub excerpt: String,
    /// Share of the excerpt's words found in the transcript near the turn.
    pub word_recall: f64,
    pub found: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptScore {
    pub window_seconds: f64,
    pub min_word_recall: f64,
    pub excerpts: Vec<ExcerptMatch>,
    /// Share of quoted golden excerpts found in the transcript.
    pub found_share: f64,
}

/// Checks that each quoted excerpt in the golden turns' evidence appears in the transcript
/// within `window_seconds` of its turn. Unquoted evidence (descriptions) is not scored.
/// An excerpt split by `...` is scored per fragment.
pub fn score_transcript(
    golden: &GoldenExpectations,
    transcript: &[TimedText],
    window_seconds: f64,
    min_word_recall: f64,
) -> TranscriptScore {
    let mut excerpts = Vec::new();
    for turn in &golden.speaker_turns {
        let window: Vec<String> = transcript
            .iter()
            .filter(|segment| {
                segment.end_seconds >= turn.start_seconds - window_seconds
                    && segment.start_seconds <= turn.end_seconds + window_seconds
            })
            .flat_map(|segment| words(&segment.text))
            .collect();
        for fragment in quoted_fragments(&turn.evidence) {
            let wanted = words(&fragment);
            if wanted.is_empty() {
                continue;
            }
            let hits = wanted.iter().filter(|word| window.contains(word)).count();
            let word_recall = hits as f64 / wanted.len() as f64;
            excerpts.push(ExcerptMatch {
                speaker: turn.speaker.clone(),
                start_seconds: turn.start_seconds,
                end_seconds: turn.end_seconds,
                excerpt: fragment,
                word_recall,
                found: word_recall >= min_word_recall,
            });
        }
    }
    let found = excerpts.iter().filter(|excerpt| excerpt.found).count();
    TranscriptScore {
        window_seconds,
        min_word_recall,
        found_share: if excerpts.is_empty() {
            0.0
        } else {
            found as f64 / excerpts.len() as f64
        },
        excerpts,
    }
}

/// One stretch of diarized speech without a transcript word.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UntranscribedSpeech {
    /// The producer's diarization label.
    pub speaker: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechCoverage {
    pub min_gap_seconds: f64,
    /// Total length of the diarized turns.
    pub speech_seconds: f64,
    /// Stretches of at least `min_gap_seconds` inside a diarized turn without a transcript word.
    pub untranscribed: Vec<UntranscribedSpeech>,
    pub untranscribed_seconds: f64,
    /// `untranscribed_seconds` as a share of `speech_seconds`.
    pub untranscribed_share: f64,
}

/// Compares two producer outputs that need no golden file: where the diarization hears someone
/// speak, the transcript should have words. A stretch of a diarized turn without any is speech
/// the transcription dropped (or sound the diarization took for speech). Word times come from
/// the aligned words; a segment without them counts as spoken from its start to its end.
/// Shorter stretches than `min_gap_seconds` are pauses between words and are not reported.
pub fn score_speech_coverage(
    transcript: &[TimedText],
    turns: &[PredictedTurn],
    min_gap_seconds: f64,
) -> SpeechCoverage {
    let mut spoken: Vec<(f64, f64)> = transcript
        .iter()
        .flat_map(|segment| {
            if segment.words.is_empty() {
                vec![(segment.start_seconds, segment.end_seconds)]
            } else {
                segment
                    .words
                    .iter()
                    .map(|word| (word.start_seconds, word.end_seconds))
                    .collect()
            }
        })
        .collect();
    spoken.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut untranscribed = Vec::new();
    for turn in turns {
        let mut gap = |start: f64, end: f64| {
            if end - start >= min_gap_seconds {
                untranscribed.push(UntranscribedSpeech {
                    speaker: turn.speaker.clone(),
                    start_seconds: start,
                    end_seconds: end,
                });
            }
        };
        let mut cursor = turn.start_seconds;
        for &(start, end) in &spoken {
            if end <= cursor {
                continue;
            }
            if start >= turn.end_seconds {
                break;
            }
            if start > cursor {
                gap(cursor, start);
            }
            cursor = cursor.max(end);
        }
        if cursor < turn.end_seconds {
            gap(cursor, turn.end_seconds);
        }
    }
    // Not `sum()`: an empty float sum is -0.0, which the report would print as such.
    let speech_seconds = turns.iter().fold(0.0, |total, turn| {
        total + turn.end_seconds - turn.start_seconds
    });
    let untranscribed_seconds = untranscribed.iter().fold(0.0, |total, gap| {
        total + gap.end_seconds - gap.start_seconds
    });
    SpeechCoverage {
        min_gap_seconds,
        speech_seconds,
        untranscribed_share: if speech_seconds > 0.0 {
            untranscribed_seconds / speech_seconds
        } else {
            0.0
        },
        untranscribed_seconds,
        untranscribed,
    }
}

fn quoted_fragments(evidence: &str) -> Vec<String> {
    evidence
        .split('"')
        .skip(1)
        .step_by(2)
        .flat_map(|quote| quote.split("..."))
        .map(|fragment| fragment.trim().to_string())
        .filter(|fragment| !fragment.is_empty())
        .collect()
}

pub(crate) use belief_cli::proposal::candidates::words;

#[cfg(test)]
mod tests {
    use super::*;

    fn golden() -> GoldenExpectations {
        GoldenExpectations::parse(
            r#"{"status":"approved","source":{"url":"u","durationSeconds":10},
            "speakerTurns":[
              {"speaker":"a","startSeconds":0,"endSeconds":4,"evidence":"\"hello there ... general\""},
              {"speaker":"b","startSeconds":4,"endSeconds":10,"evidence":"describes something"}]}"#,
        )
        .unwrap()
    }

    fn turn(speaker: &str, start_seconds: f64, end_seconds: f64) -> PredictedTurn {
        PredictedTurn {
            speaker: speaker.into(),
            start_seconds,
            end_seconds,
        }
    }

    #[test]
    fn label_names_carry_no_meaning() {
        let score = score_turns(
            &golden(),
            &[turn("SPEAKER_01", 0.0, 4.0), turn("SPEAKER_00", 4.0, 10.0)],
        );
        assert_eq!(score.label_mapping["SPEAKER_01"], "a");
        assert_eq!(score.label_mapping["SPEAKER_00"], "b");
        assert!((score.agreement - 1.0).abs() < 1e-9);
        assert!((score.speech_coverage - 1.0).abs() < 1e-9);
    }

    #[test]
    fn pauses_are_not_scored_but_reduce_coverage() {
        let score = score_turns(&golden(), &[turn("x", 0.0, 2.0), turn("y", 5.0, 10.0)]);
        assert!((score.agreement - 1.0).abs() < 1e-9);
        assert!((score.speech_coverage - 0.7).abs() < 1e-6);
    }

    #[test]
    fn wrong_speaker_lowers_that_speakers_agreement() {
        // Label x covers a fully and the first second of b.
        let score = score_turns(&golden(), &[turn("x", 0.0, 5.0), turn("y", 5.0, 10.0)]);
        assert!((score.per_speaker["a"].agreement - 1.0).abs() < 1e-9);
        assert!((score.per_speaker["b"].agreement - 5.0 / 6.0).abs() < 1e-6);
        assert!((score.agreement - 0.9).abs() < 1e-6);
    }

    #[test]
    fn extra_labels_stay_unmapped_and_never_agree() {
        let score = score_turns(
            &golden(),
            &[
                turn("x", 0.0, 4.0),
                turn("y", 4.0, 9.0),
                turn("z", 9.0, 10.0),
            ],
        );
        assert_eq!(score.unmapped_labels, vec!["z".to_string()]);
        assert!((score.agreement - 0.9).abs() < 1e-6);
    }

    #[test]
    fn excerpts_are_found_only_near_their_turn() {
        let near = [TimedText::new(1.0, 3.0, "Hello there, General!")];
        let score = score_transcript(&golden(), &near, 0.0, 0.8);
        assert_eq!(score.excerpts.len(), 2, "unquoted evidence is not scored");
        assert!(score.excerpts.iter().all(|excerpt| excerpt.found));

        let far = [TimedText::new(8.0, 9.0, "hello there general")];
        assert_eq!(score_transcript(&golden(), &far, 3.0, 0.8).found_share, 0.0);
    }

    fn word(text: &str, start_seconds: f64, end_seconds: f64) -> TimedWord {
        TimedWord {
            text: text.into(),
            start_seconds,
            end_seconds,
        }
    }

    #[test]
    fn diarized_speech_without_transcript_words_is_reported() {
        // The speaker talks from 0 s to 10 s; the transcript has words up to 6 s and one at 9.5 s.
        let mut aligned = TimedText::new(0.0, 10.0, "one two three");
        aligned.words = vec![
            word("one", 0.2, 3.0),
            word("two", 3.4, 6.0),
            word("three", 9.5, 10.0),
        ];
        let coverage = score_speech_coverage(&[aligned], &[turn("x", 0.0, 10.0)], 1.0);
        // The 0.4 s pause between the words is shorter than the minimum gap.
        assert_eq!(
            coverage.untranscribed,
            vec![UntranscribedSpeech {
                speaker: "x".into(),
                start_seconds: 6.0,
                end_seconds: 9.5,
            }]
        );
        assert!((coverage.speech_seconds - 10.0).abs() < 1e-9);
        assert!((coverage.untranscribed_share - 0.35).abs() < 1e-9);
    }

    #[test]
    fn a_segment_without_aligned_words_counts_as_spoken_throughout() {
        let unaligned = [TimedText::new(0.0, 4.0, "no word times")];
        let coverage =
            score_speech_coverage(&unaligned, &[turn("x", 0.0, 4.0), turn("y", 4.0, 7.0)], 1.0);
        // Turn y is diarized speech the transcript has nothing for.
        assert_eq!(coverage.untranscribed.len(), 1);
        assert_eq!(coverage.untranscribed[0].speaker, "y");
        assert!((coverage.untranscribed_seconds - 3.0).abs() < 1e-9);

        let nothing_diarized = score_speech_coverage(&unaligned, &[], 1.0);
        assert_eq!(nothing_diarized.untranscribed_share, 0.0);
        // A fully covered turn reports zero, not the -0.0 of an empty float sum.
        let covered = score_speech_coverage(&unaligned, &[turn("x", 0.0, 4.0)], 1.0);
        assert!(covered.untranscribed_seconds.is_sign_positive());
        assert!(covered.untranscribed_share.is_sign_positive());
    }
}
