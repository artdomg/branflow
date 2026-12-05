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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionLanguageMode {
    MatchTranscript { detected: Option<String> },
    Explicit(String),
}

impl ActionLanguageMode {
    pub fn fallback_code<'a>(&'a self, ui_language: &'a str) -> &'a str {
        match self {
            ActionLanguageMode::Explicit(code) => code.as_str(),
            ActionLanguageMode::MatchTranscript {
                detected: Some(code),
            } => code.as_str(),
            ActionLanguageMode::MatchTranscript { detected: None } => ui_language,
        }
    }
}

pub fn normalize_language_code(raw: &str) -> Option<String> {
    let clean = raw.trim().to_lowercase();
    if clean.is_empty() || clean == "auto" || clean == "transcript" {
        return None;
    }
    let short = clean.split(['-', '_']).next().unwrap_or(&clean);
    if short.is_empty() {
        None
    } else {
        Some(short.to_string())
    }
}

pub fn language_display_name(code: &str) -> &str {
    match code {
        "en" => "English",
        "es" => "Spanish",
        "pt" => "Portuguese",
        "fr" => "French",
        "de" => "German",
        "it" => "Italian",
        other => other,
    }
}

/// Lightweight stopword heuristic to infer the dominant spoken language directly from transcript text.
pub fn detect_dominant_language(text: &str) -> Option<String> {
    let mut scores: [(&str, u32); 6] = [
        ("en", 0),
        ("es", 0),
        ("pt", 0),
        ("fr", 0),
        ("de", 0),
        ("it", 0),
    ];

    for raw_token in text.split(|c: char| !c.is_alphabetic() && c != '\'') {
        if raw_token.len() < 2 {
            continue;
        }
        let w = raw_token.to_lowercase();
        let word = w.as_str();

        // English
        if matches!(
            word,
            "the" | "and" | "we" | "will" | "i'll" | "we'll" | "that" | "with" | "this"
                | "before" | "should" | "need" | "please" | "would" | "you" | "they" | "their"
                | "from" | "have" | "about" | "after" | "let's"
        ) {
            scores[0].1 += 2;
        } else if matches!(word, "to" | "of" | "for" | "is" | "are" | "can" | "our" | "your" | "it")
        {
            scores[0].1 += 1;
        }

        // Spanish
        if matches!(
            word,
            "los" | "las" | "del" | "también" | "tambien" | "vamos" | "necesitamos" | "tenemos"
                | "hay" | "pero" | "está" | "esta" | "este" | "esto" | "porque" | "antes"
                | "después" | "despues" | "revisar" | "preparar" | "yo" | "nosotros"
        ) {
            scores[1].1 += 2;
        } else if matches!(word, "para" | "por" | "con" | "una" | "que" | "enviar") {
            scores[1].1 += 1;
        }

        // Portuguese
        if matches!(
            word,
            "não" | "nao" | "você" | "voce" | "também" | "então" | "entao" | "precisamos" | "isso"
                | "pelo" | "pela" | "dos" | "fazer" | "reunião" | "reuniao" | "nosso" | "nossa"
                | "ações"
        ) {
            scores[2].1 += 2;
        } else if matches!(word, "com" | "das" | "para" | "uma" | "que" | "enviar") {
            scores[2].1 += 1;
        }

        // French
        if matches!(
            word,
            "les" | "des" | "nous" | "vous" | "dans" | "avec" | "pour" | "pas" | "mais" | "aussi"
                | "très" | "tres" | "faut" | "c'est"
        ) {
            scores[3].1 += 2;
        } else if matches!(word, "une" | "sur" | "est") {
            scores[3].1 += 1;
        }

        // German
        if matches!(
            word,
            "der" | "die" | "das" | "und" | "wir" | "für" | "fur" | "mit" | "nicht" | "ein"
                | "eine" | "den" | "dem" | "auf" | "auch" | "noch" | "müssen" | "mussen" | "können"
                | "konnen" | "bitte"
        ) {
            scores[4].1 += 2;
        }

        // Italian
        if matches!(
            word,
            "gli" | "della" | "delle" | "dello" | "questo" | "questa" | "dobbiamo" | "abbiamo"
                | "anche" | "sono" | "perché" | "perche" | "può" | "puo"
        ) {
            scores[5].1 += 2;
        } else if matches!(word, "che" | "per" | "non" | "con" | "una") {
            scores[5].1 += 1;
        }
    }

    scores.sort_by(|a, b| b.1.cmp(&a.1));
    let (best_code, best_score) = scores[0];
    let (_, second_score) = scores[1];
    if best_score >= 3 && best_score > second_score {
        Some(best_code.to_string())
    } else {
        None
    }
}

