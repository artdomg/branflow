use std::path::Path;
use std::sync::Mutex;

use anyhow::{Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::integrations::ProviderConfig;
use crate::models::{
    ActionItem, AppSettings, BulkUpdateActionItemsPayload, CreateActionItemPayload, Meeting,
    MeetingDetail, MeetingSummary, NoteTemplate, Speaker, TranscriptSegment,
    UpdateActionItemPayload, UpdateMeetingPayload, UserVoiceProfile, UserVoiceProfileSummary,
    LOCAL_USER_COLOR,
};

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)
            .with_context(|| format!("No se pudo abrir la base de datos SQLite en {:?}", db_path))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA synchronous = NORMAL;
            PRAGMA busy_timeout = 5000;
            ",
        )?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        db.seed_defaults()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS meetings (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                started_at TEXT,
                ended_at TEXT,
                duration_secs REAL NOT NULL DEFAULT 0,
                platform TEXT NOT NULL DEFAULT 'google_meet',
                folder TEXT NOT NULL DEFAULT 'General',
                language TEXT NOT NULL DEFAULT '',
                project_provider TEXT NOT NULL DEFAULT '',
                project_target_id TEXT NOT NULL DEFAULT '',
                project_target_name TEXT NOT NULL DEFAULT '',
                raw_notes TEXT NOT NULL DEFAULT '',
                enhanced_notes TEXT NOT NULL DEFAULT '',
                template_id TEXT NOT NULL DEFAULT 'executive_summary',
                audio_path TEXT,
                status TEXT NOT NULL DEFAULT 'idle'
            );

            CREATE TABLE IF NOT EXISTS speakers (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL,
                label TEXT NOT NULL,
                is_local_user INTEGER NOT NULL DEFAULT 0,
                color TEXT NOT NULL DEFAULT '#2563EB',
                centroid_json TEXT NOT NULL DEFAULT '[]',
                avg_pitch_hz REAL NOT NULL DEFAULT 0,
                sample_count INTEGER NOT NULL DEFAULT 0,
                total_talk_secs REAL NOT NULL DEFAULT 0,
                FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_speakers_meeting ON speakers(meeting_id);

            CREATE TABLE IF NOT EXISTS transcript_segments (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL,
                speaker_id TEXT NOT NULL,
                source TEXT NOT NULL DEFAULT 'system',
                start_ms INTEGER NOT NULL,
                end_ms INTEGER NOT NULL,
                text TEXT NOT NULL,
                confidence REAL NOT NULL DEFAULT 1.0,
                created_at TEXT NOT NULL,
                FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE,
                FOREIGN KEY (speaker_id) REFERENCES speakers(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_segments_meeting_time
                ON transcript_segments(meeting_id, start_ms);

            CREATE TABLE IF NOT EXISTS templates (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL,
                prompt_instructions TEXT NOT NULL,
                sections_json TEXT NOT NULL,
                is_builtin INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS action_items (
                id TEXT PRIMARY KEY,
                meeting_id TEXT NOT NULL,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                assignee TEXT NOT NULL DEFAULT '',
                priority TEXT NOT NULL DEFAULT 'medium',
                labels_json TEXT NOT NULL DEFAULT '[]',
                source_segment_id TEXT,
                source_quote TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'pending',
                ticket_provider TEXT,
                ticket_target TEXT,
                ticket_external_id TEXT,
                ticket_url TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_action_items_meeting
                ON action_items(meeting_id, created_at);

            CREATE TABLE IF NOT EXISTS provider_configs (
                provider_id TEXT PRIMARY KEY,
                enabled INTEGER NOT NULL DEFAULT 0,
                config_json TEXT NOT NULL DEFAULT '{}',
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS transcript_snapshots (
                meeting_id TEXT PRIMARY KEY,
                segments_json TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
            );

            CREATE VIRTUAL TABLE IF NOT EXISTS meetings_fts USING fts5(
                meeting_id UNINDEXED,
                title,
                raw_notes,
                enhanced_notes,
                transcript_text
            );
            ",
        )?;

        // Idempotent column migrations for existing databases
        let existing_cols: Vec<String> = {
            let mut stmt = conn.prepare("PRAGMA table_info(meetings)")?;
            let cols: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(|r| r.ok())
                .collect();
            cols
        };
        for col in [
            "language",
            "project_provider",
            "project_target_id",
            "project_target_name",
        ] {
            if !existing_cols.iter().any(|c| c == col) {
                conn.execute(
                    &format!("ALTER TABLE meetings ADD COLUMN {} TEXT NOT NULL DEFAULT ''", col),
                    [],
                )?;
            }
        }

        Ok(())
    }

    fn seed_defaults(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();

        let builtin_templates = vec![
            (
                "executive_summary",
                "Resumen ejecutivo",
                "Sintetiza tus notas y la transcripción en contexto, decisiones y tareas.",
                "Combina las notas del usuario con la transcripción. Conserva el enfoque y prioridad de las notas escritas por el usuario y enriquece con detalles exactos, acuerdos y responsables mencionados.",
                vec!["Resumen", "Puntos clave", "Decisiones tomadas", "Acciones y responsables"],
            ),
            (
                "one_on_one",
                "Reunión 1:1",
                "Ideal para seguimiento semanal, feedback, bloqueadores y crecimiento.",
                "Organiza la conversación en avances, temas del colaborador, bloqueadores y compromisos mutuos.",
                vec!["Temas principales", "Avances y logros", "Bloqueadores y feedback", "Compromisos para la próxima sesión"],
            ),
            (
                "discovery_sales",
                "Descubrimiento y ventas",
                "Captura dolores del cliente, requisitos, presupuesto y siguientes pasos.",
                "Extrae el contexto del cliente, necesidades expresadas, objeciones y acuerdos de seguimiento.",
                vec!["Perfil y contexto", "Necesidades y dolores", "Requisitos y objeciones", "Siguientes pasos"],
            ),
            (
                "daily_standup",
                "Daily / Standup",
                "Resumen rápido por participante con avances, plan del día y bloqueos.",
                "Agrupa las actualizaciones por hablante destacando qué hizo cada persona y qué bloqueadores mencionó.",
                vec!["Actualizaciones por participante", "Bloqueadores detectados", "Acuerdos del equipo"],
            ),
            (
                "product_tech",
                "Diseño técnico y producto",
                "Decisiones de arquitectura, trade-offs, riesgos y plan de implementación.",
                "Resalta las decisiones técnicas, alternativas descartadas, riesgos abiertos y tareas con responsables.",
                vec!["Objetivo", "Decisiones de arquitectura", "Riesgos y preguntas abiertas", "Plan de acción"],
            ),
        ];

        for (id, name, desc, prompt, sections) in builtin_templates {
            let sections_json = serde_json::to_string(&sections)?;
            conn.execute(
                "INSERT OR IGNORE INTO templates (id, name, description, prompt_instructions, sections_json, is_builtin)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                params![id, name, desc, prompt, sections_json],
            )?;
        }

        // Seed one welcoming sample meeting on first launch so the workspace immediately demonstrates
        // Granola-style raw notes + multi-speaker transcript + enhanced notes.
        let seeded_flag: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'initial_seed_done'",
                [],
                |r| r.get(0),
            )
            .optional()?;

        if seeded_flag.is_none() {
            let now = Utc::now().to_rfc3339();
            let meeting_id = Uuid::new_v4().to_string();
            let raw_notes = "- Revisar fechas de lanzamiento v2 con Sofía y Mateo\n- Priorizar audio local sin bot para Meet y Zoom\n- Pendiente validar sensibilidad de diferenciación de voces\n- Confirmar demo interna el jueves a las 11:00";
            let enhanced_notes = "## Resumen\nReunión de alineación para el lanzamiento de la versión local de notas de llamadas sin bots. El equipo confirmó priorizar la captura nativa de audio del sistema junto con la diferenciación automática de hablantes.\n\n## Puntos clave\n- **Captura local sin bot:** Sofía confirmó que los usuarios prefieren no ver un participante bot en Google Meet ni Zoom.\n- **Diferenciación de voces:** Se acordó separar la voz del micrófono local como «Tú» y agrupar los participantes remotos mediante huella acústica local.\n- **Privacidad SQLite:** Toda la base de datos y las transcripciones permanecen en el equipo.\n\n## Decisiones tomadas\n- Lanzar primero con soporte nativo para macOS (Core Audio Process Tap + Whisper local).\n- Mantener la demo interna el jueves a las 11:00.\n\n## Acciones y responsables\n- [ ] **Tú:** Validar la calibración de sensibilidad de hablantes con una llamada real de Google Meet.\n- [ ] **Sofía:** Preparar el guion de prueba para la demo del jueves.\n- [ ] **Mateo:** Revisar las plantillas de resumen y exportación a Markdown.";

            conn.execute(
                "INSERT INTO meetings (id, title, created_at, updated_at, started_at, ended_at, duration_secs, platform, folder, raw_notes, enhanced_notes, template_id, status)
                 VALUES (?1, ?2, ?3, ?3, ?3, ?3, 742.0, 'google_meet', 'Producto', ?4, ?5, 'executive_summary', 'completed')",
                params![
                    meeting_id,
                    "Sincronización de producto · Ejemplo de llamada",
                    now,
                    raw_notes,
                    enhanced_notes
                ],
            )?;

            let spk_you = Uuid::new_v4().to_string();
            let spk_sofia = Uuid::new_v4().to_string();
            let spk_mateo = Uuid::new_v4().to_string();

            conn.execute(
                "INSERT INTO speakers (id, meeting_id, label, is_local_user, color, avg_pitch_hz, sample_count, total_talk_secs)
                 VALUES (?1, ?2, 'Tú', 1, ?3, 132.0, 2, 18.5)",
                params![spk_you, meeting_id, LOCAL_USER_COLOR],
            )?;
            conn.execute(
                "INSERT INTO speakers (id, meeting_id, label, is_local_user, color, avg_pitch_hz, sample_count, total_talk_secs)
                 VALUES (?1, ?2, 'Sofía', 0, '#2563EB', 214.0, 2, 24.0)",
                params![spk_sofia, meeting_id, ],
            )?;
            conn.execute(
                "INSERT INTO speakers (id, meeting_id, label, is_local_user, color, avg_pitch_hz, sample_count, total_talk_secs)
                 VALUES (?1, ?2, 'Mateo', 0, '#C2410C', 118.0, 2, 19.5)",
                params![spk_mateo, meeting_id],
            )?;

            let demo_segments = vec![
                (&spk_you, "mic", 0i64, 8500i64, "Hola a todos. Hoy quiero alinear las fechas de lanzamiento y revisar como queda la captura local sin bots."),
                (&spk_sofia, "system", 9200, 21400, "Perfecto. En las entrevistas los clientes insistieron mucho en no unir un bot a Google Meet ni Zoom; prefieren que todo se grabe y transcriba desde el audio del equipo."),
                (&spk_mateo, "system", 22000, 32500, "Totalmente de acuerdo. Ademas, al separar el microfono del audio del sistema podemos distinguir inmediatamente cuando hablas tu y agrupar cada voz remota."),
                (&spk_you, "mic", 33400, 43400, "Buenisimo. Yo valido hoy la sensibilidad de diferenciacion en una llamada real de Google Meet para ajustar el umbral."),
                (&spk_sofia, "system", 44200, 56000, "Yo preparo el guion de prueba para la demo interna del jueves a las once y confirmo con el equipo."),
                (&spk_mateo, "system", 56800, 65800, "Y yo reviso las plantillas de notas mejoradas y la exportacion a Markdown para que quede lista."),
            ];

            for (speaker_id, source, start_ms, end_ms, text) in demo_segments {
                let seg_id = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO transcript_segments (id, meeting_id, speaker_id, source, start_ms, end_ms, text, confidence, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0.96, ?8)",
                    params![seg_id, meeting_id, speaker_id, source, start_ms, end_ms, text, now],
                )?;
            }

            conn.execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES ('initial_seed_done', '1')",
                [],
            )?;

            drop(conn);
            self.reindex_meeting_fts(&meeting_id)?;
        }

        Ok(())
    }

    pub fn reindex_meeting_fts(&self, meeting_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        Self::reindex_meeting_fts_locked(&conn, meeting_id)
    }

    fn reindex_meeting_fts_locked(conn: &Connection, meeting_id: &str) -> Result<()> {
        conn.execute(
            "DELETE FROM meetings_fts WHERE meeting_id = ?1",
            params![meeting_id],
        )?;

        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT title, raw_notes, enhanced_notes FROM meetings WHERE id = ?1",
                params![meeting_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;

        if let Some((title, raw_notes, enhanced_notes)) = row {
            let mut stmt = conn.prepare(
                "SELECT s.label || ': ' || ts.text
                 FROM transcript_segments ts
                 JOIN speakers s ON s.id = ts.speaker_id
                 WHERE ts.meeting_id = ?1
                 ORDER BY ts.start_ms ASC",
            )?;
            let lines: Vec<String> = stmt
                .query_map(params![meeting_id], |r| r.get(0))?
                .filter_map(|r| r.ok())
                .collect();
            let transcript_text = lines.join("\n");

            conn.execute(
                "INSERT INTO meetings_fts (meeting_id, title, raw_notes, enhanced_notes, transcript_text)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![meeting_id, title, raw_notes, enhanced_notes, transcript_text],
            )?;
        }
        Ok(())
    }

    pub fn list_meetings(
        &self,
        folder: Option<&str>,
        query: Option<&str>,
    ) -> Result<Vec<MeetingSummary>> {
        let conn = self.conn.lock().unwrap();
        let trimmed_query = query.map(|q| q.trim()).filter(|q| !q.is_empty());
        let folder_filter = folder.filter(|f| !f.is_empty() && *f != "Todas");

        if let Some(q) = trimmed_query {
            // Safe FTS5 prefix query
            let fts_tokens: Vec<String> = q
                .split_whitespace()
                .map(|tok| {
                    let clean: String = tok
                        .chars()
                        .filter(|c| c.is_alphanumeric() || *c == '_')
                        .collect();
                    if clean.is_empty() {
                        String::new()
                    } else {
                        format!("\"{}\"*", clean)
                    }
                })
                .filter(|s| !s.is_empty())
                .collect();

            if !fts_tokens.is_empty() {
                let fts_query = fts_tokens.join(" AND ");
                let sql = if folder_filter.is_some() {
                    "SELECT m.id, m.title, m.created_at, m.updated_at, m.duration_secs, m.platform, m.folder, m.status,
                            (SELECT COUNT(*) FROM transcript_segments WHERE meeting_id = m.id),
                            (SELECT COUNT(*) FROM speakers WHERE meeting_id = m.id),
                            length(trim(m.enhanced_notes)) > 0,
                            COALESCE(NULLIF(substr(trim(m.raw_notes), 1, 120), ''), substr(trim(m.enhanced_notes), 1, 120), '')
                     FROM meetings m
                     JOIN meetings_fts f ON f.meeting_id = m.id
                     WHERE meetings_fts MATCH ?1 AND m.folder = ?2
                     ORDER BY m.updated_at DESC"
                } else {
                    "SELECT m.id, m.title, m.created_at, m.updated_at, m.duration_secs, m.platform, m.folder, m.status,
                            (SELECT COUNT(*) FROM transcript_segments WHERE meeting_id = m.id),
                            (SELECT COUNT(*) FROM speakers WHERE meeting_id = m.id),
                            length(trim(m.enhanced_notes)) > 0,
                            COALESCE(NULLIF(substr(trim(m.raw_notes), 1, 120), ''), substr(trim(m.enhanced_notes), 1, 120), '')
                     FROM meetings m
                     JOIN meetings_fts f ON f.meeting_id = m.id
                     WHERE meetings_fts MATCH ?1
                     ORDER BY m.updated_at DESC"
                };

                let mut stmt = conn.prepare(sql)?;
                let rows = if let Some(fl) = folder_filter {
                    stmt.query_map(params![fts_query, fl], Self::map_meeting_summary)?
                        .collect::<rusqlite::Result<Vec<_>>>()?
                } else {
                    stmt.query_map(params![fts_query], Self::map_meeting_summary)?
                        .collect::<rusqlite::Result<Vec<_>>>()?
                };
                return Ok(rows);
            }
        }

        let sql = if folder_filter.is_some() {
            "SELECT m.id, m.title, m.created_at, m.updated_at, m.duration_secs, m.platform, m.folder, m.status,
                    (SELECT COUNT(*) FROM transcript_segments WHERE meeting_id = m.id),
                    (SELECT COUNT(*) FROM speakers WHERE meeting_id = m.id),
                    length(trim(m.enhanced_notes)) > 0,
                    COALESCE(NULLIF(substr(trim(m.raw_notes), 1, 120), ''), substr(trim(m.enhanced_notes), 1, 120), '')
             FROM meetings m
             WHERE m.folder = ?1
             ORDER BY m.updated_at DESC"
        } else {
            "SELECT m.id, m.title, m.created_at, m.updated_at, m.duration_secs, m.platform, m.folder, m.status,
                    (SELECT COUNT(*) FROM transcript_segments WHERE meeting_id = m.id),
                    (SELECT COUNT(*) FROM speakers WHERE meeting_id = m.id),
                    length(trim(m.enhanced_notes)) > 0,
                    COALESCE(NULLIF(substr(trim(m.raw_notes), 1, 120), ''), substr(trim(m.enhanced_notes), 1, 120), '')
             FROM meetings m
             ORDER BY m.updated_at DESC"
        };

        let mut stmt = conn.prepare(sql)?;
        let rows = if let Some(fl) = folder_filter {
            stmt.query_map(params![fl], Self::map_meeting_summary)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        } else {
            stmt.query_map([], Self::map_meeting_summary)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };

        Ok(rows)
    }

    fn map_meeting_summary(row: &rusqlite::Row) -> rusqlite::Result<MeetingSummary> {
        Ok(MeetingSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            created_at: row.get(2)?,
            updated_at: row.get(3)?,
            duration_secs: row.get(4)?,
            platform: row.get(5)?,
            folder: row.get(6)?,
            status: row.get(7)?,
            segment_count: row.get(8)?,
            speaker_count: row.get(9)?,
            has_enhanced_notes: row.get(10)?,
            snippet: row.get(11)?,
        })
    }

    pub fn list_folders(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT DISTINCT folder FROM meetings WHERE trim(folder) != '' ORDER BY folder ASC",
        )?;
        let folders = stmt
            .query_map([], |r| r.get(0))?
            .filter_map(|r| r.ok())
            .collect();
        Ok(folders)
    }

    pub fn create_meeting(
        &self,
        title: Option<&str>,
        platform: Option<&str>,
        folder: Option<&str>,
        local_user_label: &str,
    ) -> Result<MeetingDetail> {
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        let title_str = title
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .unwrap_or("Nueva llamada");
        let platform_str = platform.unwrap_or("google_meet");
        let folder_str = folder.unwrap_or("General");

        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO meetings (id, title, created_at, updated_at, platform, folder, raw_notes, enhanced_notes, template_id, status)
                 VALUES (?1, ?2, ?3, ?3, ?4, ?5, '', '', 'executive_summary', 'idle')",
                params![id, title_str, now, platform_str, folder_str],
            )?;

            // Create local user speaker profile immediately
            let spk_id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO speakers (id, meeting_id, label, is_local_user, color)
                 VALUES (?1, ?2, ?3, 1, ?4)",
                params![spk_id, id, local_user_label, LOCAL_USER_COLOR],
            )?;

            Self::reindex_meeting_fts_locked(&conn, &id)?;
        }

        self.get_meeting_detail(&id)
    }

    pub fn get_meeting_detail(&self, meeting_id: &str) -> Result<MeetingDetail> {
        let conn = self.conn.lock().unwrap();

        let meeting = conn.query_row(
            "SELECT id, title, created_at, updated_at, started_at, ended_at, duration_secs,
                    platform, folder, language, project_provider, project_target_id, project_target_name,
                    raw_notes, enhanced_notes, template_id, audio_path, status
             FROM meetings WHERE id = ?1",
            params![meeting_id],
            |r| {
                Ok(Meeting {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    started_at: r.get(4)?,
                    ended_at: r.get(5)?,
                    duration_secs: r.get(6)?,
                    platform: r.get(7)?,
                    folder: r.get(8)?,
                    language: r.get(9)?,
                    project_provider: r.get(10)?,
                    project_target_id: r.get(11)?,
                    project_target_name: r.get(12)?,
                    raw_notes: r.get(13)?,
                    enhanced_notes: r.get(14)?,
                    template_id: r.get(15)?,
                    audio_path: r.get(16)?,
                    status: r.get(17)?,
                })
            },
        )?;

        let mut spk_stmt = conn.prepare(
            "SELECT s.id, s.meeting_id, s.label, s.is_local_user, s.color, s.avg_pitch_hz, s.total_talk_secs,
                    (SELECT COUNT(*) FROM transcript_segments ts WHERE ts.speaker_id = s.id)
             FROM speakers s
             WHERE s.meeting_id = ?1
             ORDER BY s.is_local_user DESC, s.total_talk_secs DESC, s.label ASC",
        )?;
        let speakers: Vec<Speaker> = spk_stmt
            .query_map(params![meeting_id], |r| {
                Ok(Speaker {
                    id: r.get(0)?,
                    meeting_id: r.get(1)?,
                    label: r.get(2)?,
                    is_local_user: r.get::<_, i64>(3)? != 0,
                    color: r.get(4)?,
                    avg_pitch_hz: r.get(5)?,
                    total_talk_secs: r.get(6)?,
                    segment_count: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut seg_stmt = conn.prepare(
            "SELECT ts.id, ts.meeting_id, ts.speaker_id, s.label, s.color, s.is_local_user,
                    ts.source, ts.start_ms, ts.end_ms, ts.text, ts.confidence, ts.created_at
             FROM transcript_segments ts
             JOIN speakers s ON s.id = ts.speaker_id
             WHERE ts.meeting_id = ?1
             ORDER BY ts.start_ms ASC, ts.created_at ASC",
        )?;
        let segments: Vec<TranscriptSegment> = seg_stmt
            .query_map(params![meeting_id], |r| {
                Ok(TranscriptSegment {
                    id: r.get(0)?,
                    meeting_id: r.get(1)?,
                    speaker_id: r.get(2)?,
                    speaker_label: r.get(3)?,
                    speaker_color: r.get(4)?,
                    is_local_user: r.get::<_, i64>(5)? != 0,
                    source: r.get(6)?,
                    start_ms: r.get(7)?,
                    end_ms: r.get(8)?,
                    text: r.get(9)?,
                    confidence: r.get(10)?,
                    created_at: r.get(11)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let action_items = Self::list_action_items_locked(&conn, meeting_id)?;

        Ok(MeetingDetail {
            meeting,
            speakers,
            segments,
            action_items,
        })
    }

    pub fn update_meeting(&self, payload: UpdateMeetingPayload) -> Result<Meeting> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();

        if let Some(title) = payload.title {
            conn.execute(
                "UPDATE meetings SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![title, now, payload.id],
            )?;
        }
        if let Some(raw_notes) = payload.raw_notes {
            conn.execute(
                "UPDATE meetings SET raw_notes = ?1, updated_at = ?2 WHERE id = ?3",
                params![raw_notes, now, payload.id],
            )?;
        }
        if let Some(enhanced_notes) = payload.enhanced_notes {
            conn.execute(
                "UPDATE meetings SET enhanced_notes = ?1, updated_at = ?2 WHERE id = ?3",
                params![enhanced_notes, now, payload.id],
            )?;
        }
        if let Some(platform) = payload.platform {
            conn.execute(
                "UPDATE meetings SET platform = ?1, updated_at = ?2 WHERE id = ?3",
                params![platform, now, payload.id],
            )?;
        }
        if let Some(folder) = payload.folder {
            conn.execute(
                "UPDATE meetings SET folder = ?1, updated_at = ?2 WHERE id = ?3",
                params![folder, now, payload.id],
            )?;
        }
        if let Some(language) = payload.language {
            conn.execute(
                "UPDATE meetings SET language = ?1, updated_at = ?2 WHERE id = ?3",
                params![language, now, payload.id],
            )?;
        }
        if let Some(project_provider) = payload.project_provider {
            conn.execute(
                "UPDATE meetings SET project_provider = ?1, updated_at = ?2 WHERE id = ?3",
                params![project_provider, now, payload.id],
            )?;
        }
        if let Some(project_target_id) = payload.project_target_id {
            conn.execute(
                "UPDATE meetings SET project_target_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![project_target_id, now, payload.id],
            )?;
        }
        if let Some(project_target_name) = payload.project_target_name {
            conn.execute(
                "UPDATE meetings SET project_target_name = ?1, updated_at = ?2 WHERE id = ?3",
                params![project_target_name, now, payload.id],
            )?;
        }
        if let Some(template_id) = payload.template_id {
            conn.execute(
                "UPDATE meetings SET template_id = ?1, updated_at = ?2 WHERE id = ?3",
                params![template_id, now, payload.id],
            )?;
        }

        Self::reindex_meeting_fts_locked(&conn, &payload.id)?;

        let meeting = conn.query_row(
            "SELECT id, title, created_at, updated_at, started_at, ended_at, duration_secs,
                    platform, folder, language, project_provider, project_target_id, project_target_name,
                    raw_notes, enhanced_notes, template_id, audio_path, status
             FROM meetings WHERE id = ?1",
            params![payload.id],
            |r| {
                Ok(Meeting {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    created_at: r.get(2)?,
                    updated_at: r.get(3)?,
                    started_at: r.get(4)?,
                    ended_at: r.get(5)?,
                    duration_secs: r.get(6)?,
                    platform: r.get(7)?,
                    folder: r.get(8)?,
                    language: r.get(9)?,
                    project_provider: r.get(10)?,
                    project_target_id: r.get(11)?,
                    project_target_name: r.get(12)?,
                    raw_notes: r.get(13)?,
                    enhanced_notes: r.get(14)?,
                    template_id: r.get(15)?,
                    audio_path: r.get(16)?,
                    status: r.get(17)?,
                })
            },
        )?;

        Ok(meeting)
    }

    pub fn set_meeting_recording_state(
        &self,
        meeting_id: &str,
        status: &str,
        duration_secs: Option<f64>,
        audio_path: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        if status == "recording" {
            conn.execute(
                "UPDATE meetings SET status = 'recording', started_at = COALESCE(started_at, ?1), updated_at = ?1 WHERE id = ?2",
                params![now, meeting_id],
            )?;
        } else {
            conn.execute(
                "UPDATE meetings SET status = ?1, ended_at = ?2, updated_at = ?2,
                 duration_secs = COALESCE(?3, duration_secs),
                 audio_path = COALESCE(?4, audio_path)
                 WHERE id = ?5",
                params![status, now, duration_secs, audio_path, meeting_id],
            )?;
        }
        Ok(())
    }

    pub fn recover_stale_recordings(&self) -> Result<usize> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        let updated = conn.execute(
            "UPDATE meetings SET status = 'completed', ended_at = COALESCE(ended_at, ?1), updated_at = ?1
             WHERE status = 'recording'",
            params![now],
        )?;
        Ok(updated)
    }

    pub fn delete_meeting(&self, meeting_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM meetings_fts WHERE meeting_id = ?1",
            params![meeting_id],
        )?;
        conn.execute("DELETE FROM meetings WHERE id = ?1", params![meeting_id])?;
        Ok(())
    }

    pub fn get_local_user_speaker(&self, meeting_id: &str, default_label: &str) -> Result<Speaker> {
        let conn = self.conn.lock().unwrap();
        let existing: Option<Speaker> = conn
            .query_row(
                "SELECT id, meeting_id, label, is_local_user, color, avg_pitch_hz, total_talk_secs
                 FROM speakers WHERE meeting_id = ?1 AND is_local_user = 1 LIMIT 1",
                params![meeting_id],
                |r| {
                    Ok(Speaker {
                        id: r.get(0)?,
                        meeting_id: r.get(1)?,
                        label: r.get(2)?,
                        is_local_user: true,
                        color: r.get(4)?,
                        avg_pitch_hz: r.get(5)?,
                        total_talk_secs: r.get(6)?,
                        segment_count: 0,
                    })
                },
            )
            .optional()?;

        if let Some(spk) = existing {
            return Ok(spk);
        }

        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO speakers (id, meeting_id, label, is_local_user, color)
             VALUES (?1, ?2, ?3, 1, ?4)",
            params![id, meeting_id, default_label, LOCAL_USER_COLOR],
        )?;

        Ok(Speaker {
            id,
            meeting_id: meeting_id.to_string(),
            label: default_label.to_string(),
            is_local_user: true,
            color: LOCAL_USER_COLOR.to_string(),
            avg_pitch_hz: 0.0,
            total_talk_secs: 0.0,
            segment_count: 0,
        })
    }

    /// Loads remote speaker centroids for a meeting so acoustic diarization can resume seamlessly across pauses/restarts.
    pub fn load_remote_speaker_centroids(
        &self,
        meeting_id: &str,
    ) -> Result<Vec<(String, String, String, Vec<f32>, f32, usize)>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, label, color, centroid_json, avg_pitch_hz, sample_count
             FROM speakers
             WHERE meeting_id = ?1 AND is_local_user = 0",
        )?;
        let rows = stmt
            .query_map(params![meeting_id], |r| {
                let centroid_str: String = r.get(3)?;
                let centroid: Vec<f32> = serde_json::from_str(&centroid_str).unwrap_or_default();
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    centroid,
                    r.get::<_, f32>(4)?,
                    r.get::<_, i64>(5)?.max(0) as usize,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn create_remote_speaker(
        &self,
        meeting_id: &str,
        label: &str,
        color: &str,
        centroid: &[f32],
        pitch_hz: f32,
    ) -> Result<Speaker> {
        let conn = self.conn.lock().unwrap();
        let id = Uuid::new_v4().to_string();
        let centroid_json = serde_json::to_string(centroid)?;
        conn.execute(
            "INSERT INTO speakers (id, meeting_id, label, is_local_user, color, centroid_json, avg_pitch_hz, sample_count, total_talk_secs)
             VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, 1, 0)",
            params![id, meeting_id, label, color, centroid_json, pitch_hz],
        )?;
        Ok(Speaker {
            id,
            meeting_id: meeting_id.to_string(),
            label: label.to_string(),
            is_local_user: false,
            color: color.to_string(),
            avg_pitch_hz: pitch_hz,
            total_talk_secs: 0.0,
            segment_count: 0,
        })
    }

    pub fn update_speaker_centroid(
        &self,
        speaker_id: &str,
        centroid: &[f32],
        avg_pitch_hz: f32,
        sample_count: usize,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let centroid_json = serde_json::to_string(centroid)?;
        conn.execute(
            "UPDATE speakers SET centroid_json = ?1, avg_pitch_hz = ?2, sample_count = ?3 WHERE id = ?4",
            params![centroid_json, avg_pitch_hz, sample_count as i64, speaker_id],
        )?;
        Ok(())
    }

    pub fn insert_transcript_segment(
        &self,
        meeting_id: &str,
        speaker_id: &str,
        source: &str,
        start_ms: i64,
        end_ms: i64,
        text: &str,
        confidence: f32,
    ) -> Result<TranscriptSegment> {
        let conn = self.conn.lock().unwrap();
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let talk_secs = ((end_ms - start_ms).max(300) as f64) / 1000.0;

        conn.execute(
            "INSERT INTO transcript_segments (id, meeting_id, speaker_id, source, start_ms, end_ms, text, confidence, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, meeting_id, speaker_id, source, start_ms, end_ms, text, confidence, now],
        )?;

        conn.execute(
            "UPDATE speakers SET total_talk_secs = total_talk_secs + ?1 WHERE id = ?2",
            params![talk_secs, speaker_id],
        )?;

        let end_secs = (end_ms as f64) / 1000.0;
        conn.execute(
            "UPDATE meetings SET updated_at = ?1, duration_secs = MAX(duration_secs, ?2) WHERE id = ?3",
            params![now, end_secs, meeting_id],
        )?;

        let (speaker_label, speaker_color, is_local_user): (String, String, bool) = conn.query_row(
            "SELECT label, color, is_local_user FROM speakers WHERE id = ?1",
            params![speaker_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)),
        )?;

        Self::reindex_meeting_fts_locked(&conn, meeting_id)?;

        Ok(TranscriptSegment {
            id,
            meeting_id: meeting_id.to_string(),
            speaker_id: speaker_id.to_string(),
            speaker_label,
            speaker_color,
            is_local_user,
            source: source.to_string(),
            start_ms,
            end_ms,
            text: text.to_string(),
            confidence,
            created_at: now,
        })
    }

    pub fn rename_speaker(
        &self,
        speaker_id: &str,
        new_label: &str,
        new_color: Option<&str>,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let meeting_id: String = conn.query_row(
            "SELECT meeting_id FROM speakers WHERE id = ?1",
            params![speaker_id],
            |r| r.get(0),
        )?;

        if let Some(color) = new_color {
            conn.execute(
                "UPDATE speakers SET label = ?1, color = ?2 WHERE id = ?3",
                params![new_label.trim(), color, speaker_id],
            )?;
        } else {
            conn.execute(
                "UPDATE speakers SET label = ?1 WHERE id = ?2",
                params![new_label.trim(), speaker_id],
            )?;
        }

        Self::reindex_meeting_fts_locked(&conn, &meeting_id)?;
        Ok(())
    }

    pub fn merge_speakers(&self, source_speaker_id: &str, target_speaker_id: &str) -> Result<()> {
        if source_speaker_id == target_speaker_id {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap();
        let meeting_id: String = conn.query_row(
            "SELECT meeting_id FROM speakers WHERE id = ?1",
            params![target_speaker_id],
            |r| r.get(0),
        )?;

        let source_talk: f64 = conn.query_row(
            "SELECT total_talk_secs FROM speakers WHERE id = ?1",
            params![source_speaker_id],
            |r| r.get(0),
        )?;

        conn.execute(
            "UPDATE transcript_segments SET speaker_id = ?1 WHERE speaker_id = ?2",
            params![target_speaker_id, source_speaker_id],
        )?;
        conn.execute(
            "UPDATE speakers SET total_talk_secs = total_talk_secs + ?1 WHERE id = ?2",
            params![source_talk, target_speaker_id],
        )?;
        conn.execute(
            "DELETE FROM speakers WHERE id = ?1",
            params![source_speaker_id],
        )?;

        Self::reindex_meeting_fts_locked(&conn, &meeting_id)?;
        Ok(())
    }

    pub fn reassign_segment_speaker(&self, segment_id: &str, new_speaker_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let (meeting_id, old_speaker_id, start_ms, end_ms): (String, String, i64, i64) =
            conn.query_row(
                "SELECT meeting_id, speaker_id, start_ms, end_ms FROM transcript_segments WHERE id = ?1",
                params![segment_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;

        if old_speaker_id == new_speaker_id {
            return Ok(());
        }

        let talk_secs = ((end_ms - start_ms).max(300) as f64) / 1000.0;
        conn.execute(
            "UPDATE transcript_segments SET speaker_id = ?1 WHERE id = ?2",
            params![new_speaker_id, segment_id],
        )?;
        conn.execute(
            "UPDATE speakers SET total_talk_secs = MAX(0, total_talk_secs - ?1) WHERE id = ?2",
            params![talk_secs, old_speaker_id],
        )?;
        conn.execute(
            "UPDATE speakers SET total_talk_secs = total_talk_secs + ?1 WHERE id = ?2",
            params![talk_secs, new_speaker_id],
        )?;

        Self::reindex_meeting_fts_locked(&conn, &meeting_id)?;
        Ok(())
    }

    pub fn update_segment_text(&self, segment_id: &str, new_text: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let meeting_id: String = conn.query_row(
            "SELECT meeting_id FROM transcript_segments WHERE id = ?1",
            params![segment_id],
            |r| r.get(0),
        )?;
        conn.execute(
            "UPDATE transcript_segments SET text = ?1 WHERE id = ?2",
            params![new_text.trim(), segment_id],
        )?;
        Self::reindex_meeting_fts_locked(&conn, &meeting_id)?;
        Ok(())
    }

    pub fn delete_transcript_segment(&self, segment_id: &str) -> Result<String> {
        let conn = self.conn.lock().unwrap();
        let meeting_id: String = conn.query_row(
            "SELECT meeting_id FROM transcript_segments WHERE id = ?1",
            params![segment_id],
            |r| r.get(0),
        )?;
        conn.execute(
            "DELETE FROM transcript_segments WHERE id = ?1",
            params![segment_id],
        )?;
        Self::reindex_meeting_fts_locked(&conn, &meeting_id)?;
        Ok(meeting_id)
    }

    pub fn has_transcript_undo_snapshot(&self, meeting_id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM transcript_snapshots WHERE meeting_id = ?1",
            params![meeting_id],
            |r| r.get(0),
        )?;
        Ok(exists > 0)
    }

    /// Snapshots original segments losslessly (never overwriting previously saved original text),
    /// then atomically applies transcript cleanup edits & deletes.
    pub fn apply_transcript_cleanup(
        &self,
        meeting_id: &str,
        ops: &[crate::transcribe::cleanup::SegmentCleanupOp],
    ) -> Result<(usize, usize)> {
        if ops.is_empty() {
            return Ok((0, 0));
        }

        // Capture current segments and merge with any existing original snapshot so running cleanup
        // multiple times NEVER overwrites the true original raw Whisper transcription.
        let (snapshot_json, now) = {
            let conn = self.conn.lock().unwrap();
            let existing_json: Option<String> = conn
                .query_row(
                    "SELECT segments_json FROM transcript_snapshots WHERE meeting_id = ?1",
                    params![meeting_id],
                    |r| r.get(0),
                )
                .optional()?;

            let mut merged_rows: Vec<(String, String, String, i64, i64, String, f32, String)> =
                existing_json
                    .as_deref()
                    .and_then(|j| serde_json::from_str(j).ok())
                    .unwrap_or_default();

            let known_ids: std::collections::HashSet<String> =
                merged_rows.iter().map(|r| r.0.clone()).collect();

            let mut stmt = conn.prepare(
                "SELECT id, speaker_id, source, start_ms, end_ms, text, confidence, created_at
                 FROM transcript_segments
                 WHERE meeting_id = ?1
                 ORDER BY start_ms ASC, created_at ASC",
            )?;
            let current_rows = stmt
                .query_map(params![meeting_id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, f32>(6)?,
                        r.get::<_, String>(7)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;

            for row in current_rows {
                if !known_ids.contains(&row.0) {
                    merged_rows.push(row);
                }
            }
            merged_rows.sort_by(|a, b| a.3.cmp(&b.3).then_with(|| a.7.cmp(&b.7)));

            (serde_json::to_string(&merged_rows)?, Utc::now().to_rfc3339())
        };

        let mut edited = 0usize;
        let mut deleted = 0usize;

        {
            let mut conn = self.conn.lock().unwrap();
            let tx = conn.transaction()?;

            tx.execute(
                "INSERT OR REPLACE INTO transcript_snapshots (meeting_id, segments_json, created_at)
                 VALUES (?1, ?2, ?3)",
                params![meeting_id, snapshot_json, now],
            )?;

            for op in ops {
                match op {
                    crate::transcribe::cleanup::SegmentCleanupOp::Edit { id, new_text } => {
                        let changed = tx.execute(
                            "UPDATE transcript_segments SET text = ?1 WHERE id = ?2 AND meeting_id = ?3",
                            params![new_text.trim(), id, meeting_id],
                        )?;
                        if changed > 0 {
                            edited += 1;
                        }
                    }
                    crate::transcribe::cleanup::SegmentCleanupOp::Delete { id } => {
                        let removed = tx.execute(
                            "DELETE FROM transcript_segments WHERE id = ?1 AND meeting_id = ?2",
                            params![id, meeting_id],
                        )?;
                        if removed > 0 {
                            deleted += 1;
                        }
                    }
                }
            }

            tx.commit()?;
            Self::reindex_meeting_fts_locked(&conn, meeting_id)?;
        }

        Ok((edited, deleted))
    }

    /// Returns the preserved pre-cleanup original transcript segments (hydrated with current speaker metadata)
    /// so the user can view or compare against the original version at any time without losing data.
    pub fn get_original_transcript_segments(
        &self,
        meeting_id: &str,
    ) -> Result<Vec<TranscriptSegment>> {
        let conn = self.conn.lock().unwrap();
        let snapshot_json: Option<String> = conn
            .query_row(
                "SELECT segments_json FROM transcript_snapshots WHERE meeting_id = ?1",
                params![meeting_id],
                |r| r.get(0),
            )
            .optional()?;

        let Some(json) = snapshot_json else {
            return Ok(Vec::new());
        };

        let rows: Vec<(String, String, String, i64, i64, String, f32, String)> =
            serde_json::from_str(&json)?;

        let mut spk_stmt = conn.prepare(
            "SELECT id, label, color, is_local_user FROM speakers WHERE meeting_id = ?1",
        )?;
        let spk_rows: Vec<(String, String, String, bool)> = spk_stmt
            .query_map(params![meeting_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, i64>(3)? != 0,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut out = Vec::with_capacity(rows.len());
        for (id, speaker_id, source, start_ms, end_ms, text, confidence, created_at) in rows {
            let spk = spk_rows
                .iter()
                .find(|s| s.0 == speaker_id)
                .or_else(|| {
                    let want_local = source == "mic";
                    spk_rows.iter().find(|s| s.3 == want_local)
                })
                .or_else(|| spk_rows.first());

            let (resolved_spk_id, label, color, is_local) = match spk {
                Some((sid, lbl, col, loc)) => (sid.clone(), lbl.clone(), col.clone(), *loc),
                None => (
                    speaker_id,
                    if source == "mic" {
                        "Tú".to_string()
                    } else {
                        "Participante".to_string()
                    },
                    LOCAL_USER_COLOR.to_string(),
                    source == "mic",
                ),
            };

            out.push(TranscriptSegment {
                id,
                meeting_id: meeting_id.to_string(),
                speaker_id: resolved_spk_id,
                speaker_label: label,
                speaker_color: color,
                is_local_user: is_local,
                source,
                start_ms,
                end_ms,
                text,
                confidence,
                created_at,
            });
        }
        Ok(out)
    }

    /// Restores a single turn from the preserved pre-cleanup snapshot (either reverting an edit
    /// or re-inserting a turn that was deleted during cleanup) without discarding other edits.
    pub fn restore_original_segment(
        &self,
        meeting_id: &str,
        segment_id: &str,
    ) -> Result<MeetingDetail> {
        let original = self
            .get_original_transcript_segments(meeting_id)?
            .into_iter()
            .find(|s| s.id == segment_id);

        let Some(orig) = original else {
            return self.get_meeting_detail(meeting_id);
        };

        {
            let mut conn = self.conn.lock().unwrap();
            let tx = conn.transaction()?;
            let updated = tx.execute(
                "UPDATE transcript_segments SET text = ?1 WHERE id = ?2 AND meeting_id = ?3",
                params![orig.text, orig.id, meeting_id],
            )?;
            if updated == 0 {
                tx.execute(
                    "INSERT INTO transcript_segments
                     (id, meeting_id, speaker_id, source, start_ms, end_ms, text, confidence, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        orig.id,
                        meeting_id,
                        orig.speaker_id,
                        orig.source,
                        orig.start_ms,
                        orig.end_ms,
                        orig.text,
                        orig.confidence,
                        orig.created_at
                    ],
                )?;
            }
            tx.commit()?;
            Self::reindex_meeting_fts_locked(&conn, meeting_id)?;
        }

        self.get_meeting_detail(meeting_id)
    }

    /// Restores the entire pre-cleanup transcript snapshot for a meeting and clears the snapshot.
    pub fn undo_transcript_cleanup(&self, meeting_id: &str) -> Result<MeetingDetail> {
        let originals = self.get_original_transcript_segments(meeting_id)?;
        if originals.is_empty() {
            return self.get_meeting_detail(meeting_id);
        }

        {
            let mut conn = self.conn.lock().unwrap();
            let tx = conn.transaction()?;
            tx.execute(
                "DELETE FROM transcript_segments WHERE meeting_id = ?1",
                params![meeting_id],
            )?;
            for seg in originals {
                tx.execute(
                    "INSERT INTO transcript_segments
                     (id, meeting_id, speaker_id, source, start_ms, end_ms, text, confidence, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        seg.id,
                        meeting_id,
                        seg.speaker_id,
                        seg.source,
                        seg.start_ms,
                        seg.end_ms,
                        seg.text,
                        seg.confidence,
                        seg.created_at
                    ],
                )?;
            }
            tx.execute(
                "DELETE FROM transcript_snapshots WHERE meeting_id = ?1",
                params![meeting_id],
            )?;
            tx.commit()?;
            Self::reindex_meeting_fts_locked(&conn, meeting_id)?;
        }

        self.get_meeting_detail(meeting_id)
    }

    pub fn list_templates(&self) -> Result<Vec<NoteTemplate>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, description, prompt_instructions, sections_json, is_builtin
             FROM templates ORDER BY is_builtin DESC, name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let sec_str: String = r.get(4)?;
                let sections: Vec<String> = serde_json::from_str(&sec_str).unwrap_or_default();
                Ok(NoteTemplate {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    prompt_instructions: r.get(3)?,
                    sections,
                    is_builtin: r.get::<_, i64>(5)? != 0,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_template(&self, template_id: &str) -> Result<Option<NoteTemplate>> {
        let conn = self.conn.lock().unwrap();
        let tpl = conn
            .query_row(
                "SELECT id, name, description, prompt_instructions, sections_json, is_builtin
                 FROM templates WHERE id = ?1",
                params![template_id],
                |r| {
                    let sec_str: String = r.get(4)?;
                    let sections: Vec<String> = serde_json::from_str(&sec_str).unwrap_or_default();
                    Ok(NoteTemplate {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        description: r.get(2)?,
                        prompt_instructions: r.get(3)?,
                        sections,
                        is_builtin: r.get::<_, i64>(5)? != 0,
                    })
                },
            )
            .optional()?;
        Ok(tpl)
    }

    pub fn get_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |r| r.get(0),
            )
            .optional()?;

        if let Some(json) = raw {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&json) {
                return Ok(parsed);
            }
        }
        Ok(AppSettings::default())
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('app_settings', ?1)",
            params![json],
        )?;
        Ok(())
    }

    pub fn get_user_voice_profile(&self) -> Result<Option<UserVoiceProfile>> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'user_voice_profile'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw.and_then(|json| serde_json::from_str::<UserVoiceProfile>(&json).ok()))
    }

    pub fn get_user_voice_profile_summary(&self) -> Result<UserVoiceProfileSummary> {
        if let Some(p) = self.get_user_voice_profile()? {
            Ok(UserVoiceProfileSummary {
                enrolled: true,
                pitch_hz: p.pitch_hz,
                rms_baseline: p.rms_baseline,
                sample_secs: p.sample_secs,
                enrolled_at: Some(p.enrolled_at),
            })
        } else {
            Ok(UserVoiceProfileSummary {
                enrolled: false,
                pitch_hz: 0.0,
                rms_baseline: 0.0,
                sample_secs: 0.0,
                enrolled_at: None,
            })
        }
    }

    pub fn save_user_voice_profile(&self, profile: &UserVoiceProfile) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(profile)?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES ('user_voice_profile', ?1)",
            params![json],
        )?;
        Ok(())
    }

    pub fn clear_user_voice_profile(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM settings WHERE key = 'user_voice_profile'", [])?;
        Ok(())
    }

    pub fn export_meeting_markdown(&self, meeting_id: &str) -> Result<String> {
        let detail = self.get_meeting_detail(meeting_id)?;
        let m = &detail.meeting;
        let mut md = String::new();
        md.push_str(&format!("# {}\n\n", m.title));
        md.push_str(&format!(
            "- **Fecha:** {}\n- **Plataforma:** {}\n- **Carpeta:** {}\n- **Duracion:** {}\n\n",
            m.created_at,
            m.platform,
            m.folder,
            format_duration(m.duration_secs)
        ));

        if !m.enhanced_notes.trim().is_empty() {
            md.push_str("## Notas mejoradas\n\n");
            md.push_str(m.enhanced_notes.trim());
            md.push_str("\n\n");
        }

        if !m.raw_notes.trim().is_empty() {
            md.push_str("## Mis notas originales\n\n");
            md.push_str(m.raw_notes.trim());
            md.push_str("\n\n");
        }

        if !detail.segments.is_empty() {
            md.push_str("## Transcripcion\n\n");
            for seg in &detail.segments {
                let ts = format_ms(seg.start_ms);
                md.push_str(&format!(
                    "**[{}] {}:** {}\n\n",
                    ts, seg.speaker_label, seg.text
                ));
            }
        }

        Ok(md)
    }

    // =========================================================================
    // Action Items CRUD & Ticket Linking
    // =========================================================================

    fn map_action_item(r: &rusqlite::Row) -> rusqlite::Result<ActionItem> {
        let labels_str: String = r.get(6)?;
        let labels: Vec<String> = serde_json::from_str(&labels_str).unwrap_or_default();
        Ok(ActionItem {
            id: r.get(0)?,
            meeting_id: r.get(1)?,
            title: r.get(2)?,
            description: r.get(3)?,
            assignee: r.get(4)?,
            priority: r.get(5)?,
            labels,
            source_segment_id: r.get(7)?,
            source_quote: r.get(8)?,
            status: r.get(9)?,
            ticket_provider: r.get(10)?,
            ticket_target: r.get(11)?,
            ticket_external_id: r.get(12)?,
            ticket_url: r.get(13)?,
            created_at: r.get(14)?,
            updated_at: r.get(15)?,
        })
    }

    fn list_action_items_locked(conn: &Connection, meeting_id: &str) -> Result<Vec<ActionItem>> {
        let mut stmt = conn.prepare(
            "SELECT id, meeting_id, title, description, assignee, priority, labels_json,
                    source_segment_id, source_quote, status, ticket_provider, ticket_target,
                    ticket_external_id, ticket_url, created_at, updated_at
             FROM action_items
             WHERE meeting_id = ?1
             ORDER BY created_at ASC",
        )?;
        let rows = stmt
            .query_map(params![meeting_id], Self::map_action_item)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_action_item(&self, id: &str) -> Result<ActionItem> {
        let conn = self.conn.lock().unwrap();
        let item = conn.query_row(
            "SELECT id, meeting_id, title, description, assignee, priority, labels_json,
                    source_segment_id, source_quote, status, ticket_provider, ticket_target,
                    ticket_external_id, ticket_url, created_at, updated_at
             FROM action_items WHERE id = ?1",
            params![id],
            Self::map_action_item,
        )?;
        Ok(item)
    }

    pub fn list_action_items(&self, meeting_id: &str) -> Result<Vec<ActionItem>> {
        let conn = self.conn.lock().unwrap();
        Self::list_action_items_locked(&conn, meeting_id)
    }

    pub fn create_action_item(&self, payload: CreateActionItemPayload) -> Result<ActionItem> {
        let now = Utc::now().to_rfc3339();
        let id = Uuid::new_v4().to_string();
        let labels_json = serde_json::to_string(&payload.labels.unwrap_or_default())?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO action_items (
                id, meeting_id, title, description, assignee, priority, labels_json,
                source_segment_id, source_quote, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'pending', ?10, ?10)",
            params![
                id,
                payload.meeting_id,
                payload.title.trim(),
                payload.description.unwrap_or_default().trim(),
                payload.assignee.unwrap_or_default().trim(),
                payload.priority.unwrap_or_else(|| "medium".to_string()),
                labels_json,
                payload.source_segment_id,
                payload.source_quote.unwrap_or_default(),
                now,
            ],
        )?;
        drop(conn);
        self.get_action_item(&id)
    }

    pub fn update_action_item(&self, payload: UpdateActionItemPayload) -> Result<ActionItem> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();

        if let Some(title) = payload.title {
            conn.execute(
                "UPDATE action_items SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![title, now, payload.id],
            )?;
        }
        if let Some(description) = payload.description {
            conn.execute(
                "UPDATE action_items SET description = ?1, updated_at = ?2 WHERE id = ?3",
                params![description, now, payload.id],
            )?;
        }
        if let Some(assignee) = payload.assignee {
            conn.execute(
                "UPDATE action_items SET assignee = ?1, updated_at = ?2 WHERE id = ?3",
                params![assignee, now, payload.id],
            )?;
        }
        if let Some(priority) = payload.priority {
            conn.execute(
                "UPDATE action_items SET priority = ?1, updated_at = ?2 WHERE id = ?3",
                params![priority, now, payload.id],
            )?;
        }
        if let Some(labels) = payload.labels {
            let labels_json = serde_json::to_string(&labels)?;
            conn.execute(
                "UPDATE action_items SET labels_json = ?1, updated_at = ?2 WHERE id = ?3",
                params![labels_json, now, payload.id],
            )?;
        }
        if let Some(status) = payload.status {
            conn.execute(
                "UPDATE action_items SET status = ?1, updated_at = ?2 WHERE id = ?3",
                params![status, now, payload.id],
            )?;
        }

        drop(conn);
        self.get_action_item(&payload.id)
    }

    pub fn mark_action_item_ticket_created(
        &self,
        action_item_id: &str,
        provider_id: &str,
        target_id: &str,
        external_id: &str,
        url: &str,
    ) -> Result<ActionItem> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE action_items
             SET status = 'ticket_created',
                 ticket_provider = ?1,
                 ticket_target = ?2,
                 ticket_external_id = ?3,
                 ticket_url = ?4,
                 updated_at = ?5
             WHERE id = ?6",
            params![provider_id, target_id, external_id, url, now, action_item_id],
        )?;
        drop(conn);
        self.get_action_item(action_item_id)
    }

    pub fn delete_action_item(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM action_items WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Splits one action item into two editable items (attempting a smart clause split on title first).
    pub fn split_action_item(&self, id: &str, ui_language: &str) -> Result<Vec<ActionItem>> {
        let orig = self.get_action_item(id)?;

        // Try splitting title on natural compound separators if both halves are meaningful
        let mut first_title = orig.title.clone();
        let mut second_title = if ui_language == "en" {
            format!("{} (part 2)", orig.title)
        } else {
            format!("{} (parte 2)", orig.title)
        };

        let lower = orig.title.to_lowercase();
        for sep in [" y ", ", y ", " and ", ", and ", "; ", " / "] {
            if let Some(pos) = lower.find(sep) {
                let left = orig.title[..pos].trim();
                let right = orig.title[pos + sep.len()..].trim();
                if left.len() >= 8 && right.len() >= 8 {
                    first_title = left.to_string();
                    let mut chars = right.chars();
                    second_title = match chars.next() {
                        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                        None => right.to_string(),
                    };
                    break;
                }
            }
        }

        self.update_action_item(UpdateActionItemPayload {
            id: orig.id.clone(),
            title: Some(first_title),
            description: None,
            assignee: None,
            priority: None,
            labels: None,
            status: None,
        })?;

        self.create_action_item(CreateActionItemPayload {
            meeting_id: orig.meeting_id.clone(),
            title: second_title,
            description: Some(orig.description),
            assignee: Some(orig.assignee),
            priority: Some(orig.priority),
            labels: Some(orig.labels),
            source_segment_id: orig.source_segment_id,
            source_quote: Some(orig.source_quote),
        })?;

        self.list_action_items(&orig.meeting_id)
    }

    /// Merges 2+ action items into the first item, combining descriptions, quotes, labels, and highest priority.
    pub fn merge_action_items(&self, ids: &[String]) -> Result<Vec<ActionItem>> {
        if ids.len() < 2 {
            if let Some(first_id) = ids.first() {
                let item = self.get_action_item(first_id)?;
                return self.list_action_items(&item.meeting_id);
            }
            return Ok(Vec::new());
        }

        let mut items = Vec::new();
        for id in ids {
            if let Ok(it) = self.get_action_item(id) {
                if it.status != "ticket_created" {
                    items.push(it);
                }
            }
        }
        if items.len() < 2 {
            if let Some(first) = items.first() {
                return self.list_action_items(&first.meeting_id);
            }
            return Ok(Vec::new());
        }

        let primary = items[0].clone();
        let prio_rank = |p: &str| match p {
            "urgent" => 3,
            "high" => 2,
            "medium" => 1,
            _ => 0,
        };

        let mut merged_desc_parts: Vec<String> = Vec::new();
        let mut merged_quotes: Vec<String> = Vec::new();
        let mut merged_labels: Vec<String> = Vec::new();
        let mut best_priority = primary.priority.clone();
        let mut best_assignee = primary.assignee.clone();

        for it in &items {
            if prio_rank(&it.priority) > prio_rank(&best_priority) {
                best_priority = it.priority.clone();
            }
            if best_assignee.trim().is_empty() && !it.assignee.trim().is_empty() {
                best_assignee = it.assignee.clone();
            }
            if !it.description.trim().is_empty()
                && !merged_desc_parts.iter().any(|p| p == it.description.trim())
            {
                merged_desc_parts.push(it.description.trim().to_string());
            } else if it.id != primary.id && !it.title.trim().is_empty() {
                merged_desc_parts.push(format!("- {}", it.title.trim()));
            }
            if !it.source_quote.trim().is_empty()
                && !merged_quotes.iter().any(|q| q == it.source_quote.trim())
            {
                merged_quotes.push(it.source_quote.trim().to_string());
            }
            for lbl in &it.labels {
                if !merged_labels.iter().any(|l| l.eq_ignore_ascii_case(lbl)) {
                    merged_labels.push(lbl.clone());
                }
            }
        }

        let merged_desc = merged_desc_parts.join("\n\n---\n\n");
        let merged_quote = merged_quotes.join("\n");

        {
            let conn = self.conn.lock().unwrap();
            let now = Utc::now().to_rfc3339();
            let labels_json = serde_json::to_string(&merged_labels)?;
            conn.execute(
                "UPDATE action_items
                 SET description = ?1, assignee = ?2, priority = ?3, labels_json = ?4,
                     source_quote = ?5, updated_at = ?6
                 WHERE id = ?7",
                params![
                    merged_desc,
                    best_assignee,
                    best_priority,
                    labels_json,
                    merged_quote,
                    now,
                    primary.id
                ],
            )?;
            for absorbed in items.iter().skip(1) {
                conn.execute("DELETE FROM action_items WHERE id = ?1", params![absorbed.id])?;
            }
        }

        self.list_action_items(&primary.meeting_id)
    }

    /// Atomically updates assignee, priority, status, and/or adds labels across multiple action items.
    /// Items that already have a created ticket are left unchanged to keep external tickets consistent.
    pub fn bulk_update_action_items(
        &self,
        payload: BulkUpdateActionItemsPayload,
    ) -> Result<Vec<ActionItem>> {
        if payload.ids.is_empty() {
            return self.list_action_items(&payload.meeting_id);
        }

        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();

        for id in &payload.ids {
            let existing: Option<(String, String, String, String, String)> = tx
                .query_row(
                    "SELECT assignee, priority, status, labels_json, meeting_id
                     FROM action_items WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?;

            let Some((cur_assignee, cur_priority, cur_status, cur_labels_json, mid)) = existing
            else {
                continue;
            };
            if mid != payload.meeting_id || cur_status == "ticket_created" {
                continue;
            }

            let next_assignee = payload.assignee.as_deref().unwrap_or(&cur_assignee);
            let next_priority = payload.priority.as_deref().unwrap_or(&cur_priority);
            let next_status = payload.status.as_deref().unwrap_or(&cur_status);

            let mut labels: Vec<String> =
                serde_json::from_str(&cur_labels_json).unwrap_or_default();
            if let Some(extra) = &payload.add_labels {
                for lbl in extra {
                    let trimmed = lbl.trim();
                    if !trimmed.is_empty()
                        && !labels.iter().any(|l| l.eq_ignore_ascii_case(trimmed))
                    {
                        labels.push(trimmed.to_string());
                    }
                }
            }
            let next_labels_json = serde_json::to_string(&labels)?;

            tx.execute(
                "UPDATE action_items
                 SET assignee = ?1, priority = ?2, status = ?3, labels_json = ?4, updated_at = ?5
                 WHERE id = ?6",
                params![
                    next_assignee,
                    next_priority,
                    next_status,
                    next_labels_json,
                    now,
                    id
                ],
            )?;
        }

        tx.commit()?;
        Self::list_action_items_locked(&conn, &payload.meeting_id)
    }

    /// Atomically deletes multiple action items from a meeting.
    pub fn bulk_delete_action_items(
        &self,
        meeting_id: &str,
        ids: &[String],
    ) -> Result<Vec<ActionItem>> {
        if ids.is_empty() {
            return self.list_action_items(meeting_id);
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        for id in ids {
            tx.execute(
                "DELETE FROM action_items WHERE id = ?1 AND meeting_id = ?2",
                params![id, meeting_id],
            )?;
        }
        tx.commit()?;
        Self::list_action_items_locked(&conn, meeting_id)
    }

    // =========================================================================
    // Ticket Provider Configs (GitHub, Linear, and future providers)
    // =========================================================================

    pub fn list_provider_configs(&self) -> Result<Vec<ProviderConfig>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT provider_id, enabled, config_json FROM provider_configs ORDER BY provider_id ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let provider_id: String = r.get(0)?;
                let enabled = r.get::<_, i64>(1)? != 0;
                let json_str: String = r.get(2)?;
                let mut cfg: ProviderConfig = serde_json::from_str(&json_str).unwrap_or_default();
                cfg.provider_id = provider_id;
                cfg.enabled = enabled;
                Ok(cfg)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_provider_config(&self, provider_id: &str) -> Result<ProviderConfig> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(bool, String)> = conn
            .query_row(
                "SELECT enabled, config_json FROM provider_configs WHERE provider_id = ?1",
                params![provider_id],
                |r| Ok((r.get::<_, i64>(0)? != 0, r.get(1)?)),
            )
            .optional()?;

        if let Some((enabled, json_str)) = row {
            let mut cfg: ProviderConfig = serde_json::from_str(&json_str).unwrap_or_default();
            cfg.provider_id = provider_id.to_string();
            cfg.enabled = enabled;
            return Ok(cfg);
        }

        Ok(ProviderConfig {
            provider_id: provider_id.to_string(),
            ..Default::default()
        })
    }

    pub fn save_provider_config(&self, config: &ProviderConfig) -> Result<ProviderConfig> {
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(config)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO provider_configs (provider_id, enabled, config_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                config.provider_id,
                if config.enabled { 1i64 } else { 0i64 },
                json,
                now
            ],
        )?;
        Ok(config.clone())
    }
}

