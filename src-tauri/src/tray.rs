use std::sync::atomic::Ordering;

use chrono::{Local, TimeZone};
use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

use crate::models::CalendarEvent;
use crate::AppState;

pub const TRAY_ID: &str = "branflow-tray";
const ITEM_OPEN: &str = "tray_open";
const ITEM_NEW_NOTE: &str = "tray_new_note";
const ITEM_TOGGLE_RECORD: &str = "tray_toggle_record";
const ITEM_TOGGLE_MIC_MUTE: &str = "tray_toggle_mic_mute";
const ITEM_NEXT_MEETING: &str = "tray_next_meeting";
const ITEM_CHECK_UPDATES: &str = "tray_check_updates";
const ITEM_QUIT: &str = "tray_quit";

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

pub fn build_tray_menu(
    app: &AppHandle,
    is_en: bool,
    is_recording: bool,
    mic_muted: bool,
    next_event: Option<&CalendarEvent>,
) -> tauri::Result<Menu<tauri::Wry>> {
    let open_label = if is_en {
        "Open BranFlow"
    } else {
        "Abrir BranFlow"
    };
    let new_note_label = if is_en { "New Note" } else { "Nueva nota" };
    let record_label = if is_recording {
        if is_en {
            "Stop Recording"
        } else {
            "Detener grabación"
        }
    } else if is_en {
        "Start Quick Recording"
    } else {
        "Iniciar grabación rápida"
    };
    let check_updates_label = if is_en {
        "Check for Updates…"
    } else {
        "Buscar actualizaciones…"
    };
    let quit_label = if is_en {
        "Quit BranFlow"
    } else {
        "Salir de BranFlow"
    };

    let open_item = MenuItemBuilder::with_id(ITEM_OPEN, open_label).build(app)?;
    let new_note_item = MenuItemBuilder::with_id(ITEM_NEW_NOTE, new_note_label).build(app)?;
    let record_item = MenuItemBuilder::with_id(ITEM_TOGGLE_RECORD, record_label).build(app)?;
    let check_updates_item =
        MenuItemBuilder::with_id(ITEM_CHECK_UPDATES, check_updates_label).build(app)?;
    let quit_item = MenuItemBuilder::with_id(ITEM_QUIT, quit_label).build(app)?;

    let mut builder = MenuBuilder::new(app)
        .item(&open_item)
        .item(&new_note_item)
        .item(&record_item);

    if is_recording {
        let mic_label = if mic_muted {
            if is_en {
                "Unmute My Microphone"
            } else {
                "Activar mi micrófono"
            }
        } else if is_en {
            "Mute My Microphone (Keep Call Audio)"
        } else {
            "Silenciar mi micrófono (seguir grabando llamada)"
        };
        let mic_item = MenuItemBuilder::with_id(ITEM_TOGGLE_MIC_MUTE, mic_label).build(app)?;
        builder = builder.item(&mic_item);
    }

    if let Some(ev) = next_event {
        let time_str = Local
            .timestamp_opt(ev.start_epoch, 0)
            .single()
            .map(|dt| dt.format("%H:%M").to_string())
            .unwrap_or_default();
        let short_title = truncate_chars(&ev.title, 34);
        let label = if is_en {
            format!("Record: {} ({})", short_title, time_str)
        } else {
            format!("Grabar: {} ({})", short_title, time_str)
        };
        let next_item = MenuItemBuilder::with_id(ITEM_NEXT_MEETING, label).build(app)?;
        builder = builder.separator().item(&next_item);
    }

    builder
        .separator()
        .item(&check_updates_item)
        .item(&quit_item)
        .build()
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let settings = state.db.get_settings().unwrap_or_default();
    let is_en = settings.ui_language.eq_ignore_ascii_case("en");
    let rec_status = state.recorder.status();
    let menu = build_tray_menu(
        app,
        is_en,
        rec_status.is_recording,
        rec_status.mic_muted,
        None,
    )?;

    let icon = Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("BranFlow")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                ITEM_OPEN => {
                    show_main_window(app);
                }
                ITEM_NEW_NOTE => {
                    show_main_window(app);
                    let _ = app.emit("tray:new-note", ());
                }
                ITEM_TOGGLE_RECORD => {
                    show_main_window(app);
                    let _ = app.emit("tray:toggle-record", ());
                }
                ITEM_TOGGLE_MIC_MUTE => {
                    let st = app.state::<AppState>();
                    if let Ok(updated) = st.recorder.toggle_mic_mute() {
                        refresh_tray_menu(app);
                        let _ = app.emit("recording:status-changed", &updated);
                    }
                }
                ITEM_NEXT_MEETING => {
                    let next_ev = {
                        let st = app.state::<AppState>();
                        st.calendar.next_upcoming_event()
                    };
                    if let Some(ev) = next_ev {
                        let _ = crate::calendar::start_recording_calendar_event(app, &ev);
                    } else {
                        show_main_window(app);
                    }
                }
                ITEM_CHECK_UPDATES => {
                    show_main_window(app);
                    let _ = app.emit("tray:check-updates", ());
                }
                ITEM_QUIT => {
                    let state = app.state::<AppState>();
                    state.should_quit.store(true, Ordering::SeqCst);
                    if state.recorder.status().is_recording {
                        let _ = state.recorder.stop(&state.db);
                    }
                    state.whisper.unload();
                    app.exit(0);
                }
                _ => {}
            }
        });

    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon);

    let _tray = builder.build(app)?;
    Ok(())
}

pub fn refresh_tray_menu(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let state = app.state::<AppState>();
    let settings = state.db.get_settings().unwrap_or_default();
    let is_en = settings.ui_language.eq_ignore_ascii_case("en");
    let rec_status = state.recorder.status();
    let is_recording = rec_status.is_recording;
    let mic_muted = rec_status.mic_muted;
    let next_event = state.calendar.next_upcoming_event();

    if let Ok(menu) = build_tray_menu(app, is_en, is_recording, mic_muted, next_event.as_ref()) {
        let _ = tray.set_menu(Some(menu));
    }
    let tooltip = if is_recording {
        if mic_muted {
            if is_en {
                "BranFlow — Recording (Mic muted)"
            } else {
                "BranFlow — Grabando (Mic silenciado)"
            }
        } else if is_en {
            "BranFlow — Recording"
        } else {
            "BranFlow — Grabando"
        }
    } else {
        "BranFlow"
    };
    let _ = tray.set_tooltip(Some(tooltip));
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
