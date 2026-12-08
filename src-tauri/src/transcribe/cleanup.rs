use anyhow::{anyhow, Result};
use serde::Deserialize;

use crate::ai_runner::{is_external_ai_provider, run_ai_prompt};
use crate::models::{AppSettings, MeetingDetail, TranscriptSegment};

use super::clean_whisper_output;

#[derive(Debug, Clone)]
pub enum SegmentCleanupOp {
    Edit { id: String, new_text: String },
    Delete { id: String },
}

#[derive(Debug, Clone)]
pub struct CleanupPlan {
    pub ops: Vec<SegmentCleanupOp>,
    pub engine_used: String,
}

#[derive(Debug, Deserialize)]
struct AiCleanupItem {
    index: usize,
    action: String,
    #[serde(default)]
    text: String,
}

/// Uses the configured AI CLI/LLM (or local glossary/artifact fallback) to repair ASR errors,
/// technical vocabulary, Spanglish mishearings, and Whisper hallucinations while strictly
/// preserving original meaning, speaker attribution, and timestamps.
pub async fn build_transcript_cleanup_plan(
    detail: &MeetingDetail,
    settings: &AppSettings,
) -> Result<CleanupPlan> {
    if detail.segments.is_empty() {
        return Ok(CleanupPlan {
            ops: Vec::new(),
            engine_used: settings.llm_provider.clone(),
        });
    }

    if is_external_ai_provider(&settings.llm_provider) {
        match cleanup_with_ai(detail, settings).await {
            Ok(ops) => {
                return Ok(CleanupPlan {
                    ops,
                    engine_used: settings.llm_provider.clone(),
                });
            }
            Err(err) => {
                return Err(anyhow!(
                    "No se pudo limpiar la transcripción con {}: {}",
                    settings.llm_provider,
                    err
                ));
            }
        }
    }

    // Built-in offline cleanup fallback (artifact stripping + custom vocabulary casing + punctuation)
    let ops = cleanup_offline(&detail.segments, &settings.custom_vocabulary);
    Ok(CleanupPlan {
        ops,
        engine_used: "local_builtin".to_string(),
    })
}

async fn cleanup_with_ai(
    detail: &MeetingDetail,
    settings: &AppSettings,
) -> Result<Vec<SegmentCleanupOp>> {
    let batch_size = 50usize;
    let mut all_ops: Vec<SegmentCleanupOp> = Vec::new();
    let vocab = settings.custom_vocabulary.trim();
    let notes_preview: String = detail.meeting.raw_notes.trim().chars().take(1200).collect();

    let system_prompt = "\
You are an expert speech-to-text (ASR) transcript proofreader for meeting recordings.\n\
Your ONLY job is to fix speech recognition errors (misheard words, broken phonetics, Spanglish/technical terms, punctuation, casing) and flag pure Whisper noise/hallucinations for deletion.\n\
STRICT RULES:\n\
1. NEVER invent new facts, summarize, paraphrase away details, or translate into a different language. Keep the exact language(s) spoken in each turn (including natural Spanglish).\n\
2. Use the meeting title, notes, custom glossary, and neighboring turns to fix obvious phonetic ASR mistakes (e.g. misheard product names, tech jargon, broken words across cuts).\n\
3. If a segment is clearly a Whisper hallucination (e.g. 'Gracias por ver', random subtitles, repeated gibberish, unintelligible noise that makes zero sense in context), mark it with action \"delete\".\n\
4. ONLY include segments that genuinely need an \"edit\" or \"delete\". Omit segments that are already accurate.\n\
5. Return ONLY a raw JSON array (no markdown fences, no commentary). Schema:\n\
[{\"index\": 0, \"action\": \"edit\", \"text\": \"corrected text\"}, {\"index\": 4, \"action\": \"delete\"}]\n\
If every segment is already accurate, return [].";

    let total = detail.segments.len();
    let mut offset = 0usize;

    while offset < total {
        let end = (offset + batch_size).min(total);
        let batch = &detail.segments[offset..end];

        let mut user_prompt = String::new();
        user_prompt.push_str(&format!("Meeting title: {}\n", detail.meeting.title));
        if !vocab.is_empty() {
            user_prompt.push_str(&format!("Custom glossary / proper nouns: {}\n", vocab));
        }
        if !notes_preview.is_empty() {
            user_prompt.push_str(&format!(
                "User notes (context for names & terms):\n{}\n",
                notes_preview
            ));
        }

        // Include up to 4 preceding turns as read-only context for batches after the first
        if offset > 0 {
            let ctx_start = offset.saturating_sub(4);
            user_prompt.push_str("\nPreceding context (do NOT edit these):\n");
            for seg in &detail.segments[ctx_start..offset] {
                user_prompt.push_str(&format!("- {}: {}\n", seg.speaker_label, seg.text));
            }
        }

        user_prompt.push_str("\nTranscript turns to proofread:\n");
        for (local_i, seg) in batch.iter().enumerate() {
            let global_idx = offset + local_i;
            user_prompt.push_str(&format!(
                "[{}] {} (conf {:.0}%): {}\n",
                global_idx,
                seg.speaker_label,
                seg.confidence * 100.0,
                seg.text
            ));
        }

        let raw = run_ai_prompt(settings, system_prompt, &user_prompt, &[], 0.1).await?;
        let parsed = parse_cleanup_json(&raw)?;

        for item in parsed {
            if item.index < offset || item.index >= end {
                continue;
            }
            let seg = &detail.segments[item.index];
            match item.action.trim().to_lowercase().as_str() {
                "delete" | "remove" => {
                    // Safety guardrail: never let AI cleanup delete substantial spoken turns.
                    // Only short/low-confidence turns or obvious Whisper hallucinations can be deleted.
                    let is_substantial = seg.text.trim().len() > 80 && seg.confidence >= 0.45;
                    let is_known_hallucination = clean_whisper_output(&seg.text).is_empty();
                    if !is_substantial || is_known_hallucination {
                        all_ops.push(SegmentCleanupOp::Delete { id: seg.id.clone() });
                    }
                }
                "edit" | "fix" | "update" => {
                    let cleaned = item.text.trim().to_string();
                    if cleaned.is_empty() || cleaned == seg.text.trim() {
                        continue;
                    }
                    // Safety guardrail: reject runaway LLM expansions that invent new sentences
                    let max_allowed = (seg.text.len() * 5 / 2) + 48;
                    if cleaned.len() > max_allowed {
                        continue;
                    }
                    all_ops.push(SegmentCleanupOp::Edit {
                        id: seg.id.clone(),
                        new_text: cleaned,
                    });
                }
                _ => {}
            }
        }

        offset = end;
    }

    Ok(all_ops)
}

