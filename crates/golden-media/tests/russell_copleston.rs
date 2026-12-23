//! Opt-in real-model golden test for the Russell–Copleston debate (belief-lab#63, stages 1–3).
//!
//! Stage 1 (acquire): the committed original yt-dlp audio stream, checked against its manifest.
//! Stage 2 (transcribe): Whisper medium through audio-analysis's native Candle provider, with
//! word times from its CTC forced alignment (wav2vec2-base-960h).
//! Stage 3 (who spoke when): pyannote community-1 through audio-analysis's native runtime.
//! Both are scored against the owner-approved golden file; a per-stage report is written to
//! `.local/golden/russell-copleston-1948/report.json`.
//!
//! It also persists the transcript with its aligned words, the diarized turns and the stage-4
//! document (`transcript.json`, `speaker-turns.json`, `stage4-document.json`), so stage 4
//! (`belief propose`) re-runs without re-transcribing. The document's speaker turns come from
//! belief-lab's word-level join (`belief_cli::proposal::document::build_document`).
//!
//! Requires `GOLDEN_PYANNOTE_BUNDLE` (the approved local ONNX snapshot). Whisper medium and the
//! alignment model are downloaded from Hugging Face on first use. `--features cuda` selects CUDA device 0
//! with FP16 Whisper inference (and fails if unavailable); otherwise Whisper uses CPU.
//! `GOLDEN_THREADS` caps CPU threads (default 4).
use audio_analysis_transcription::{transcribe, TranscriptionPipelineRequest};
use golden_scoring::stage4::build_document;
use golden_scoring::{
    score_speech_coverage, score_transcript, score_turns, GoldenExpectations, PredictedTurn,
    TimedText, TimedWord,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Instant;

const MIN_TURN_AGREEMENT: f64 = 0.95;
const MIN_SPEAKER_AGREEMENT: f64 = 0.90;
const MIN_SPEECH_COVERAGE: f64 = 0.80;
const EXCERPT_WINDOW_SECONDS: f64 = 3.0;
const MIN_EXCERPT_WORD_RECALL: f64 = 0.8;
const MIN_EXCERPTS_FOUND: f64 = 0.90;
/// A stretch of a diarized turn this long without a transcript word is reported.
const UNTRANSCRIBED_GAP_SECONDS: f64 = 1.0;
/// Share of the diarized speech that may be without transcript words (pauses inside a turn,
/// sounds the diarization takes for speech). audio-analysis before its #293 lost 5 %.
const MAX_UNTRANSCRIBED_SPEECH: f64 = 0.02;
/// The producer's default forced-alignment model, named so the receipt records it.
const ALIGNMENT_MODEL: &str = "facebook/wav2vec2-base-960h";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
#[ignore = "runs Whisper medium and pyannote community-1 on 17 minutes of audio (CPU by default; --features cuda for GPU)"]
fn stage1_3_transcript_and_speaker_turns_match_the_golden_file() {
    let threads = std::env::var("GOLDEN_THREADS").unwrap_or_else(|_| "4".into());
    std::env::set_var("RAYON_NUM_THREADS", &threads);

    let case = root().join("fixtures/golden/russell-copleston-1948");
    let golden_json = std::fs::read_to_string(case.join("expected-beliefs.json")).unwrap();
    let golden = GoldenExpectations::parse(&golden_json).unwrap();
    assert!(
        golden.is_approved(),
        "score only against an approved golden file"
    );
    let golden_raw: Value = serde_json::from_str(&golden_json).unwrap();

    // Stage 1: acquire.
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(case.join("audio/source.json")).unwrap()).unwrap();
    let audio = case.join("audio").join(manifest["file"].as_str().unwrap());
    let audio_sha256 = sha256_hex(&std::fs::read(&audio).unwrap());
    assert_eq!(audio_sha256, manifest["sha256"], "committed audio changed");

    // Stages 2 and 3: one producer pipeline call (ASR, then diarization over the same audio).
    let bundle = PathBuf::from(std::env::var_os("GOLDEN_PYANNOTE_BUNDLE").expect(
        "GOLDEN_PYANNOTE_BUNDLE must name the approved pyannote community-1 ONNX snapshot",
    ));
    let bundle_report = audio_analysis_speakers::inspect_pyannote_community_diarization_bundle(
        audio_analysis_speakers::PyannoteCommunityDiarizationConfig {
            bundle_path: bundle.clone(),
            manifest_file: None,
            segmentation_model_file: None,
            embedding_model_file: None,
            plda_transform_file: None,
            plda_model_file: None,
            clustering_config_file: None,
            min_speakers: None,
            max_speakers: None,
            return_speaker_embeddings: false,
        },
    )
    .expect("pyannote bundle must pass the producer's inspection");
    assert_eq!(
        bundle_report.artifact_set_sha256,
        golden_raw["speakerTurnEvidence"]["diarization"]["nativeRuntime"]["artifactSetSha256"],
        "use the approved bundle the golden turns were checked against"
    );

    let whisper_device = if cfg!(feature = "cuda") {
        "cuda"
    } else {
        "cpu"
    };
    eprintln!(
        "Stage 2–3: Whisper medium on {whisper_device} (pyannote community-1 follows); this may take some time"
    );
    let request: TranscriptionPipelineRequest = serde_json::from_value(json!({
        "source": {"path": audio},
        "provider": {"kind": "candleWhisper", "modelId": "medium", "language": "en", "device": whisper_device},
        // Word times from the producer's forced alignment, so the speaker join can split a
        // transcript segment where the speakers change.
        "alignment": {"enabled": true, "modelId": ALIGNMENT_MODEL},
        "diarization": {
            "enabled": true,
            "modelId": "pyannote/speaker-diarization-community-1",
            "pyannoteModelBundle": bundle,
        },
    }))
    .unwrap();
    let started = Instant::now();
    let response = transcribe(request).expect("audio-analysis transcription pipeline");
    let seconds = started.elapsed().as_secs_f64();

    let transcript: Vec<TimedText> = response
        .transcript
        .segments
        .iter()
        .filter_map(|segment| {
            // A word the aligner could not place leaves its segment to the per-segment join.
            let words: Option<Vec<TimedWord>> = segment
                .words()
                .iter()
                .map(|word| {
                    Some(TimedWord {
                        text: word.text.clone(),
                        start_seconds: word.start_seconds()?,
                        end_seconds: word.end_seconds()?,
                    })
                })
                .collect();
            Some(TimedText {
                start_seconds: segment.start_seconds()?,
                end_seconds: segment.end_seconds()?,
                text: segment.text.clone(),
                words: words.unwrap_or_default(),
            })
        })
        .collect();
    let alignment = response
        .alignment
        .as_ref()
        .expect("alignment was requested");
    let aligned_segments = transcript
        .iter()
        .filter(|segment| !segment.words.is_empty())
        .count();
    let diarization = response
        .diarization
        .as_ref()
        .expect("diarization was requested");
    let turns: Vec<PredictedTurn> = diarization
        .segments
        .iter()
        .map(|segment| PredictedTurn {
            speaker: segment.speaker.clone(),
            start_seconds: f64::from(segment.start_seconds),
            end_seconds: f64::from(segment.end_seconds),
        })
        .collect();

    let transcript_score = score_transcript(
        &golden,
        &transcript,
        EXCERPT_WINDOW_SECONDS,
        MIN_EXCERPT_WORD_RECALL,
    );
    let turn_score = score_turns(&golden, &turns);
    let speech_coverage = score_speech_coverage(&transcript, &turns, UNTRANSCRIBED_GAP_SECONDS);

    let out = root().join(".local/golden/russell-copleston-1948");
    std::fs::create_dir_all(&out).unwrap();
    let write = |name: &str, value: &Value| {
        std::fs::write(out.join(name), serde_json::to_string_pretty(value).unwrap()).unwrap();
    };
    write(
        "transcript.json",
        &json!({
            "audioSha256": audio_sha256,
            "provider": response.provider,
            "modelId": response.model_id,
            "alignmentModelId": alignment.model_id,
            "segments": transcript,
        }),
    );
    write(
        "speaker-turns.json",
        &json!({
            "modelId": diarization.model_id,
            "artifactSetSha256": bundle_report.artifact_set_sha256,
            // Producer labels → golden people by the best one-to-one agreement with the golden turns.
            "labelMapping": turn_score.label_mapping,
            "turns": turns,
        }),
    );
    let document = build_document(
        "russell-copleston-1948",
        "en",
        &transcript,
        &turns,
        &turn_score.label_mapping,
    );
    write(
        "stage4-document.json",
        &serde_json::to_value(&document).unwrap(),
    );
    let report = json!({
        "case": "russell-copleston-1948",
        "threads": threads,
        "whisperDeviceRequested": whisper_device,
        "pipelineSeconds": seconds,
        "stages": {
            "acquire": {"audioSha256": audio_sha256, "matchesManifest": true, "ytDlpFormatId": manifest["stream"]["ytDlpFormatId"]},
            "transcribe": {
                "provider": response.provider,
                "modelId": response.model_id,
                "segments": transcript.len(),
                "score": transcript_score,
                "diarizedSpeechCoverage": speech_coverage,
            },
            "align": {
                "provider": alignment.provider,
                "modelId": alignment.model_id,
                "words": alignment.word_count,
                "alignedSegments": aligned_segments,
                "speakerTurnsInDocument": document.segments.len(),
            },
            "speakerTurns": {
                "modelId": diarization.model_id,
                "artifactSetSha256": bundle_report.artifact_set_sha256,
                "producerSegments": turns.len(),
                "score": turn_score,
            },
            "attributions": {"status": "not_run", "reason": "run tests/russell_copleston_stage4.rs"},
        },
        "diagnostics": response.diagnostics,
    });
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .unwrap();
    std::fs::write(
        out.join("pipeline-response.json"),
        serde_json::to_string_pretty(&response).unwrap(),
    )
    .unwrap();
    println!("{}", serde_json::to_string_pretty(&report).unwrap());

    assert!(
        transcript_score.found_share >= MIN_EXCERPTS_FOUND,
        "golden excerpts found in the transcript: {:.3}",
        transcript_score.found_share
    );
    assert!(
        speech_coverage.untranscribed_share <= MAX_UNTRANSCRIBED_SPEECH,
        "diarized speech without transcript words: {:.1} s of {:.1} s",
        speech_coverage.untranscribed_seconds,
        speech_coverage.speech_seconds
    );
    assert!(
        turn_score.speech_coverage >= MIN_SPEECH_COVERAGE,
        "speech coverage {:.3}",
        turn_score.speech_coverage
    );
    assert!(
        turn_score.agreement >= MIN_TURN_AGREEMENT,
        "turn agreement {:.3}",
        turn_score.agreement
    );
    for (speaker, agreement) in &turn_score.per_speaker {
        assert!(
            agreement.agreement >= MIN_SPEAKER_AGREEMENT,
            "{speaker}: agreement {:.3}",
            agreement.agreement
        );
    }
}
