use std::collections::HashSet;

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};

use crate::ai_runner::{is_external_ai_provider, run_ai_prompt};
use crate::models::{AppSettings, CreateActionItemPayload, MeetingDetail, TranscriptSegment};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractionOutcome {
    pub candidates: Vec<CreateActionItemPayload>,
    pub engine_used: String,
    pub fallback_notice: Option<String>,
}

#[derive(Deserialize)]
struct LlmExtractedItem {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    assignee: String,
    #[serde(default)]
    priority: String,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default, rename = "sourceSegmentIndex")]
    source_segment_index: Option<usize>,
    #[serde(default, rename = "sourceQuote")]
    source_quote: String,
}

/// Analyzes the full meeting transcript & notes to extract well-scoped, ticket-ready action items.
/// Uses the configured AI CLI/LLM (`claude_cli`, `codex_cli`, `ollama`, `openai_compatible`) to
/// semantically decide when to SPLIT a multi-task dialogue into separate tickets vs GROUP related
/// turns into one ticket, falling back automatically to the local clause-aware analyzer offline.
pub async fn extract_action_items(
    detail: &MeetingDetail,
    settings: &AppSettings,
) -> Result<ExtractionOutcome> {
    let (raw_candidates, engine_used, fallback_notice) =
        if is_external_ai_provider(&settings.llm_provider) {
            match extract_with_ai(detail, settings).await {
                Ok(items) => (items, settings.llm_provider.clone(), None),
                Err(err) => {
                    let local = extract_local_clause_aware(detail, &settings.ui_language);
                    (
                        local,
                        "local_builtin".to_string(),
                        Some(format!("{}", err)),
                    )
                }
            }
        } else {
            (
                extract_local_clause_aware(detail, &settings.ui_language),
                "local_builtin".to_string(),
                None,
            )
        };

    // Deduplicate against already saved action items in this meeting by normalized title
    // (NOT solely by source_segment_id, because one dialogue can legitimately produce multiple items!)
    let mut seen_titles: HashSet<String> = detail
        .action_items
        .iter()
        .map(|a| normalize_key(&a.title))
        .collect();

    let mut filtered = Vec::new();
    for item in raw_candidates {
        let key = normalize_key(&item.title);
        if key.len() < 4 || seen_titles.contains(&key) {
            continue;
        }
        seen_titles.insert(key);
        filtered.push(item);
    }

    Ok(ExtractionOutcome {
        candidates: filtered,
        engine_used,
        fallback_notice,
    })
}

