use std::collections::{HashMap, HashSet};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use crate::models::{AppSettings, ChatMessage, MeetingDetail, NoteTemplate, TranscriptSegment};

#[derive(Serialize)]
struct OpenAiChatRequest {
    model: String,
    messages: Vec<OpenAiMessage>,
    temperature: f32,
}

#[derive(Serialize, Deserialize)]
struct OpenAiMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct OpenAiChatResponse {
    choices: Vec<OpenAiChoice>,
}

#[derive(Deserialize)]
struct OpenAiChoice {
    message: OpenAiMessage,
}

pub async fn enhance_meeting_notes(
    detail: &MeetingDetail,
    template: &NoteTemplate,
    settings: &AppSettings,
) -> Result<String> {
    if settings.llm_provider == "ollama" || settings.llm_provider == "openai_compatible" {
        return enhance_with_llm(detail, template, settings).await;
    }

    Ok(enhance_local_deterministic(detail, template, &settings.ui_language))
}

pub async fn ask_meeting_question(
    detail: &MeetingDetail,
    question: &str,
    history: &[ChatMessage],
    settings: &AppSettings,
) -> Result<String> {
    if settings.llm_provider == "ollama" || settings.llm_provider == "openai_compatible" {
        return ask_with_llm(detail, question, history, settings).await;
    }

    Ok(ask_local_extractive(detail, question, &settings.ui_language))
}

async fn enhance_with_llm(
    detail: &MeetingDetail,
    template: &NoteTemplate,
    settings: &AppSettings,
) -> Result<String> {
    let transcript = format_transcript_for_prompt(&detail.segments);
    let sections_list = template
        .sections
        .iter()
        .map(|s| format!("## {}", s))
        .collect::<Vec<_>>()
        .join("\n");

    let is_en = settings.ui_language == "en";
    let system_prompt = if is_en {
        format!(
            "You are BranFlow, a local meeting notepad assistant. \
Combine the user's rough call notes with the speaker-attributed transcript.\n\
Strict rules:\n\
1. Preserve the user's priorities and structure.\n\
2. Enrich them with exact facts, dates, decisions, and action items from the transcript.\n\
3. Clearly attribute decisions and action items to each speaker by name.\n\
4. Never fabricate details not present in the notes or transcript.\n\
5. Reply in clear, concise English Markdown using clean headings."
        )
    } else {
        format!(
            "Eres BranFlow, un asistente local de notas de reuniones. \
Tu trabajo es combinar las notas breves escritas por el usuario durante la llamada con la transcripcion atribuida por hablante.\n\
Reglas estrictas:\n\
1. Respeta la estructura y prioridades de las notas del usuario.\n\
2. Enriquecelas con hechos exactos, fechas, decisiones y tareas mencionadas en la transcripcion.\n\
3. Atribuye claramente acuerdos y acciones a cada hablante por su nombre.\n\
4. No inventes informacion que no este en las notas ni en la transcripcion.\n\
5. Responde en espanol claro, directo y en formato Markdown limpio usando estas secciones:\n{}\n\
Instrucciones de la plantilla ({}): {}",
            sections_list, template.name, template.prompt_instructions
        )
    };

    let user_prompt = format!(
        "Titulo de la reunion: {}\nPlataforma: {}\n\n### Notas escritas por el usuario:\n{}\n\n### Transcripcion con hablantes:\n{}",
        detail.meeting.title,
        detail.meeting.platform,
        if detail.meeting.raw_notes.trim().is_empty() {
            "(Sin notas manuales previas)"
        } else {
            detail.meeting.raw_notes.trim()
        },
        if transcript.is_empty() {
            "(Sin transcripcion disponible aun)"
        } else {
            &transcript
        }
    );

    call_openai_compatible(
        settings,
        vec![
            OpenAiMessage {
                role: "system".to_string(),
                content: system_prompt,
            },
            OpenAiMessage {
                role: "user".to_string(),
                content: user_prompt,
            },
        ],
    )
    .await
}