pub fn resolve_action_language(
    detail: &MeetingDetail,
    settings: &AppSettings,
    language_override: Option<&str>,
) -> ActionLanguageMode {
    if let Some(explicit) = language_override.and_then(normalize_language_code) {
        return ActionLanguageMode::Explicit(explicit);
    }

    let transcript_text: String = detail
        .segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let source_text = if transcript_text.trim().is_empty() {
        detail.meeting.raw_notes.as_str()
    } else {
        transcript_text.as_str()
    };

    let detected = detect_dominant_language(source_text)
        .or_else(|| normalize_language_code(&detail.meeting.language))
        .or_else(|| normalize_language_code(&settings.language));

    ActionLanguageMode::MatchTranscript { detected }
}

pub fn resolve_extraction_context(
    settings: &AppSettings,
    context_override: Option<&str>,
) -> Option<String> {
    let default_ctx = settings.action_extraction_context.trim();
    let per_call_ctx = context_override.map(str::trim).unwrap_or("");
    match (default_ctx.is_empty(), per_call_ctx.is_empty()) {
        (true, true) => None,
        (false, true) => Some(default_ctx.to_string()),
        (true, false) => Some(per_call_ctx.to_string()),
        (false, false) => {
            if default_ctx.eq_ignore_ascii_case(per_call_ctx) {
                Some(per_call_ctx.to_string())
            } else {
                Some(format!(
                    "Default user context: {}\nSpecific focus for this meeting: {}",
                    default_ctx, per_call_ctx
                ))
            }
        }
    }
}

pub fn build_extraction_system_prompt(
    lang_mode: &ActionLanguageMode,
    focus_context: Option<&str>,
) -> String {
    let language_rule = match lang_mode {
        ActionLanguageMode::Explicit(code) => format!(
            "CRITICAL OUTPUT LANGUAGE RULE: Write EVERY action item's title, description, and labels strictly in {} (translate from the transcript if the conversation is in another language), while keeping verbatim quotes in sourceQuote in their original spoken language.",
            language_display_name(code)
        ),
        ActionLanguageMode::MatchTranscript {
            detected: Some(code),
        } => format!(
            "CRITICAL OUTPUT LANGUAGE RULE: Write EVERY action item's title, description, and labels in the SAME language as the transcript ({}). Do NOT translate them into any other language.",
            language_display_name(code)
        ),
        ActionLanguageMode::MatchTranscript { detected: None } => {
            "CRITICAL OUTPUT LANGUAGE RULE: Write EVERY action item's title, description, and labels in the EXACT same language used in the transcript (if bilingual, match the dominant language of the conversation). Do NOT translate them into another language.".to_string()
        }
    };

    let focus_rule = match focus_context {
        Some(ctx) if !ctx.trim().is_empty() => format!(
            "\nSTRICT RELEVANCE FILTER (USER FOCUS CONTEXT):\n{}\n\
ONLY extract concrete action items that are directly relevant to this user context and criteria. Actively EXCLUDE tangential tasks, other teams' work, or topics outside this scope. If nothing matches, return [].\n",
            ctx.trim()
        ),
        _ => String::new(),
    };

    format!(
        "You are an expert product & engineering PM extracting high-signal, ticket-ready action items from a call transcript and notes.\n\
{language_rule}{focus_rule}\n\
Critical consolidation & relevance rules:\n\
1. Read the ENTIRE transcript from start to finish first to map out the distinct high-level deliverables before creating any tickets.\n\
2. CONSOLIDATE extended discussions into ONE cohesive ticket: A discussion about the same feature, bug, or task can span many turns and several minutes (debating approach, edge cases, sub-steps, testing, or follow-up details). Do NOT split sub-steps, clarifications, or technical details of the same task into multiple small tickets — merge the entire discussion into ONE well-scoped action item and list the concrete sub-steps or acceptance criteria as a short Markdown checklist (`- [ ] ...`) inside its description.\n\
3. ONLY SPLIT when tasks are genuinely independent deliverables (separate features/bugs, distinct owners working independently, or separate PRs/issues that would not belong in the same ticket).\n\
4. BE STRICT ABOUT RELEVANCE: Ignore chitchat, pure status updates (work already completed), vague hypothetical ideas (\"maybe someday we could...\"), rhetorical questions, and minor logistics unless explicitly committed as an actionable task. Fewer, sharper, high-signal tickets are strictly better than noisy lists.\n\
5. Write crisp imperative ticket titles (<= 85 chars) and structured Markdown descriptions with context, consolidated details/checklist, and verbatim quotes.\n\
6. Respond ONLY with a valid JSON array (no markdown fences, no commentary) where each object has:\n\
{{\"title\": string, \"description\": string, \"assignee\": string, \"priority\": \"urgent\"|\"high\"|\"medium\"|\"low\", \"labels\": string[], \"sourceSegmentIndex\": number|null, \"sourceQuote\": string}}."
    )
}

