pub mod ics;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Local, TimeZone, Utc};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::models::{AppSettings, CalendarEvent, CalendarStatus, MeetingPromptPayload};
use crate::tray;
use crate::AppState;

pub const PROMPT_WINDOW_LABEL: &str = "meeting-prompt";
const PROMPT_WIDTH: f64 = 384.0;
const PROMPT_HEIGHT: f64 = 176.0;

#[cfg(target_os = "macos")]
mod macos_ffi {
    use std::ffi::{c_char, CStr};

    extern "C" {
        fn bf_calendar_auth_status() -> i32;
        fn bf_calendar_request_access() -> i32;
        fn bf_calendar_fetch_events(start_epoch: f64, end_epoch: f64) -> *mut c_char;
        fn bf_calendar_free_string(ptr: *mut c_char);
    }

    pub fn auth_status_code() -> i32 {
        unsafe { bf_calendar_auth_status() }
    }

    pub fn request_access_code() -> i32 {
        unsafe { bf_calendar_request_access() }
    }

    pub fn fetch_raw_events_json(start_epoch: i64, end_epoch: i64) -> String {
        unsafe {
            let ptr = bf_calendar_fetch_events(start_epoch as f64, end_epoch as f64);
            if ptr.is_null() {
                return "[]".to_string();
            }
            let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            bf_calendar_free_string(ptr);
            s
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawNativeEvent {
    id: String,
    title: String,
    start_epoch: i64,
    end_epoch: i64,
    calendar_name: String,
    location: String,
    notes: String,
    url: String,
    attendees: Vec<String>,
    is_all_day: bool,
}

pub fn calendar_permission_string() -> String {
    #[cfg(target_os = "macos")]
    {
        match macos_ffi::auth_status_code() {
            0 => "not_determined".to_string(),
            1 => "authorized".to_string(),
            2 => "denied".to_string(),
            3 => "restricted".to_string(),
            4 => "write_only".to_string(),
            _ => "denied".to_string(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        "unsupported".to_string()
    }
}

pub async fn request_calendar_permission_async() -> String {
    #[cfg(target_os = "macos")]
    {
        let code = tokio::task::spawn_blocking(macos_ffi::request_access_code)
            .await
            .unwrap_or(2);
        match code {
            0 => "not_determined".to_string(),
            1 => "authorized".to_string(),
            2 => "denied".to_string(),
            3 => "restricted".to_string(),
            4 => "write_only".to_string(),
            _ => "denied".to_string(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        "unsupported".to_string()
    }
}

pub struct CalendarManager {
    cached_events: Mutex<Vec<CalendarEvent>>,
    active_prompt: Mutex<Option<MeetingPromptPayload>>,
    prompted_keys: Mutex<HashSet<String>>,
    last_sync_iso: Mutex<Option<String>>,
    last_error: Mutex<Option<String>>,
    prompt_generation: AtomicU64,
    prompt_hovered: AtomicBool,
}

impl CalendarManager {
    pub fn new() -> Self {
        Self {
            cached_events: Mutex::new(Vec::new()),
            active_prompt: Mutex::new(None),
            prompted_keys: Mutex::new(HashSet::new()),
            last_sync_iso: Mutex::new(None),
            last_error: Mutex::new(None),
            prompt_generation: AtomicU64::new(0),
            prompt_hovered: AtomicBool::new(false),
        }
    }

    pub fn cached_events(&self) -> Vec<CalendarEvent> {
        self.cached_events
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn active_prompt(&self) -> Option<MeetingPromptPayload> {
        self.active_prompt
            .lock()
            .ok()
            .and_then(|g| g.clone())
    }

    pub fn set_prompt_hovered(&self, hovered: bool) {
        self.prompt_hovered.store(hovered, Ordering::SeqCst);
    }

    pub fn next_upcoming_event(&self) -> Option<CalendarEvent> {
        let now = Utc::now().timestamp();
        let events = self.cached_events();
        events
            .into_iter()
            .filter(|ev| !ev.is_all_day && ev.end_epoch > now + 60)
            .min_by_key(|ev| ev.start_epoch)
    }

    pub fn status(&self, settings: &AppSettings) -> CalendarStatus {
        let ics_urls = parse_ics_url_list(&settings.calendar_ics_urls);
        let events = self.cached_events();
        let now = Utc::now().timestamp();
        let upcoming_count = events
            .iter()
            .filter(|ev| !ev.is_all_day && ev.end_epoch > now)
            .count();
        CalendarStatus {
            permission: calendar_permission_string(),
            enabled: settings.calendar_enabled,
            ics_feed_count: ics_urls.len(),
            upcoming_count,
            last_sync_iso: self.last_sync_iso.lock().ok().and_then(|g| g.clone()),
            last_error: self.last_error.lock().ok().and_then(|g| g.clone()),
        }
    }

    pub async fn sync_events(&self, settings: &AppSettings) -> Vec<CalendarEvent> {
        let now = Utc::now().timestamp();
        let window_start = now - 15 * 60; // include meetings started up to 15 min ago
        let window_end = now + 24 * 3600; // next 24 hours

        let mut merged: Vec<CalendarEvent> = Vec::new();
        let mut errors: Vec<String> = Vec::new();

        // 1. Native macOS EventKit (syncs Apple Calendar, Google Calendar, iCloud, Exchange accounts)
        #[cfg(target_os = "macos")]
        {
            if calendar_permission_string() == "authorized" {
                let raw_json = tokio::task::spawn_blocking(move || {
                    macos_ffi::fetch_raw_events_json(window_start, window_end)
                })
                .await
                .unwrap_or_else(|_| "[]".to_string());

                if let Ok(raw_list) = serde_json::from_str::<Vec<RawNativeEvent>>(&raw_json) {
                    for ev in raw_list {
                        let (meeting_url, platform) =
                            detect_meeting_link_and_platform(&ev.url, &ev.location, &ev.notes);
                        let start_iso = DateTime::from_timestamp(ev.start_epoch, 0)
                            .map(|d| d.to_rfc3339())
                            .unwrap_or_default();
                        let end_iso = DateTime::from_timestamp(ev.end_epoch, 0)
                            .map(|d| d.to_rfc3339())
                            .unwrap_or_default();
                        merged.push(CalendarEvent {
                            id: ev.id,
                            title: if ev.title.trim().is_empty() {
                                "Reunión sin título".to_string()
                            } else {
                                ev.title.trim().to_string()
                            },
                            start_epoch: ev.start_epoch,
                            end_epoch: ev.end_epoch,
                            start_iso,
                            end_iso,
                            calendar_name: ev.calendar_name,
                            location: ev.location,
                            meeting_url,
                            platform,
                            attendees: ev.attendees,
                            is_all_day: ev.is_all_day,
                            source: "macos_calendar".to_string(),
                        });
                    }
                }
            }
        }

        // 2. Optional ICS subscription URLs (Google Calendar secret ICS, Outlook ICS, etc.)
        for url in parse_ics_url_list(&settings.calendar_ics_urls) {
            match ics::fetch_ics_events(&url, window_start, window_end).await {
                Ok(evs) => merged.extend(evs),
                Err(e) => errors.push(e.to_string()),
            }
        }

        // Deduplicate by (normalized title + start minute) so identical events from EventKit & ICS don't double-prompt
        merged.sort_by_key(|e| e.start_epoch);
        let mut seen_sigs: HashSet<String> = HashSet::new();
        merged.retain(|e| {
            let sig = format!("{}::{}", e.title.to_lowercase().trim(), e.start_epoch / 60);
            seen_sigs.insert(sig)
        });

        if let Ok(mut guard) = self.cached_events.lock() {
            *guard = merged.clone();
        }
        if let Ok(mut guard) = self.last_sync_iso.lock() {
            *guard = Some(Utc::now().to_rfc3339());
        }
        if let Ok(mut guard) = self.last_error.lock() {
            *guard = if errors.is_empty() {
                None
            } else {
                Some(errors.join(" · "))
            };
        }

        merged
    }

    pub fn find_triggerable_event(
        &self,
        events: &[CalendarEvent],
        settings: &AppSettings,
        now_epoch: i64,
    ) -> Option<CalendarEvent> {
        if !settings.calendar_enabled {
            return None;
        }
        let lead_secs = (settings.calendar_lead_mins.clamp(0, 30) as i64) * 60;
        let prompted = self.prompted_keys.lock().ok()?;

        for ev in events {
            if ev.is_all_day {
                continue;
            }
            if settings.calendar_only_meetings
                && ev.meeting_url.is_none()
                && ev.attendees.is_empty()
            {
                continue;
            }
            // Trigger from `lead_secs` before start until up to 10 minutes after start (and before meeting ends)
            let trigger_open = ev.start_epoch - lead_secs;
            let trigger_close = (ev.start_epoch + 10 * 60).min(ev.end_epoch - 60);
            if now_epoch >= trigger_open && now_epoch <= trigger_close {
                let key = occurrence_key(ev);
                if !prompted.contains(&key) {
                    return Some(ev.clone());
                }
            }
        }
        None
    }

    pub fn mark_prompted(&self, ev: &CalendarEvent) {
        if let Ok(mut guard) = self.prompted_keys.lock() {
            guard.insert(occurrence_key(ev));
        }
    }
}

fn occurrence_key(ev: &CalendarEvent) -> String {
    format!("{}::{}", ev.id, ev.start_epoch)
}

fn parse_ics_url_list(raw: &str) -> Vec<String> {
    raw.lines()
        .map(|l| l.trim())
        .filter(|l| l.starts_with("https://") || l.starts_with("http://"))
        .map(|l| l.to_string())
        .collect()
}

/// Starts the background calendar monitor loop (runs even when the main window is hidden in the tray).
pub fn spawn_calendar_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Short initial delay so window & settings initialize cleanly
        tokio::time::sleep(Duration::from_secs(3)).await;

        let mut tick_count: u64 = 0;
        loop {
            let (settings, is_recording, has_active_prompt) = {
                let state = app.state::<AppState>();
                (
                    state.db.get_settings().unwrap_or_default(),
                    state.recorder.status().is_recording,
                    state.calendar.active_prompt().is_some(),
                )
            };

            if settings.calendar_enabled {
                // Sync fresh events every 30s (every 2nd 15s tick), or immediately on tick 0
                let events = {
                    let state = app.state::<AppState>();
                    if tick_count % 2 == 0 {
                        let evs = state.calendar.sync_events(&settings).await;
                        let _ = app.emit("calendar:events-updated", &evs);
                        tray::refresh_tray_menu(&app);
                        evs
                    } else {
                        state.calendar.cached_events()
                    }
                };

                if !is_recording && !has_active_prompt {
                    let now = Utc::now().timestamp();
                    let next_trigger = {
                        let state = app.state::<AppState>();
                        state
                            .calendar
                            .find_triggerable_event(&events, &settings, now)
                    };

                    if let Some(ev) = next_trigger {
                        let state = app.state::<AppState>();
                        state.calendar.mark_prompted(&ev);
                        let timeout = settings.calendar_prompt_timeout_secs.clamp(10, 120);
                        let _ = show_meeting_prompt(&app, ev, timeout, false);
                    }
                }
            }

            tick_count = tick_count.wrapping_add(1);
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });
}

/// Displays the lightweight floating always-on-top prompt window in the top-right corner of the primary screen.
pub fn show_meeting_prompt(
    app: &AppHandle,
    event: CalendarEvent,
    timeout_secs: u32,
    is_test: bool,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let payload = MeetingPromptPayload {
        event,
        timeout_secs,
        shown_at_epoch: Utc::now().timestamp(),
        is_test,
    };

    if let Ok(mut guard) = state.calendar.active_prompt.lock() {
        *guard = Some(payload.clone());
    }
    state.calendar.prompt_hovered.store(false, Ordering::SeqCst);
    let generation = state
        .calendar
        .prompt_generation
        .fetch_add(1, Ordering::SeqCst)
        + 1;

    let (pos_x, pos_y) = compute_top_right_position(app);

    if let Some(win) = app.get_webview_window(PROMPT_WINDOW_LABEL) {
        let _ = win.set_position(tauri::LogicalPosition::new(pos_x, pos_y));
        let _ = win.show();
        let _ = win.emit("calendar:prompt", &payload);
    } else {
        let builder = WebviewWindowBuilder::new(
            app,
            PROMPT_WINDOW_LABEL,
            WebviewUrl::App("index.html?window=meeting-prompt".into()),
        )
        .title("BranFlow")
        .inner_size(PROMPT_WIDTH, PROMPT_HEIGHT)
        .position(pos_x, pos_y)
        .decorations(false)
        .shadow(true)
        .resizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false);

        let win = builder.build().map_err(|e| e.to_string())?;
        let _ = win.show();
        let _ = win.emit("calendar:prompt", &payload);
    }

    // Backend auto-dismiss failsafe watchdog (pauses while hovered, closes window automatically if unanswered)
    let app_clone = app.clone();
    let calendar_ref: Arc<CalendarManager> = state.calendar.clone();
    let failsafe_secs = timeout_secs.saturating_add(3);
    tauri::async_runtime::spawn(async move {
        let mut elapsed: u32 = 0;
        while elapsed < failsafe_secs {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if calendar_ref.prompt_generation.load(Ordering::SeqCst) != generation {
                return;
            }
            if !calendar_ref.prompt_hovered.load(Ordering::SeqCst) {
                elapsed += 1;
            }
        }
        if calendar_ref.prompt_generation.load(Ordering::SeqCst) == generation {
            dismiss_meeting_prompt_inner(&app_clone);
        }
    });

    Ok(())
}

pub fn dismiss_meeting_prompt_inner(app: &AppHandle) {
    let state = app.state::<AppState>();
    state
        .calendar
        .prompt_generation
        .fetch_add(1, Ordering::SeqCst);
    state.calendar.prompt_hovered.store(false, Ordering::SeqCst);
    if let Ok(mut guard) = state.calendar.active_prompt.lock() {
        *guard = None;
    }
    if let Some(win) = app.get_webview_window(PROMPT_WINDOW_LABEL) {
        let _ = win.hide();
    }
}

/// Creates a new meeting pre-filled from a calendar event, starts recording immediately, and reveals BranFlow.
pub fn start_recording_calendar_event(
    app: &AppHandle,
    event: &CalendarEvent,
) -> Result<String, String> {
    dismiss_meeting_prompt_inner(app);

    let state = app.state::<AppState>();
    let settings = state.db.get_settings().unwrap_or_default();
    let is_en = settings.ui_language.eq_ignore_ascii_case("en");

    // Stop any previous recording gracefully if active
    if state.recorder.status().is_recording {
        let _ = state.recorder.stop(&state.db);
    }

    let created = state
        .db
        .create_meeting(
            Some(&event.title),
            Some(&event.platform),
            Some("General"),
            &settings.user_display_name,
        )
        .map_err(|e| e.to_string())?;

    // Pre-populate a crisp context header in raw notes if attendees or meeting URL are available
    let mut header_lines: Vec<String> = Vec::new();
    if let Some(dt) = Local.timestamp_opt(event.start_epoch, 0).single() {
        let label = if is_en { "Scheduled" } else { "Programada" };
        header_lines.push(format!("- {}: {}", label, dt.format("%H:%M")));
    }
    if !event.attendees.is_empty() {
        let label = if is_en { "Attendees" } else { "Participantes" };
        header_lines.push(format!("- {}: {}", label, event.attendees.join(", ")));
    }
    if !header_lines.is_empty() {
        let _ = state
            .db
            .update_meeting(crate::models::UpdateMeetingPayload {
                id: created.meeting.id.clone(),
                title: None,
                raw_notes: Some(format!("{}\n\n", header_lines.join("\n"))),
                enhanced_notes: None,
                platform: None,
                folder: None,
                language: None,
                project_provider: None,
                project_target_id: None,
                project_target_name: None,
                template_id: None,
            });
    }

    let rec_status = state
        .recorder
        .start(
            app.clone(),
            state.db.clone(),
            state.whisper.clone(),
            state.models_dir.clone(),
            state.recordings_dir.clone(),
            created.meeting.id.clone(),
            0,
            settings,
        )
        .map_err(|e| e.to_string())?;

    tray::show_main_window(app);
    tray::refresh_tray_menu(app);

    let _ = app.emit(
        "calendar:meeting-started",
        serde_json::json!({
            "meetingId": created.meeting.id,
            "recordingStatus": rec_status,
        }),
    );

    Ok(created.meeting.id)
}

fn compute_top_right_position(app: &AppHandle) -> (f64, f64) {
    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| app.available_monitors().ok().and_then(|mut m| m.drain(..).next()));

    if let Some(mon) = monitor {
        let scale = mon.scale_factor().max(1.0);
        let work = mon.work_area();
        let right = (work.position.x as f64 + work.size.width as f64) / scale;
        let top = (work.position.y as f64) / scale;
        let x = (right - PROMPT_WIDTH - 16.0).max(16.0);
        let y = top + 14.0;
        (x, y)
    } else {
        (980.0, 46.0)
    }
}

pub fn detect_meeting_link_and_platform(
    url: &str,
    location: &str,
    notes: &str,
) -> (Option<String>, String) {
    let combined = format!("{} {} {}", url, location, notes);
    let mut found_url: Option<String> = None;
    let mut platform = "other".to_string();

    for token in combined.split_whitespace() {
        let cleaned = token
            .trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | '.' | ';'));
        if !(cleaned.starts_with("https://") || cleaned.starts_with("http://")) {
            continue;
        }
        let lower = cleaned.to_lowercase();
        if lower.contains("meet.google.com/") {
            return (Some(cleaned.to_string()), "google_meet".to_string());
        }
        if lower.contains("zoom.us/j/")
            || lower.contains("zoom.us/my/")
            || lower.contains("zoom.us/w/")
            || lower.contains(".zoom.us/")
        {
            return (Some(cleaned.to_string()), "zoom".to_string());
        }
        if lower.contains("teams.microsoft.com/l/meetup-join")
            || lower.contains("teams.live.com/meet")
        {
            return (Some(cleaned.to_string()), "teams".to_string());
        }
        if lower.contains("app.slack.com/huddle") || lower.contains("slack.com/call") {
            return (Some(cleaned.to_string()), "slack".to_string());
        }
        if found_url.is_none()
            && (lower.contains("webex.com/")
                || lower.contains("whereby.com/")
                || lower.contains("around.co/")
                || lower.contains("cal.com/")
                || lower.contains("meet.jit.si/"))
        {
            found_url = Some(cleaned.to_string());
        }
    }

    // Fallback keyword match in location/title when no explicit URL is present
    let lower_loc = location.to_lowercase();
    if lower_loc.contains("google meet") {
        platform = "google_meet".to_string();
    } else if lower_loc.contains("zoom") {
        platform = "zoom".to_string();
    } else if lower_loc.contains("teams") {
        platform = "teams".to_string();
    } else if lower_loc.contains("slack") {
        platform = "slack".to_string();
    }

    (found_url, platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_platforms_and_urls_accurately() {
        let (u, p) = detect_meeting_link_and_platform(
            "",
            "https://us02web.zoom.us/j/1234567890",
            "Join call",
        );
        assert_eq!(p, "zoom");
        assert_eq!(u.as_deref(), Some("https://us02web.zoom.us/j/1234567890"));

        let (u2, p2) = detect_meeting_link_and_platform(
            "",
            "Online",
            "Enlace: (https://meet.google.com/xyz-abcd-efg).",
        );
        assert_eq!(p2, "google_meet");
        assert_eq!(u2.as_deref(), Some("https://meet.google.com/xyz-abcd-efg"));
    }

    #[test]
    fn trigger_window_respects_lead_time_and_deduplicates() {
        let mgr = CalendarManager::new();
        let settings = AppSettings::default(); // lead_mins = 2
        let now = 1_800_000_000i64;
        let ev = CalendarEvent {
            id: "ev-1".to_string(),
            title: "Standup".to_string(),
            start_epoch: now + 90, // starts in 1.5 min -> inside 2-min lead window
            end_epoch: now + 1890,
            start_iso: String::new(),
            end_iso: String::new(),
            calendar_name: "Work".to_string(),
            location: String::new(),
            meeting_url: None,
            platform: "other".to_string(),
            attendees: vec![],
            is_all_day: false,
            source: "macos_calendar".to_string(),
        };

        let hit = mgr.find_triggerable_event(&[ev.clone()], &settings, now);
        assert!(hit.is_some());

        mgr.mark_prompted(&ev);
        let second = mgr.find_triggerable_event(&[ev], &settings, now);
        assert!(second.is_none());
    }
}