async fn ask_with_llm(
    detail: &MeetingDetail,
    question: &str,
    history: &[ChatMessage],
    settings: &AppSettings,
) -> Result<String> {
    let transcript = format_transcript_for_prompt(&detail.segments);
    let system_prompt = if settings.ui_language == "en" {
        format!(
            "You are BranFlow. Answer concisely using ONLY the notes and transcript from the meeting '{}'. Cite speaker names and timestamps when helpful.\n\n### Notes:\n{}\n\n### Transcript:\n{}",
            detail.meeting.title, detail.meeting.raw_notes, transcript
        )
    } else {
        format!(
            "Eres BranFlow. Responde preguntas de forma concisa y precisa usando UNICAMENTE las notas y la transcripcion de la reunion '{}'. Cita al hablante y la marca de tiempo cuando ayude.\n\n### Notas:\n{}\n\n### Transcripcion:\n{}",
            detail.meeting.title, detail.meeting.raw_notes, transcript
        )
    };

    let mut msgs = vec![OpenAiMessage {
        role: "system".to_string(),
        content: system_prompt,
    }];
    for h in history.iter().rev().take(6).rev() {
        msgs.push(OpenAiMessage {
            role: h.role.clone(),
            content: h.content.clone(),
        });
    }
    msgs.push(OpenAiMessage {
        role: "user".to_string(),
        content: question.to_string(),
    });

    call_openai_compatible(settings, msgs).await
}

async fn call_openai_compatible(
    settings: &AppSettings,
    messages: Vec<OpenAiMessage>,
) -> Result<String> {
    let base = settings.llm_base_url.trim_end_matches('/');
    let url = format!("{}/chat/completions", base);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()?;

    let mut req = client.post(&url).json(&OpenAiChatRequest {
        model: settings.llm_model.clone(),
        messages,
        temperature: 0.25,
    });

    if !settings.llm_api_key.trim().is_empty() {
        req = req.bearer_auth(settings.llm_api_key.trim());
    }

    let resp = req.send().await.with_context(|| {
        format!(
            "No se pudo conectar con el servidor LLM en {}. Verifica que Ollama/LM Studio este activo o cambia al motor local integrado en Ajustes.",
            url
        )
    })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "El servidor LLM devolvio error HTTP {}: {}",
            status,
            body
        ));
    }

    let parsed: OpenAiChatResponse = resp
        .json()
        .await
        .context("Respuesta invalida del servidor LLM")?;

    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content.trim().to_string())
        .ok_or_else(|| anyhow!("El servidor LLM no devolvio ningun contenido"))
}

fn format_transcript_for_prompt(segments: &[TranscriptSegment]) -> String {
    segments
        .iter()
        .map(|s| format!("[{}] {}: {}", format_ms(s.start_ms), s.speaker_label, s.text))
        .collect::<Vec<_>>()
        .join("\n")
}

// =========================================================================
// 100% Local Offline Note Enhancer (Zero External Server Required)
// =========================================================================