/// Analyzes the full meeting transcript & notes to extract well-scoped, ticket-ready action items.
/// Defaults to the language of the transcript (or an explicit `language_override` if selected),
/// honors user relevance context (`settings.action_extraction_context` + `context_override`), and
/// consolidates extended discussions about the same task into a single cohesive ticket.
pub async fn extract_action_items(
    detail: &MeetingDetail,
    settings: &AppSettings,
    language_override: Option<&str>,
    context_override: Option<&str>,
) -> Result<ExtractionOutcome> {
    let lang_mode = resolve_action_language(detail, settings, language_override);
    let fallback_lang = lang_mode.fallback_code(&settings.ui_language);
    let focus_context = resolve_extraction_context(settings, context_override);

    let (raw_candidates, engine_used, fallback_notice) =
        if is_external_ai_provider(&settings.llm_provider) {
            match extract_with_ai(detail, settings, &lang_mode, focus_context.as_deref()).await {
                Ok(items) => (items, settings.llm_provider.clone(), None),
                Err(err) => {
                    let local = extract_local_clause_aware_with_context(
                        detail,
                        fallback_lang,
                        focus_context.as_deref(),
                    );
                    (
                        local,
                        "local_builtin".to_string(),
                        Some(format!("{}", err)),
                    )
                }
            }
        } else {
            (
                extract_local_clause_aware_with_context(
                    detail,
                    fallback_lang,
                    focus_context.as_deref(),
                ),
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
    lang_mode: &ActionLanguageMode,
    focus_context: Option<&str>,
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

    let focus_block = match focus_context {
        Some(ctx) if !ctx.trim().is_empty() => format!(
            "\n### User focus & relevance context (extract ONLY items relevant to this):\n{}\n",
            ctx.trim()
        ),
        _ => String::new(),
    };

    let system_prompt = build_extraction_system_prompt(lang_mode, focus_context);

    let user_prompt = format!(
        "Meeting: {}\nPlatform: {}\nProject: {}\n{}{}\n### User notes:\n{}\n\n### Numbered transcript:\n{}",
        detail.meeting.title,
        detail.meeting.platform,
        if detail.meeting.project_target_name.is_empty() {
            "(none)"
        } else {
            &detail.meeting.project_target_name
        },
        focus_block,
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

    let raw_content = run_ai_prompt(settings, &system_prompt, &user_prompt, &[], 0.15).await?;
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
    last_ms: i64,
    keywords: HashSet<String>,
}

#[cfg(test)]
pub fn extract_local_clause_aware(
    detail: &MeetingDetail,
    ui_language: &str,
) -> Vec<CreateActionItemPayload> {
    extract_local_clause_aware_with_context(detail, ui_language, None)
}

/// Extracts basic exclusion terms after phrases like "ignora ...", "sin ...", "ignore ...", "exclude ...".
fn extract_excluded_terms(focus_context: Option<&str>) -> Vec<String> {
    let Some(ctx) = focus_context else {
        return Vec::new();
    };
    let lower = ctx.to_lowercase();
    let markers = [
        "ignora ",
        "ignorar ",
        "sin ",
        "excepto ",
        "omitir ",
        "omitiendo ",
        "ignore ",
        "exclude ",
        "skip ",
        "excluding ",
    ];
    let mut terms = Vec::new();
    for marker in markers {
        if let Some(pos) = lower.find(marker) {
            let tail = &lower[pos + marker.len()..];
            let clause = tail.split(['.', ';', '\n']).next().unwrap_or(tail);
            for kw in extract_keywords(clause) {
                if kw.len() >= 4 && !terms.contains(&kw) {
                    terms.push(kw);
                }
            }
        }
    }
    terms
}

pub fn extract_local_clause_aware_with_context(
    detail: &MeetingDetail,
    ui_language: &str,
    focus_context: Option<&str>,
) -> Vec<CreateActionItemPayload> {
    let is_en = ui_language == "en";
    let speaker_names: Vec<String> = detail.speakers.iter().map(|s| s.label.clone()).collect();
    let excluded_terms = extract_excluded_terms(focus_context);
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

            let keywords = extract_keywords(&clause);
            if !excluded_terms.is_empty()
                && excluded_terms.iter().any(|ex| lower.contains(ex.as_str()))
            {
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

            // Consolidate extended discussions about the SAME deliverable (up to 12 minutes apart)
            // instead of over-fragmenting one ongoing topic into many small micro-tasks.
            let should_merge_idx = drafts.iter().rposition(|prev| {
                let elapsed_ms = (seg.start_ms - prev.last_ms).abs();
                let within_discussion = elapsed_ms <= 720_000;
                if !within_discussion {
                    return false;
                }
                let shared: Vec<&String> = keywords
                    .iter()
                    .filter(|k| prev.keywords.contains(*k))
                    .collect();
                let overlap = shared.len();
                let union_len = prev.keywords.len() + keywords.len() - overlap;
                let jaccard = if union_len > 0 {
                    overlap as f32 / union_len as f32
                } else {
                    0.0
                };
                let has_distinctive_shared =
                    shared.iter().any(|k| k.chars().count() >= 6) && elapsed_ms <= 180_000;
                let compatible_owner = prev.assignee.is_empty()
                    || assignee.is_empty()
                    || prev.assignee.eq_ignore_ascii_case(&assignee);
                let same_turn_same_topic = prev.source_segment_id.as_deref() == Some(seg.id.as_str())
                    && compatible_owner
                    && overlap >= 2;
                let cross_turn_same_topic = prev.source_segment_id.as_deref() != Some(seg.id.as_str())
                    && ((overlap >= 2)
                        || (compatible_owner && (jaccard >= 0.34 || has_distinctive_shared)));
                same_turn_same_topic || cross_turn_same_topic
            });

            if let Some(idx) = should_merge_idx {
                let target = &mut drafts[idx];
                target.description.push_str(&format!("\n- {}", clause.trim()));
                target.source_quote.push_str(&format!("\n{}", quote));
                target.priority = higher_priority(target.priority, priority);
                target.last_ms = seg.start_ms.max(target.last_ms);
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
                    last_ms: seg.start_ms,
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
                    last_ms: 0,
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

    #[test]
    fn defaults_action_language_to_transcript_instead_of_ui_language_and_honors_override() {
        let mut settings = AppSettings::default();
        settings.ui_language = "es".into();
        settings.language = "es".into();

        let en_detail = MeetingDetail {
            meeting: sample_meeting(),
            speakers: vec![],
            segments: vec![TranscriptSegment {
                id: "s1".into(),
                meeting_id: "m1".into(),
                speaker_id: "spk1".into(),
                speaker_label: "Alex".into(),
                speaker_color: "#2563EB".into(),
                is_local_user: false,
                source: "system".into(),
                start_ms: 10000,
                end_ms: 20000,
                text: "We need to update the webhook retry queue before Thursday and I'll share the release checklist with the team.".into(),
                confidence: 0.96,
                created_at: "2026-12-04T12:00:00Z".into(),
            }],
            action_items: vec![],
        };

        // Default ("transcript" / None): resolves to English from transcript despite Spanish UI
        let default_mode = resolve_action_language(&en_detail, &settings, None);
        assert_eq!(
            default_mode,
            ActionLanguageMode::MatchTranscript {
                detected: Some("en".to_string())
            }
        );
        let default_prompt = build_extraction_system_prompt(&default_mode, None);
        assert!(default_prompt.contains("SAME language as the transcript (English)"));
        assert!(default_prompt.contains("CONSOLIDATE extended discussions"));

        // Explicit override ("es"): translates into Spanish cleanly
        let override_mode = resolve_action_language(&en_detail, &settings, Some("es"));
        assert_eq!(override_mode, ActionLanguageMode::Explicit("es".to_string()));
        let override_prompt = build_extraction_system_prompt(
            &override_mode,
            Some("Only backend tasks for platform team; ignore design"),
        );
        assert!(override_prompt.contains("strictly in Spanish"));
        assert!(override_prompt.contains("STRICT RELEVANCE FILTER"));
        assert!(override_prompt.contains("Only backend tasks"));

        // Offline extractor respects resolved English transcript language even with Spanish UI
        let offline = extract_local_clause_aware(&en_detail, default_mode.fallback_code(&settings.ui_language));
        assert!(!offline.is_empty());
        assert!(
            offline[0]
                .description
                .as_deref()
                .unwrap_or("")
                .contains("Action item from **"),
            "Expected English description wrapper for English transcript"
        );
    }

    #[test]
    fn consolidates_extended_multi_minute_discussion_and_applies_exclusion_context() {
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
                    start_ms: 15_000,
                    end_ms: 25_000,
                    text: "Necesitamos migrar la cola de webhooks a SQS para evitar pérdidas.".into(),
                    confidence: 0.96,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
                TranscriptSegment {
                    id: "s2".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk2".into(),
                    speaker_label: "Sofía".into(),
                    speaker_color: "#2563EB".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 145_000, // 2+ minutes later
                    end_ms: 158_000,
                    text: "Hay que agregar backoff exponencial a la cola de webhooks y alertas en SQS.".into(),
                    confidence: 0.95,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
                TranscriptSegment {
                    id: "s3".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk1".into(),
                    speaker_label: "Mateo".into(),
                    speaker_color: "#C2410C".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 310_000, // 5+ minutes later
                    end_ms: 325_000,
                    text: "Yo preparo pruebas de carga para la cola de webhooks antes de desplegar.".into(),
                    confidence: 0.96,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
                TranscriptSegment {
                    id: "s4".into(),
                    meeting_id: "m1".into(),
                    speaker_id: "spk3".into(),
                    speaker_label: "Ana".into(),
                    speaker_color: "#16A34A".into(),
                    is_local_user: false,
                    source: "system".into(),
                    start_ms: 360_000,
                    end_ms: 372_000,
                    text: "Yo preparo los banners de marketing para redes sociales la próxima semana.".into(),
                    confidence: 0.95,
                    created_at: "2026-12-04T12:00:00Z".into(),
                },
            ],
            action_items: vec![],
        };

        let items = extract_local_clause_aware_with_context(
            &detail,
            "es",
            Some("Solo tareas de backend; ignora marketing y banners"),
        );
        assert_eq!(
            items.len(),
            1,
            "5-minute discussion about webhook queue should consolidate into 1 item and exclude marketing"
        );
        let desc = items[0].description.as_deref().unwrap_or("");
        assert!(desc.contains("backoff exponencial"));
        assert!(desc.contains("pruebas de carga"));
    }
}
