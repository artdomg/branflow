use std::collections::HashSet;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use crate::models::{AppSettings, CreateActionItemPayload, MeetingDetail, TranscriptSegment};

#[derive(Deserialize)]
struct LlmExtractedItem {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    assignee: String,
    #[serde(default)]
    priority: String,
    #[serde(default, rename = "sourceQuote")]
    source_quote: String,
}

pub async fn extract_action_items(
    detail: &MeetingDetail,
    settings: &AppSettings,
) -> Result<Vec<CreateActionItemPayload>> {
    let raw_candidates = if settings.llm_provider == "ollama"
        || settings.llm_provider == "openai_compatible"
    {
        match extract_with_llm(detail, settings).await {
            Ok(items) if !items.is_empty() => items,
            _ => extract_local_deterministic(detail, &settings.ui_language),
        }
    } else {
        extract_local_deterministic(detail, &settings.ui_language)
    };

    // Deduplicate against already saved action items in this meeting
    let existing_seg_ids: HashSet<String> = detail
        .action_items
        .iter()
        .filter_map(|a| a.source_segment_id.clone())
        .collect();
    let existing_titles: HashSet<String> = detail
        .action_items
        .iter()
        .map(|a| normalize_key(&a.title))
        .collect();

    let mut seen_titles = existing_titles;
    let mut filtered = Vec::new();

    for item in raw_candidates {
        if let Some(ref seg_id) = item.source_segment_id {
            if existing_seg_ids.contains(seg_id) {
                continue;
            }
        }
        let key = normalize_key(&item.title);
        if key.len() < 4 || seen_titles.contains(&key) {
            continue;
        }
        seen_titles.insert(key);
        filtered.push(item);
    }

    Ok(filtered)
}

async fn extract_with_llm(
    detail: &MeetingDetail,
    settings: &AppSettings,
) -> Result<Vec<CreateActionItemPayload>> {
    #[derive(Serialize)]
    struct Req {
        model: String,
        messages: Vec<Msg>,
        temperature: f32,
    }
    #[derive(Serialize, Deserialize)]
    struct Msg {
        role: String,
        content: String,
    }
    #[derive(Deserialize)]
    struct Resp {
        choices: Vec<Choice>,
    }
    #[derive(Deserialize)]
    struct Choice {
        message: Msg,
    }

    let transcript = detail
        .segments
        .iter()
        .map(|s| format!("[{}] {}: {}", format_ms(s.start_ms), s.speaker_label, s.text))
        .collect::<Vec<_>>()
        .join("\n");

    if transcript.trim().is_empty() && detail.meeting.raw_notes.trim().is_empty() {
        return Ok(Vec::new());
    }

    let is_en = settings.ui_language == "en";
    let system_prompt = if is_en {
        "Extract concrete, ticket-ready action items from the meeting transcript and notes. \
Respond ONLY with a valid JSON array (no markdown fences) of objects with fields: \
{\"title\": string (concise imperative ticket title, <= 90 chars), \"description\": string (Markdown context with quote), \
\"assignee\": string (speaker name or empty), \"priority\": \"urgent\"|\"high\"|\"medium\"|\"low\", \"sourceQuote\": string}."
    } else {
        "Extrae action items concretos listos para convertirse en tickets a partir de la transcripcion y notas de la reunion. \
Responde UNICAMENTE con un arreglo JSON valido (sin bloques markdown) de objetos con los campos: \
{\"title\": string (titulo conciso de ticket, <= 90 caracteres), \"description\": string (contexto en Markdown con cita), \
\"assignee\": string (nombre del hablante o vacio), \"priority\": \"urgent\"|\"high\"|\"medium\"|\"low\", \"sourceQuote\": string}."
    };

    let user_prompt = format!(
        "Meeting: {}\n\nNotes:\n{}\n\nTranscript:\n{}",
        detail.meeting.title, detail.meeting.raw_notes, transcript
    );

    let base = settings.llm_base_url.trim_end_matches('/');
    let url = format!("{}/chat/completions", base);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()?;

    let mut req = client.post(&url).json(&Req {
        model: settings.llm_model.clone(),
        messages: vec![
            Msg {
                role: "system".to_string(),
                content: system_prompt.to_string(),
            },
            Msg {
                role: "user".to_string(),
                content: user_prompt,
            },
        ],
        temperature: 0.15,
    });

    if !settings.llm_api_key.trim().is_empty() {
        req = req.bearer_auth(settings.llm_api_key.trim());
    }

    let resp = req.send().await.context("LLM request failed")?;
    if !resp.status().is_success() {
        return Err(anyhow!("LLM HTTP {}", resp.status()));
    }

    let parsed: Resp = resp.json().await?;
    let raw_content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .unwrap_or_default();

    let json_slice = extract_json_array(&raw_content)
        .ok_or_else(|| anyhow!("No JSON array in LLM response"))?;
    let items: Vec<LlmExtractedItem> = serde_json::from_str(json_slice)?;

    Ok(items
        .into_iter()
        .filter(|i| !i.title.trim().is_empty())
        .map(|i| CreateActionItemPayload {
            meeting_id: detail.meeting.id.clone(),
            title: i.title.trim().to_string(),
            description: Some(i.description),
            assignee: Some(i.assignee),
            priority: Some(normalize_priority(&i.priority)),
            labels: Some(Vec::new()),
            source_segment_id: None,
            source_quote: Some(i.source_quote),
        })
        .collect())
}