fn parse_cleanup_json(raw: &str) -> Result<Vec<AiCleanupItem>> {
    let trimmed = raw.trim();
    if let Ok(items) = serde_json::from_str::<Vec<AiCleanupItem>>(trimmed) {
        return Ok(items);
    }

    // Extract first JSON array bracket span if wrapped in prose or ```json fences
    if let (Some(start), Some(end)) = (trimmed.find('['), trimmed.rfind(']')) {
        if end > start {
            let slice = &trimmed[start..=end];
            if let Ok(items) = serde_json::from_str::<Vec<AiCleanupItem>>(slice) {
                return Ok(items);
            }
        }
    }

    Err(anyhow!(
        "La IA no devolvió una lista JSON válida para limpiar la transcripción."
    ))
}

fn cleanup_offline(
    segments: &[TranscriptSegment],
    custom_vocabulary: &str,
) -> Vec<SegmentCleanupOp> {
    let glossary: Vec<String> = custom_vocabulary
        .split(|c: char| c == ',' || c == '\n' || c == ';')
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() >= 2)
        .collect();

    let mut ops = Vec::new();
    for seg in segments {
        let base_clean = clean_whisper_output(&seg.text);
        if base_clean.is_empty() {
            ops.push(SegmentCleanupOp::Delete { id: seg.id.clone() });
            continue;
        }

        let mut next = base_clean;
        // Apply exact case-insensitive glossary normalization (e.g. "branflow" -> "BranFlow")
        for term in &glossary {
            next = replace_word_case_insensitive(&next, term);
        }

        // Capitalize first letter if lowercase
        if let Some(first) = next.chars().next() {
            if first.is_lowercase() {
                let mut chars = next.chars();
                let upper: String = chars.next().unwrap().to_uppercase().collect();
                next = format!("{}{}", upper, chars.as_str());
            }
        }

        if next != seg.text.trim() {
            ops.push(SegmentCleanupOp::Edit {
                id: seg.id.clone(),
                new_text: next,
            });
        }
    }
    ops
}

fn replace_word_case_insensitive(text: &str, canonical: &str) -> String {
    let target_lower = canonical.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut changed = false;
    let replaced: Vec<String> = words
        .into_iter()
        .map(|w| {
            let trimmed = w.trim_matches(|c: char| !c.is_alphanumeric());
            if trimmed.to_lowercase() == target_lower && trimmed != canonical {
                changed = true;
                w.replacen(trimmed, canonical, 1)
            } else {
                w.to_string()
            }
        })
        .collect();
    if changed {
        replaced.join(" ")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_cleanup_json() {
        let raw = "```json\n[{\"index\": 1, \"action\": \"edit\", \"text\": \"Revisamos BranFlow hoy.\"}, {\"index\": 2, \"action\": \"delete\"}]\n```";
        let items = parse_cleanup_json(raw).expect("parse json");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].index, 1);
        assert_eq!(items[0].action, "edit");
        assert_eq!(items[1].action, "delete");
    }

    #[test]
    fn offline_cleanup_applies_glossary_and_removes_hallucinations() {
        let segs = vec![
            TranscriptSegment {
                id: "s1".into(),
                meeting_id: "m1".into(),
                speaker_id: "spk".into(),
                speaker_label: "Tú".into(),
                speaker_color: "#1F6F54".into(),
                is_local_user: true,
                source: "mic".into(),
                start_ms: 0,
                end_ms: 2000,
                text: "vamos a probar branflow con linear hoy".into(),
                confidence: 0.9,
                created_at: String::new(),
            },
            TranscriptSegment {
                id: "s2".into(),
                meeting_id: "m1".into(),
                speaker_id: "spk".into(),
                speaker_label: "Tú".into(),
                speaker_color: "#1F6F54".into(),
                is_local_user: true,
                source: "mic".into(),
                start_ms: 2000,
                end_ms: 4000,
                text: "Gracias por ver el video y suscríbete".into(),
                confidence: 0.4,
                created_at: String::new(),
            },
        ];

        let ops = cleanup_offline(&segs, "BranFlow, Linear");
        assert_eq!(ops.len(), 2);
        match &ops[0] {
            SegmentCleanupOp::Edit { id, new_text } => {
                assert_eq!(id, "s1");
                assert_eq!(new_text, "Vamos a probar BranFlow con Linear hoy");
            }
            _ => panic!("Expected edit on s1"),
        }
        match &ops[1] {
            SegmentCleanupOp::Delete { id } => assert_eq!(id, "s2"),
            _ => panic!("Expected delete on s2"),
        }
    }
}