fn format_duration(secs: f64) -> String {
    let total = secs.round() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{:02}:{:02}", m, s)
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

    #[test]
    fn sqlite_crud_fts5_and_speaker_merge_work() {
        let tmp = std::env::temp_dir().join(format!("branflow_test_{}.sqlite", Uuid::new_v4()));
        let db = Database::open(&tmp).expect("open db");

        let detail = db
            .create_meeting(Some("Demo arquitectura"), Some("zoom"), Some("Ingenieria"), "Tú")
            .expect("create meeting");
        assert_eq!(detail.speakers.len(), 1);
        assert!(detail.speakers[0].is_local_user);

        let spk1 = db
            .create_remote_speaker(&detail.meeting.id, "Participante 1", "#2563EB", &[0.1, 0.2], 210.0)
            .expect("create spk1");
        let spk2 = db
            .create_remote_speaker(&detail.meeting.id, "Participante 2", "#C2410C", &[0.3, 0.4], 120.0)
            .expect("create spk2");

        db.insert_transcript_segment(
            &detail.meeting.id,
            &spk1.id,
            "system",
            1000,
            5000,
            "Necesitamos migrar la cola de eventos antes del viernes.",
            0.95,
        )
        .expect("insert seg1");

        db.insert_transcript_segment(
            &detail.meeting.id,
            &spk2.id,
            "system",
            6000,
            10000,
            "Confirmado, reviso las pruebas de carga hoy.",
            0.94,
        )
        .expect("insert seg2");

        // FTS5 search matches transcript content!
        let found = db
            .list_meetings(None, Some("migrar"))
            .expect("fts5 search");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, detail.meeting.id);

        // Rename & merge speakers
        db.rename_speaker(&spk1.id, "Elena", None).expect("rename");
        db.merge_speakers(&spk2.id, &spk1.id).expect("merge");

        let after = db.get_meeting_detail(&detail.meeting.id).expect("detail");
        assert_eq!(after.speakers.len(), 2); // Tú + Elena
        assert!(after.segments.iter().all(|s| s.speaker_label == "Elena"));

        // Action items + ticket linking + provider configs
        let item = db
            .create_action_item(CreateActionItemPayload {
                meeting_id: detail.meeting.id.clone(),
                title: "Migrar cola de eventos".into(),
                description: Some("Contexto de la llamada".into()),
                assignee: Some("Elena".into()),
                priority: Some("high".into()),
                labels: Some(vec!["backend".into()]),
                source_segment_id: None,
                source_quote: Some("Necesitamos migrar la cola".into()),
            })
            .expect("create action item");
        assert_eq!(item.status, "pending");

        let linked = db
            .mark_action_item_ticket_created(
                &item.id,
                "linear",
                "team-eng",
                "ENG-42",
                "https://linear.app/acme/issue/ENG-42",
            )
            .expect("mark ticket created");
        assert_eq!(linked.status, "ticket_created");
        assert_eq!(linked.ticket_external_id.as_deref(), Some("ENG-42"));

        let cfg = ProviderConfig {
            provider_id: "github".into(),
            enabled: true,
            transport: "cli".into(),
            cli_command: "gh".into(),
            mcp_command: "github-mcp-server stdio".into(),
            default_labels: vec!["branflow".into()],
            ..Default::default()
        };
        db.save_provider_config(&cfg).expect("save provider config");
        let loaded_cfg = db.get_provider_config("github").expect("get provider config");
        assert!(loaded_cfg.enabled);
        assert_eq!(loaded_cfg.transport, "cli");
        assert_eq!(loaded_cfg.cli_command, "gh");

        // Bulk update & delete action items (leaves ticket_created immutable)
        let a2 = db
            .create_action_item(CreateActionItemPayload {
                meeting_id: detail.meeting.id.clone(),
                title: "Actualizar documentación".into(),
                description: None,
                assignee: None,
                priority: Some("low".into()),
                labels: Some(vec!["docs".into()]),
                source_segment_id: None,
                source_quote: None,
            })
            .expect("a2");
        let a3 = db
            .create_action_item(CreateActionItemPayload {
                meeting_id: detail.meeting.id.clone(),
                title: "Agregar pruebas".into(),
                description: None,
                assignee: None,
                priority: Some("medium".into()),
                labels: None,
                source_segment_id: None,
                source_quote: None,
            })
            .expect("a3");

        let updated = db
            .bulk_update_action_items(BulkUpdateActionItemsPayload {
                meeting_id: detail.meeting.id.clone(),
                ids: vec![item.id.clone(), a2.id.clone(), a3.id.clone()],
                assignee: Some("Sofía".into()),
                priority: Some("urgent".into()),
                status: Some("approved".into()),
                add_labels: Some(vec!["sprint-12".into()]),
            })
            .expect("bulk update");
        let u1 = updated.iter().find(|x| x.id == item.id).unwrap();
        let u2 = updated.iter().find(|x| x.id == a2.id).unwrap();
        let u3 = updated.iter().find(|x| x.id == a3.id).unwrap();
        assert_eq!(u1.status, "ticket_created");
        assert_eq!(u1.assignee, "Elena");
        assert_eq!(u2.status, "approved");
        assert_eq!(u2.assignee, "Sofía");
        assert_eq!(u2.priority, "urgent");
        assert_eq!(u2.labels, vec!["docs", "sprint-12"]);
        assert_eq!(u3.status, "approved");
        assert_eq!(u3.labels, vec!["sprint-12"]);

        let remaining = db
            .bulk_delete_action_items(&detail.meeting.id, &[a2.id.clone(), a3.id.clone()])
            .expect("bulk delete");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, item.id);

        // Lossless transcript cleanup snapshot: view original, restore single turn, never overwrite true original
        let segs_before = db.get_meeting_detail(&detail.meeting.id).unwrap().segments;
        assert_eq!(segs_before.len(), 2);
        let s0_id = segs_before[0].id.clone();
        let s0_orig = segs_before[0].text.clone();
        let s1_id = segs_before[1].id.clone();

        let (ed, del) = db
            .apply_transcript_cleanup(
                &detail.meeting.id,
                &[
                    crate::transcribe::cleanup::SegmentCleanupOp::Edit {
                        id: s0_id.clone(),
                        new_text: "Texto limpio v1".into(),
                    },
                    crate::transcribe::cleanup::SegmentCleanupOp::Delete {
                        id: s1_id.clone(),
                    },
                ],
            )
            .expect("cleanup v1");
        assert_eq!((ed, del), (1, 1));

        // Second cleanup must NOT overwrite original snapshot text
        db.apply_transcript_cleanup(
            &detail.meeting.id,
            &[crate::transcribe::cleanup::SegmentCleanupOp::Edit {
                id: s0_id.clone(),
                new_text: "Texto limpio v2".into(),
            }],
        )
        .expect("cleanup v2");

        let originals = db
            .get_original_transcript_segments(&detail.meeting.id)
            .expect("get originals");
        assert_eq!(originals.len(), 2);
        assert_eq!(originals[0].text, s0_orig);

        // Restore just the deleted turn while keeping the edited turn
        let after_restore_one = db
            .restore_original_segment(&detail.meeting.id, &s1_id)
            .expect("restore single segment");
        assert_eq!(after_restore_one.segments.len(), 2);
        assert_eq!(
            after_restore_one
                .segments
                .iter()
                .find(|s| s.id == s0_id)
                .unwrap()
                .text,
            "Texto limpio v2"
        );

        // Full undo restores original s0 text too
        let undone = db
            .undo_transcript_cleanup(&detail.meeting.id)
            .expect("undo all");
        assert_eq!(undone.segments.len(), 2);
        assert_eq!(
            undone.segments.iter().find(|s| s.id == s0_id).unwrap().text,
            s0_orig
        );

        let _ = std::fs::remove_file(&tmp);
    }
}