fn extract_json_array(raw: &str) -> Option<&str> {
    let start = raw.find('[')?;
    let end = raw.rfind(']')?;
    if end > start {
        Some(&raw[start..=end])
    } else {
        None
    }
}

pub fn extract_local_deterministic(
    detail: &MeetingDetail,
    ui_language: &str,
) -> Vec<CreateActionItemPayload> {
    let is_en = ui_language == "en";
    let mut results = Vec::new();

    let action_cues = [
        // Spanish commitments & tasks
        "yo prepar",
        "yo revis",
        "yo valid",
        "yo envi",
        "yo compart",
        "yo hago",
        "yo creo",
        "yo actualiz",
        "yo configur",
        "yo arregl",
        "yo implement",
        "me encarg",
        "voy a ",
        "vamos a ",
        "necesitamos ",
        "hay que ",
        "tenemos que ",
        "pendiente",
        "falta ",
        "quedo en ",
        "quedó en ",
        "agendar ",
        "enviar ",
        "compartir ",
        "revisar ",
        "validar ",
        "preparar ",
        "implementar ",
        "arreglar ",
        "confirmar ",
        // English commitments & tasks
        "i will ",
        "i'll ",
        "we need to ",
        "need to ",
        "let's ",
        "action item",
        "follow up",
        "todo",
        "make sure to ",
        "take care of ",
        "can you ",
        "please send",
        "please review",
        "please update",
    ];

    // 1. Extract from speaker-attributed transcript segments
    for seg in &detail.segments {
        let lower = seg.text.to_lowercase();
        if action_cues.iter().any(|c| lower.contains(c)) {
            let title = derive_ticket_title(&seg.text);
            if title.len() < 6 {
                continue;
            }
            let priority = infer_priority(&lower);
            let description = build_segment_description(detail, seg, is_en);

            results.push(CreateActionItemPayload {
                meeting_id: detail.meeting.id.clone(),
                title,
                description: Some(description),
                assignee: Some(seg.speaker_label.clone()),
                priority: Some(priority.to_string()),
                labels: Some(Vec::new()),
                source_segment_id: Some(seg.id.clone()),
                source_quote: Some(format!(
                    "[{}] {}: {}",
                    format_ms(seg.start_ms),
                    seg.speaker_label,
                    seg.text
                )),
            });
        }
    }

    // 2. Also pick explicit unchecked tasks / pending items from manual raw_notes
    for raw_line in detail.meeting.raw_notes.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_lowercase();
        let is_explicit_task = trimmed.starts_with("- [ ]")
            || trimmed.starts_with("* [ ]")
            || lower.starts_with("todo:")
            || lower.starts_with("pendiente")
            || lower.starts_with("- pendiente")
            || lower.starts_with("- confirmar")
            || lower.starts_with("- validar")
            || lower.starts_with("- revisar");

        if is_explicit_task {
            let cleaned = trimmed
                .trim_start_matches(['-', '*', '•'])
                .trim()
                .trim_start_matches("[ ]")
                .trim()
                .trim_start_matches("TODO:")
                .trim_start_matches("todo:")
                .trim_start_matches("Pendiente:")
                .trim_start_matches("Pendiente ")
                .trim_start_matches("pendiente ")
                .trim();

            if cleaned.len() >= 6 {
                let title = capitalize_first(cleaned);
                let desc = if is_en {
                    format!(
                        "Extracted from notes in **{}**.\n\n> {}",
                        detail.meeting.title, trimmed
                    )
                } else {
                    format!(
                        "Extraído de las notas de **{}**.\n\n> {}",
                        detail.meeting.title, trimmed
                    )
                };
                results.push(CreateActionItemPayload {
                    meeting_id: detail.meeting.id.clone(),
                    title,
                    description: Some(desc),
                    assignee: Some(String::new()),
                    priority: Some(infer_priority(&lower).to_string()),
                    labels: Some(Vec::new()),
                    source_segment_id: None,
                    source_quote: Some(trimmed.to_string()),
                });
            }
        }
    }

    results
}