fn enhance_local_deterministic(
    detail: &MeetingDetail,
    template: &NoteTemplate,
    ui_language: &str,
) -> String {
    let is_en = ui_language == "en";
    let raw_bullets: Vec<String> = detail
        .meeting
        .raw_notes
        .lines()
        .map(|l| l.trim().trim_start_matches(['-', '*', '•']).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let participants: Vec<String> = detail
        .speakers
        .iter()
        .filter(|s| s.segment_count > 0 || s.total_talk_secs > 0.0)
        .map(|s| s.label.clone())
        .collect();

    let decision_cues = [
        "acord", "decid", "queda ", "quedo ", "quedó", "vamos a", "prioriz", "confirm",
        "aprobad", "lanzar", "elegim", "mantener", "agreed", "decided", "confirmed", "let's",
    ];
    let action_cues = [
        "yo prepar", "yo revis", "yo valid", "yo envi", "yo compart", "yo hago", "me encarg",
        "pendiente", "falta ", "revisar", "preparar", "validar", "enviar", "compartir",
        "agendar", "completar", "hacer ", "implementar", "confirmar", "i will", "i'll", "todo",
        "follow up",
    ];
    let blocker_cues = [
        "bloque", "riesgo", "duda", "problema", "falta defin", "dependencia", "retras",
        "objecion", "objeción", "blocker", "risk", "issue",
    ];

    let mut decisions: Vec<String> = Vec::new();
    let mut actions: Vec<(String, String)> = Vec::new();
    let mut blockers: Vec<String> = Vec::new();
    let mut by_speaker: HashMap<String, Vec<String>> = HashMap::new();

    for seg in &detail.segments {
        let lower = seg.text.to_lowercase();
        by_speaker
            .entry(seg.speaker_label.clone())
            .or_default()
            .push(seg.text.clone());

        if action_cues.iter().any(|c| lower.contains(c)) {
            actions.push((seg.speaker_label.clone(), seg.text.clone()));
        }
        if decision_cues.iter().any(|c| lower.contains(c)) {
            decisions.push(format!("**{}:** {}", seg.speaker_label, seg.text));
        }
        if blocker_cues.iter().any(|c| lower.contains(c)) || seg.text.contains('?') {
            blockers.push(format!("**{}:** {}", seg.speaker_label, seg.text));
        }
    }

    // Match user's raw bullets against the closest transcript turn to weave context (Granola-style!)
    let mut enriched_bullets: Vec<String> = Vec::new();
    for bullet in &raw_bullets {
        let best_seg = find_best_matching_segment(bullet, &detail.segments);
        if let Some(seg) = best_seg {
            enriched_bullets.push(format!(
                "- **{}**\n  - {} ([{}] {}): {}",
                bullet,
                if is_en { "Context" } else { "Contexto" },
                format_ms(seg.start_ms),
                seg.speaker_label,
                seg.text
            ));
        } else {
            enriched_bullets.push(format!("- {}", bullet));
        }
    }

    let mut md = String::new();

    // Special layout for Daily / Standup
    if template.id == "daily_standup" {
        md.push_str(if is_en {
            "## Updates by speaker\n"
        } else {
            "## Actualizaciones por participante\n"
        });
        if by_speaker.is_empty() {
            md.push_str(if is_en {
                "- No transcribed segments yet.\n"
            } else {
                "- Aún no hay intervenciones transcritas.\n"
            });
        } else {
            for spk in &detail.speakers {
                if let Some(lines) = by_speaker.get(&spk.label) {
                    md.push_str(&format!("\n### {}\n", spk.label));
                    for line in lines.iter().take(4) {
                        md.push_str(&format!("- {}\n", line));
                    }
                }
            }
        }
        md.push_str(if is_en {
            "\n## Blockers\n"
        } else {
            "\n## Bloqueadores detectados\n"
        });
        if blockers.is_empty() {
            md.push_str(if is_en {
                "- No explicit blockers mentioned.\n"
            } else {
                "- No se mencionaron bloqueadores explícitos.\n"
            });
        } else {
            for b in blockers.iter().take(5) {
                md.push_str(&format!("- {}\n", b));
            }
        }
        md.push_str(if is_en {
            "\n## Team agreements\n"
        } else {
            "\n## Acuerdos del equipo\n"
        });
        if !enriched_bullets.is_empty() {
            for b in &enriched_bullets {
                md.push_str(&format!("{}\n", b));
            }
        } else if !decisions.is_empty() {
            for d in decisions.iter().take(5) {
                md.push_str(&format!("- {}\n", d));
            }
        } else {
            md.push_str(if is_en {
                "- No additional agreements recorded.\n"
            } else {
                "- Sin acuerdos adicionales registrados.\n"
            });
        }
        return md.trim().to_string();
    }

    // Standard structured sections driven by the active template
    let (sec0, sec1, sec2, sec3) = if is_en {
        match template.id.as_str() {
            "one_on_one" => ("Main topics", "Progress & wins", "Blockers & feedback", "Next session commitments"),
            "discovery_sales" => ("Customer context", "Needs & pain points", "Requirements & objections", "Next steps"),
            "product_tech" => ("Goal", "Architecture decisions", "Risks & open questions", "Action plan"),
            _ => ("Summary", "Key points", "Decisions made", "Action items & owners"),
        }
    } else {
        (
            template.sections.first().map(|s| s.as_str()).unwrap_or("Resumen"),
            template.sections.get(1).map(|s| s.as_str()).unwrap_or("Puntos clave"),
            template.sections.get(2).map(|s| s.as_str()).unwrap_or("Decisiones tomadas"),
            template.sections.get(3).map(|s| s.as_str()).unwrap_or("Acciones y responsables"),
        )
    };

    // Section 1: Summary
    md.push_str(&format!("## {}\n", sec0));
    let part_text = if participants.is_empty() {
        if is_en {
            "no speakers detected yet".to_string()
        } else {
            "sin participantes detectados".to_string()
        }
    } else {
        participants.join(", ")
    };
    if is_en {
        md.push_str(&format!(
            "Session **{}** ({} transcribed segments; speakers: {}).",
            detail.meeting.title,
            detail.segments.len(),
            part_text
        ));
        if let Some(first_seg) = detail.segments.first() {
            md.push_str(&format!(
                " The call opened with {}: \"{}\"",
                first_seg.speaker_label, first_seg.text
            ));
        }
    } else {
        md.push_str(&format!(
            "Sesión **{}** ({} segmentos transcritos; participantes: {}).",
            detail.meeting.title,
            detail.segments.len(),
            part_text
        ));
        if let Some(first_seg) = detail.segments.first() {
            md.push_str(&format!(
                " La conversación abrió con {}: \"{}\"",
                first_seg.speaker_label, first_seg.text
            ));
        }
    }
    md.push_str("\n\n");

    // Section 2: Key points (prioritizing user's raw bullets enriched with transcript evidence)
    md.push_str(&format!("## {}\n", sec1));
    if !enriched_bullets.is_empty() {
        for b in &enriched_bullets {
            md.push_str(&format!("{}\n", b));
        }
    } else if !detail.segments.is_empty() {
        for seg in detail.segments.iter().take(6) {
            md.push_str(&format!(
                "- **[{}] {}:** {}\n",
                format_ms(seg.start_ms),
                seg.speaker_label,
                seg.text
            ));
        }
    } else {
        md.push_str(if is_en {
            "- Take notes or record the call to synthesize key points.\n"
        } else {
            "- Toma notas o graba la llamada para sintetizar los puntos clave.\n"
        });
    }
    md.push('\n');

    // Section 3: Decisions / Blockers
    md.push_str(&format!("## {}\n", sec2));
    if !decisions.is_empty() {
        for d in decisions.iter().take(6) {
            md.push_str(&format!("- {}\n", d));
        }
    } else if !blockers.is_empty() {
        for b in blockers.iter().take(6) {
            md.push_str(&format!("- {}\n", b));
        }
    } else {
        md.push_str(if is_en {
            "- No explicit decisions detected in the transcript.\n"
        } else {
            "- No se detectaron decisiones explícitas en la transcripción.\n"
        });
    }
    md.push('\n');

    // Section 4: Action Items attributed per speaker
    md.push_str(&format!("## {}\n", sec3));
    if !actions.is_empty() {
        for (owner, text) in actions.iter().take(8) {
            md.push_str(&format!("- [ ] **{}:** {}\n", owner, text));
        }
    } else {
        let manual_todos: Vec<&String> = raw_bullets
            .iter()
            .filter(|b| {
                let l = b.to_lowercase();
                l.contains("pendiente")
                    || l.contains("confirmar")
                    || l.contains("revisar")
                    || l.contains("todo")
                    || l.contains("follow up")
                    || l.contains("[ ]")
            })
            .collect();
        if !manual_todos.is_empty() {
            for t in manual_todos {
                md.push_str(&format!("- [ ] {}\n", t.trim_start_matches("[ ]").trim()));
            }
        } else {
            md.push_str(if is_en {
                "- [ ] Define and assign next steps.\n"
            } else {
                "- [ ] Definir y asignar próximos pasos.\n"
            });
        }
    }

    md.trim().to_string()
}

fn ask_local_extractive(detail: &MeetingDetail, question: &str, ui_language: &str) -> String {
    let is_en = ui_language == "en";
    let q_tokens = tokenize_keywords(question);
    let q_lower = question.to_lowercase();

    if detail.segments.is_empty() && detail.meeting.raw_notes.trim().is_empty() {
        return if is_en {
            "This call does not have any saved notes or transcript yet.".to_string()
        } else {
            "Esta llamada aún no tiene transcripción ni notas guardadas sobre las que buscar."
                .to_string()
        };
    }

    // Check if user specifically asks for action items / tasks
    if q_lower.contains("tarea")
        || q_lower.contains("accion")
        || q_lower.contains("acción")
        || q_lower.contains("pendiente")
        || q_lower.contains("todo")
        || q_lower.contains("action")
        || q_lower.contains("task")
    {
        let action_cues = [
            "prepar", "revis", "valid", "envi", "compart", "pendiente", "agendar", "confirmar",
            "hacer", "encarg", "will", "follow up", "review", "prepare", "send",
        ];
        let hits: Vec<&TranscriptSegment> = detail
            .segments
            .iter()
            .filter(|s| {
                let l = s.text.to_lowercase();
                action_cues.iter().any(|c| l.contains(c))
            })
            .collect();

        if !hits.is_empty() {
            let mut out = String::from(if is_en {
                "Action items and commitments detected in this call:\n\n"
            } else {
                "Estas son las tareas y compromisos detectados en la llamada:\n\n"
            });
            for seg in hits.iter().take(6) {
                out.push_str(&format!(
                    "- **{}** [{}]: {}\n",
                    seg.speaker_label,
                    format_ms(seg.start_ms),
                    seg.text
                ));
            }
            return out.trim().to_string();
        }
    }

    // Score segments by keyword overlap + speaker name mention
    let mut scored: Vec<(f32, &TranscriptSegment)> = detail
        .segments
        .iter()
        .map(|seg| {
            let seg_tokens = tokenize_keywords(&seg.text);
            let overlap = q_tokens
                .iter()
                .filter(|t| seg_tokens.contains(*t))
                .count() as f32;
            let speaker_hit = if q_lower.contains(&seg.speaker_label.to_lowercase()) {
                2.5
            } else {
                0.0
            };
            (overlap + speaker_hit, seg)
        })
        .filter(|(score, _)| *score > 0.0)
        .collect();

    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    if scored.is_empty() {
        let names = detail
            .speakers
            .iter()
            .map(|s| s.label.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return if is_en {
            format!(
                "No direct mention found for \"{}\". Speakers in this call: {}. You can connect Ollama in Settings for generative answers.",
                question.trim(),
                names
            )
        } else {
            format!(
                "No encontré una mención directa para \"{}\". Participantes en esta llamada: {}. Puedes conectar Ollama en Ajustes para respuestas generativas más amplias.",
                question.trim(),
                names
            )
        };
    }

    let mut answer = String::from(if is_en {
        "Most relevant moments found in the local transcript:\n\n"
    } else {
        "Fragmentos más relevantes encontrados en la transcripción local:\n\n"
    });
    for (_, seg) in scored.into_iter().take(4) {
        answer.push_str(&format!(
            "- **[{}] {}:** {}\n",
            format_ms(seg.start_ms),
            seg.speaker_label,
            seg.text
        ));
    }
    answer.trim().to_string()
}

fn find_best_matching_segment<'a>(
    bullet: &str,
    segments: &'a [TranscriptSegment],
) -> Option<&'a TranscriptSegment> {
    let b_tokens = tokenize_keywords(bullet);
    if b_tokens.is_empty() {
        return None;
    }

    let mut best: Option<(usize, &'a TranscriptSegment)> = None;
    for seg in segments {
        let s_tokens = tokenize_keywords(&seg.text);
        let hits = b_tokens.iter().filter(|t| s_tokens.contains(*t)).count();
        if hits >= 1 {
            if best.map(|(h, _)| hits > h).unwrap_or(true) {
                best = Some((hits, seg));
            }
        }
    }
    best.map(|(_, seg)| seg)
}

fn tokenize_keywords(text: &str) -> HashSet<String> {
    let stopwords: HashSet<&str> = [
        "para", "como", "pero", "este", "esta", "esto", "unas", "unos", "sobre", "entre", "desde",
        "hasta", "donde", "cuando", "porque", "todos", "todas", "tiene", "tienen", "hacer", "puede",
        "pueden", "vamos", "estoy", "estas", "estar", "tambien", "también", "solo", "aqui", "aquí",
        "the", "and", "for", "with", "that", "this", "from", "have",
    ]
    .into_iter()
    .collect();

    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .map(normalize_spanish_accents)
        .filter(|w| w.len() >= 4 && !stopwords.contains(w.as_str()))
        .collect()
}

fn normalize_spanish_accents(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            _ => c,
        })
        .collect()
}

fn format_ms(ms: i64) -> String {
    let total_secs = (ms.max(0) / 1000) as u64;
    let m = total_secs / 60;
    let s = total_secs % 60;
    format!("{:02}:{:02}", m, s)
}