async fn extract_with_ai(
    detail: &MeetingDetail,
    settings: &AppSettings,
) -> Result<Vec<CreateActionItemPayload>> {
    let transcript = detail
        .segments
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            format!(
                "[#{} | {}] {}: {}",
                idx,
                format_ms(s.start_ms),
                s.speaker_label,
                s.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    if transcript.trim().is_empty() && detail.meeting.raw_notes.trim().is_empty() {
        return Ok(Vec::new());
    }

    let is_en = settings.ui_language == "en";
    let existing_list = if detail.action_items.is_empty() {
        String::new()
    } else {
        let titles = detail
            .action_items
            .iter()
            .map(|a| format!("- {}", a.title))
            .collect::<Vec<_>>()
            .join("\n");
        format!("\nAlready extracted action items (do not duplicate):\n{}\n", titles)
    };

    let system_prompt = if is_en {
        "You are an expert product & engineering PM extracting ticket-ready action items from a call transcript and notes.\n\
Critical decomposition rules:\n\
1. Read the ENTIRE transcript first before deciding what tickets to create.\n\
2. SPLIT a single spoken turn into MULTIPLE separate atomic action items whenever it contains distinct deliverables, different assignees, or independent tasks.\n\
3. GROUP multiple turns (even across speakers) into ONE cohesive action item whenever people are clarifying, scoping, or adding details to the same deliverable.\n\
4. Ignore vague chitchat or pure status updates with no follow-up action.\n\
5. Write crisp imperative ticket titles (<= 85 chars) and clear Markdown descriptions with context, acceptance notes, and verbatim quotes.\n\
6. Respond ONLY with a valid JSON array (no markdown fences, no commentary) where each object has:\n\
{\"title\": string, \"description\": string, \"assignee\": string, \"priority\": \"urgent\"|\"high\"|\"medium\"|\"low\", \"labels\": string[], \"sourceSegmentIndex\": number|null, \"sourceQuote\": string}."
    } else {
        "Eres un PM técnico experto extrayendo action items listos para convertirse en tickets de GitHub o Linear a partir de una transcripción y notas.\n\
Reglas críticas de descomposición:\n\
1. Analiza TODA la conversación antes de decidir cuántos tickets crear.\n\
2. SEPARA un solo diálogo en MÚLTIPLES action items atómicos cuando incluya varios entregables distintos, distintos responsables o tareas independientes.\n\
3. AGRUPA varios turnos (incluso de distintos hablantes) en UN SOLO action item cuando estén detallando o refinando el mismo entregable.\n\
4. Ignora comentarios generales o saludos sin compromiso concreto.\n\
5. Redacta títulos concisos en infinitivo (<= 85 caracteres) y descripciones claras en Markdown con contexto, detalles y cita textual.\n\
6. Responde ÚNICAMENTE con un arreglo JSON válido (sin bloques markdown ni texto extra) donde cada objeto tenga:\n\
{\"title\": string, \"description\": string, \"assignee\": string, \"priority\": \"urgent\"|\"high\"|\"medium\"|\"low\", \"labels\": string[], \"sourceSegmentIndex\": number|null, \"sourceQuote\": string}."
    };

    let user_prompt = format!(
        "Meeting: {}\nPlatform: {}\nProject: {}\n{}\n### User notes:\n{}\n\n### Numbered transcript:\n{}",
        detail.meeting.title,
        detail.meeting.platform,
        if detail.meeting.project_target_name.is_empty() {
            "(none)"
        } else {
            &detail.meeting.project_target_name
        },
        existing_list,
        if detail.meeting.raw_notes.trim().is_empty() {
            "(none)"
        } else {
            detail.meeting.raw_notes.trim()
        },
        if transcript.is_empty() {
            "(none)"
        } else {
            &transcript
        }
    );

    let raw_content = run_ai_prompt(settings, system_prompt, &user_prompt, &[], 0.15).await?;
    let json_slice = extract_json_array(&raw_content)
        .ok_or_else(|| anyhow!("La respuesta de IA no devolvió un arreglo JSON válido."))?;
    let items: Vec<LlmExtractedItem> = serde_json::from_str(json_slice)
        .map_err(|e| anyhow!("No se pudo interpretar el JSON de action items: {}", e))?;

    Ok(items
        .into_iter()
        .filter(|i| !i.title.trim().is_empty())
        .map(|i| {
            let linked_seg = i
                .source_segment_index
                .and_then(|idx| detail.segments.get(idx));
            let source_seg_id = linked_seg.map(|s| s.id.clone());
            let quote = if !i.source_quote.trim().is_empty() {
                i.source_quote.trim().to_string()
            } else if let Some(seg) = linked_seg {
                format!(
                    "[{}] {}: {}",
                    format_ms(seg.start_ms),
                    seg.speaker_label,
                    seg.text
                )
            } else {
                String::new()
            };

            CreateActionItemPayload {
                meeting_id: detail.meeting.id.clone(),
                title: i.title.trim().to_string(),
                description: Some(i.description.trim().to_string()),
                assignee: Some(i.assignee.trim().to_string()),
                priority: Some(normalize_priority(&i.priority)),
                labels: Some(
                    i.labels
                        .into_iter()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .take(4)
                        .collect(),
                ),
                source_segment_id: source_seg_id,
                source_quote: Some(quote),
            }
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

// =========================================================================
// Clause-Aware Offline Fallback (Splits multi-task dialogues & groups related turns)
// =========================================================================

struct DraftCandidate {
    title: String,
    description: String,
    assignee: String,
    priority: &'static str,
    source_segment_id: Option<String>,
    source_quote: String,
    start_ms: i64,
    keywords: HashSet<String>,
}

pub fn extract_local_clause_aware(
    detail: &MeetingDetail,
    ui_language: &str,
) -> Vec<CreateActionItemPayload> {
    let is_en = ui_language == "en";
    let speaker_names: Vec<String> = detail.speakers.iter().map(|s| s.label.clone()).collect();
    let mut drafts: Vec<DraftCandidate> = Vec::new();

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
        "le pido a ",
        "pedirle a ",
        "que actualice",
        "que revise",
        "que prepare",
        "que envíe",
        "que envie",
        "agendar ",
        "enviar ",
        "compartir ",
        "revisar ",
        "validar ",
        "preparar ",
        "implementar ",
        "arreglar ",
        "actualizar ",
        "migrar ",
        "confirmar ",
        "dejamos ",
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
        "ask ",
        "please send",
        "please review",
        "please update",
    ];

    // 1. Split each dialogue into independent clauses so 1 turn can produce multiple atomic action items
    for seg in &detail.segments {
        let clauses = split_dialogue_into_clauses(&seg.text);
        for clause in clauses {
            let lower = clause.to_lowercase();
            if !action_cues.iter().any(|c| lower.contains(c)) {
                continue;
            }

            let title = derive_ticket_title(&clause);
            if title.len() < 6 {
                continue;
            }

            // Detect delegated assignee if another participant is named in this clause
            let assignee = infer_clause_assignee(&clause, &seg.speaker_label, &speaker_names);
            let priority = infer_priority(&lower);
            let quote = format!(
                "[{}] {}: {}",
                format_ms(seg.start_ms),
                seg.speaker_label,
                clause.trim()
            );
            let description = build_clause_description(detail, seg, &clause, &assignee, is_en);
            let keywords = extract_keywords(&title);

            // Check if this clause elaborates the immediately preceding candidate within 25s
            // (same topic + same/compatible owner) -> GROUP into 1 richer action item!
            let should_merge_idx = drafts.iter().rposition(|prev| {
                let close_in_time = (seg.start_ms - prev.start_ms).abs() <= 25_000;
                let different_segment = prev.source_segment_id.as_deref() != Some(seg.id.as_str());
                let overlap = keywords
                    .iter()
                    .filter(|k| prev.keywords.contains(*k))
                    .count();
                let compatible_owner = prev.assignee.is_empty()
                    || assignee.is_empty()
                    || prev.assignee.eq_ignore_ascii_case(&assignee);
                close_in_time && different_segment && overlap >= 2 && compatible_owner
            });

            if let Some(idx) = should_merge_idx {
                let target = &mut drafts[idx];
                target.description.push_str(&format!("\n\n> \"{}\"", clause.trim()));
                target.source_quote.push_str(&format!("\n{}", quote));
                target.priority = higher_priority(target.priority, priority);
                if target.assignee.is_empty() && !assignee.is_empty() {
                    target.assignee = assignee;
                }
                for kw in keywords {
                    target.keywords.insert(kw);
                }
            } else {
                drafts.push(DraftCandidate {
                    title,
                    description,
                    assignee,
                    priority,
                    source_segment_id: Some(seg.id.clone()),
                    source_quote: quote,
                    start_ms: seg.start_ms,
                    keywords,
                });
            }
        }
    }

    // 2. Also pick explicit unchecked tasks / pending bullets from manual raw_notes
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
                let keywords = extract_keywords(&title);
                // Avoid duplicating a task already captured from transcript
                let already_covered = drafts.iter().any(|d| {
                    keywords
                        .iter()
                        .filter(|k| d.keywords.contains(*k))
                        .count()
                        >= 2
                });
                if already_covered {
                    continue;
                }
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
                drafts.push(DraftCandidate {
                    title,
                    description: desc,
                    assignee: String::new(),
                    priority: infer_priority(&lower),
                    source_segment_id: None,
                    source_quote: trimmed.to_string(),
                    start_ms: 0,
                    keywords,
                });
            }
        }
    }

    drafts
        .into_iter()
        .map(|d| CreateActionItemPayload {
            meeting_id: detail.meeting.id.clone(),
            title: d.title,
            description: Some(d.description),
            assignee: Some(d.assignee),
            priority: Some(d.priority.to_string()),
            labels: Some(Vec::new()),
            source_segment_id: d.source_segment_id,
            source_quote: Some(d.source_quote),
        })
        .collect()
}

/// Splits a spoken turn into independent clauses whenever multiple deliverables are chained together.
fn split_dialogue_into_clauses(text: &str) -> Vec<String> {
    // First split on sentence boundaries ('.', ';', '\n')
    let mut chunks: Vec<String> = text
        .split(['.', ';', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| s.len() >= 6)
        .collect();

    // Then split compound sentences on explicit multi-task conjunctions (case-insensitive)
    let split_markers = [
        ", y también ",
        " y también ",
        ", y tambien ",
        " y tambien ",
        ", además ",
        " además ",
        ", ademas ",
        " ademas ",
        ", por otro lado ",
        " por otro lado ",
        ", y luego ",
        ", y yo ",
        ", y le pido ",
        ", también ",
        ", tambien ",
        ", and also ",
        " and also ",
        ", plus ",
        ", and i'll ",
        ", and i will ",
        ", and we need to ",
        ", and ask ",
    ];

    for marker in split_markers {
        let mut next = Vec::new();
        for chunk in chunks {
            let mut rest = chunk.as_str();
            loop {
                let lower = rest.to_lowercase();
                if let Some(pos) = lower.find(marker) {
                    let left = rest[..pos].trim();
                    if left.len() >= 6 {
                        next.push(left.to_string());
                    }
                    rest = rest[pos + marker.len()..].trim();
                } else {
                    if rest.len() >= 6 {
                        next.push(rest.to_string());
                    }
                    break;
                }
            }
        }
        chunks = next;
    }

    chunks
}

fn infer_clause_assignee(
    clause: &str,
    default_speaker: &str,
    known_speakers: &[String],
) -> String {
    let lower = clause.to_lowercase();

    // Check if the clause delegates work to another named speaker (e.g. "le pido a Mateo que...", "ask Alex to...")
    for spk in known_speakers {
        if spk.eq_ignore_ascii_case(default_speaker) || spk.len() < 3 {
            continue;
        }
        let spk_lower = spk.to_lowercase();
        let first_name = spk_lower.split_whitespace().next().unwrap_or(&spk_lower);
        if first_name.len() >= 3
            && (lower.contains(&format!("a {} ", first_name))
                || lower.contains(&format!("{} que ", first_name))
                || lower.contains(&format!("ask {} ", first_name))
                || lower.starts_with(&format!("{} ", first_name)))
        {
            return spk.clone();
        }
    }

    default_speaker.to_string()
}

fn build_clause_description(
    detail: &MeetingDetail,
    seg: &TranscriptSegment,
    clause: &str,
    assignee: &str,
    is_en: bool,
) -> String {
    if is_en {
        format!(
            "Action item from **{}** ({}).\n\n- **Owner:** {}\n- **Timestamp:** {}\n\n> \"{}\"",
            detail.meeting.title,
            detail.meeting.platform,
            assignee,
            format_ms(seg.start_ms),
            clause.trim()
        )
    } else {
        format!(
            "Action item de **{}** ({}).\n\n- **Responsable:** {}\n- **Marca de tiempo:** {}\n\n> \"{}\"",
            detail.meeting.title,
            detail.meeting.platform,
            assignee,
            format_ms(seg.start_ms),
            clause.trim()
        )
    }
}

/// Converts conversational speech clause into a crisp, readable ticket title.
fn derive_ticket_title(text: &str) -> String {
    let mut clean = text.trim().to_string();

    // Strip delegation lead-in like "le pido a Mateo que actualice..." -> "Actualizar..."
    let lower_init = clean.to_lowercase();
    if let Some(que_pos) = lower_init.find(" que ") {
        if lower_init[..que_pos].contains("pido a ")
            || lower_init[..que_pos].contains("pedirle a ")
            || lower_init[..que_pos].contains("pedir a ")
        {
            clean = clean[que_pos + 5..].trim().to_string();
        }
    }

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
        ("yo actualizo ", "Actualizar "),
        ("actualice ", "Actualizar "),
        ("revise ", "Revisar "),
        ("prepare ", "Preparar "),
        ("envíe ", "Enviar "),
        ("envie ", "Enviar "),
        ("me encargo de ", ""),
        ("voy a ", ""),
        ("vamos a ", ""),
        ("necesitamos ", ""),
        ("hay que ", ""),
        ("tenemos que ", ""),
        ("i will ", ""),
        ("i'll ", ""),
        ("we need to ", ""),
        ("need to ", ""),
        ("let's ", ""),
        ("can you ", ""),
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
    if capped.chars().count() > 90 {
        let mut s: String = capped.chars().take(87).collect();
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

fn higher_priority(a: &'static str, b: &'static str) -> &'static str {
    let rank = |p: &str| match p {
        "urgent" => 3,
        "high" => 2,
        "medium" => 1,
        _ => 0,
    };
    if rank(b) > rank(a) {
        b
    } else {
        a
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

fn extract_keywords(text: &str) -> HashSet<String> {
    let stop: HashSet<&str> = [
        "para", "como", "pero", "este", "esta", "sobre", "entre", "desde", "antes", "todos",
        "hacer", "revisar", "preparar", "validar", "actualizar", "enviar", "compartir", "with",
        "from", "that", "this", "before", "after", "update", "review",
    ]
    .into_iter()
    .collect();

    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4 && !stop.contains(*w))
        .map(|w| w.to_string())
        .collect()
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
    use crate::models::{Meeting, Speaker};

    fn sample_meeting() -> Meeting {
        Meeting {
            id: "m1".into(),
            title: "Sync producto".into(),
            created_at: "2026-12-04T12:00:00Z".into(),
            updated_at: "2026-12-04T12:00:00Z".into(),
            started_at: None,
            ended_at: None,
            duration_secs: 90.0,
            platform: "google_meet".into(),
            folder: "Producto".into(),
            language: "".into(),
            project_provider: "".into(),
            project_target_id: "".into(),
            project_target_name: "".into(),
            raw_notes: "".into(),
            enhanced_notes: "".into(),
            template_id: "executive_summary".into(),
            audio_path: None,
            status: "completed".into(),
        }
    }

    #[test]
    fn splits_multi_task_dialogue_and_detects_delegated_assignee() {
        let detail = MeetingDetail {
            meeting: sample_meeting(),
            speakers: vec![
                Speaker {
                    id: "spk1".into(),
                    meeting_id: "m1".into(),
                    label: "Sofía".into(),
                    is_local_user: false,
                    color: "#2563EB".into(),
                    avg_pitch_hz: 210.0,
                    total_talk_secs: 20.0,
                    segment_count: 1,
                },
                Speaker {
                    id: "spk2".into(),
                    meeting_id: "m1".into(),
                    label: "Mateo".into(),
                    is_local_user: false,
                    color: "#C2410C".into(),
                    avg_pitch_hz: 120.0,
                    total_talk_secs: 15.0,
                    segment_count: 1,
                },
            ],
            segments: vec![TranscriptSegment {
                id: "s1".into(),
                meeting_id: "m1".into(),
                speaker_id: "spk1".into(),
                speaker_label: "Sofía".into(),
                speaker_color: "#2563EB".into(),
                is_local_user: false,
                source: "system".into(),
                start_ms: 44000,
                end_ms: 60000,
                text: "Yo preparo el guion para la demo del jueves, y también le pido a Mateo que actualice el endpoint de pagos.".into(),
                confidence: 0.96,
                created_at: "2026-12-04T12:00:00Z".into(),
            }],
            action_items: vec![],
        };

        let items = extract_local_clause_aware(&detail, "es");
        assert_eq!(items.len(), 2, "Should split 1 multi-task turn into 2 atomic items");
        assert!(items[0].title.starts_with("Preparar el guion"));
        assert_eq!(items[0].assignee.as_deref(), Some("Sofía"));
        assert!(items[1].title.to_lowercase().contains("endpoint de pagos"));
        assert_eq!(items[1].assignee.as_deref(), Some("Mateo"));
    }

    #[test]
    fn groups_consecutive_turns_about_same_deliverable() {
        let detail = MeetingDetail {
            meeting: sample_meeting(),
            speakers: vec![],
            segments: vec![
                TranscriptSegment {
                    id: "s1".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk1".into(),
                    speaker_label: "Mateo".into(),
                    speaker_color: "#C2410C".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 10000,
                    end_ms: 16000,
                    text: "Necesitamos migrar la cola de eventos a SQS antes del viernes.".into(),
                    confidence: 0.95,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
                TranscriptSegment {
                    id: "s2".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk1".into(),
                    speaker_label: "Mateo".into(),
                    speaker_color: "#C2410C".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 17000,
                    end_ms: 23000,
                    text: "Yo preparo la cola de eventos con retry exponencial y pruebas.".into(),
                    confidence: 0.95,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
            ],
            action_items: vec![],
        };

        let items = extract_local_clause_aware(&detail, "es");
        assert_eq!(items.len(), 1, "Should group adjacent turns on same deliverable into 1 item");
        assert!(items[0].source_quote.as_deref().unwrap_or("").contains("retry exponencial"));
    }
}