fn build_segment_description(
    detail: &MeetingDetail,
    seg: &TranscriptSegment,
    is_en: bool,
) -> String {
    if is_en {
        format!(
            "Action item detected in **{}** ({}).\n\n- **Speaker:** {}\n- **Timestamp:** {}\n\n> \"{}\"",
            detail.meeting.title,
            detail.meeting.platform,
            seg.speaker_label,
            format_ms(seg.start_ms),
            seg.text
        )
    } else {
        format!(
            "Action item detectado en **{}** ({}).\n\n- **Hablante:** {}\n- **Marca de tiempo:** {}\n\n> \"{}\"",
            detail.meeting.title,
            detail.meeting.platform,
            seg.speaker_label,
            format_ms(seg.start_ms),
            seg.text
        )
    }
}

/// Converts conversational speech into a crisp, readable ticket title.
fn derive_ticket_title(text: &str) -> String {
    let trimmed = text.trim();

    // If there are multiple sentences, prefer the sentence that carries the commitment verb
    let sentences: Vec<&str> = trimmed
        .split(['.', ';'])
        .map(|s| s.trim())
        .filter(|s| s.len() >= 6)
        .collect();

    let best = sentences
        .iter()
        .copied()
        .find(|s| {
            let l = s.to_lowercase();
            [
                "yo ", "me encarg", "voy a", "vamos a", "necesitamos", "hay que", "i will",
                "i'll", "need to", "prepar", "revis", "valid", "envi", "compart", "confirm",
            ]
            .iter()
            .any(|k| l.contains(k))
        })
        .unwrap_or(trimmed);

    let mut clean = best.trim().to_string();

    // Normalize common conversational lead-ins
    let rewrites: &[(&str, &str)] = &[
        ("y yo preparo ", "Preparar "),
        ("yo preparo ", "Preparar "),
        ("y yo reviso ", "Revisar "),
        ("yo reviso ", "Revisar "),
        ("y yo valido hoy ", "Validar "),
        ("yo valido hoy ", "Validar "),
        ("yo valido ", "Validar "),
        ("y yo envío ", "Enviar "),
        ("yo envío ", "Enviar "),
        ("yo envio ", "Enviar "),
        ("y yo comparto ", "Compartir "),
        ("yo comparto ", "Compartir "),
        ("me encargo de ", ""),
        ("voy a ", ""),
        ("vamos a ", ""),
        ("necesitamos ", ""),
        ("hay que ", ""),
        ("tenemos que ", ""),
        ("i will ", ""),
        ("i'll ", ""),
        ("we need to ", ""),
        ("let's ", ""),
    ];

    let lower = clean.to_lowercase();
    for (prefix, replacement) in rewrites {
        if lower.starts_with(prefix) {
            let rest = &clean[prefix.len()..];
            clean = format!("{}{}", replacement, rest.trim());
            break;
        }
    }

    let capped = capitalize_first(&clean);
    // Keep ticket title concise (<= 96 chars)
    if capped.chars().count() > 96 {
        let mut s: String = capped.chars().take(93).collect();
        if let Some(last_space) = s.rfind(' ') {
            s.truncate(last_space);
        }
        format!("{}...", s.trim_end_matches([',', ';', ':']))
    } else {
        capped
    }
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn infer_priority(lower: &str) -> &'static str {
    if [
        "urgente", "crítico", "critico", "bloquea", "asap", "urgent", "critical", "blocker",
    ]
    .iter()
    .any(|k| lower.contains(k))
    {
        "urgent"
    } else if [
        "hoy",
        "lanzamiento",
        "demo",
        "priorizar",
        "prioridad",
        "antes del",
        "today",
        "launch",
        "deadline",
        "high priority",
    ]
    .iter()
    .any(|k| lower.contains(k))
    {
        "high"
    } else {
        "medium"
    }
}

fn normalize_priority(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "urgent" => "urgent".to_string(),
        "high" => "high".to_string(),
        "low" => "low".to_string(),
        _ => "medium".to_string(),
    }
}

fn normalize_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn format_ms(ms: i64) -> String {
    let total_secs = (ms.max(0) / 1000) as u64;
    let m = total_secs / 60;
    let s = total_secs % 60;
    format!("{:02}:{:02}", m, s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Meeting;

    #[test]
    fn extracts_clean_action_items_from_spanish_and_english_transcript() {
        let detail = MeetingDetail {
            meeting: Meeting {
                id: "m1".into(),
                title: "Sync producto".into(),
                created_at: "2026-12-04T12:00:00Z".into(),
                updated_at: "2026-12-04T12:00:00Z".into(),
                started_at: None,
                ended_at: None,
                duration_secs: 60.0,
                platform: "google_meet".into(),
                folder: "Producto".into(),
                language: "".into(),
                raw_notes: "- [ ] Confirmar fecha del beta con clientes".into(),
                enhanced_notes: "".into(),
                template_id: "executive_summary".into(),
                audio_path: None,
                status: "completed".into(),
            },
            speakers: vec![],
            segments: vec![
                TranscriptSegment {
                    id: "s1".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk1".into(),
                    speaker_label: "Sofía".into(),
                    speaker_color: "#2563EB".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 44000,
                    end_ms: 56000,
                    text: "Yo preparo el guion de prueba para la demo interna del jueves.".into(),
                    confidence: 0.96,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
                TranscriptSegment {
                    id: "s2".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk2".into(),
                    speaker_label: "Alex".into(),
                    speaker_color: "#C2410C".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 60000,
                    end_ms: 70000,
                    text: "I'll update the Linear roadmap before today's release.".into(),
                    confidence: 0.95,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
            ],
            action_items: vec![],
        };

        let items = extract_local_deterministic(&detail, "es");
        assert_eq!(items.len(), 3);
        assert!(items[0].title.starts_with("Preparar el guion"));
        assert_eq!(items[0].assignee.as_deref(), Some("Sofía"));
        assert_eq!(items[0].priority.as_deref(), Some("high"));
        assert_eq!(items[1].assignee.as_deref(), Some("Alex"));
        assert_eq!(items[2].title, "Confirmar fecha del beta con clientes");
    }
}
