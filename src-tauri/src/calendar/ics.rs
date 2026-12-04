use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};

use crate::models::CalendarEvent;

use super::detect_meeting_link_and_platform;

#[derive(Debug, Default)]
struct RawVEvent {
    uid: String,
    summary: String,
    location: String,
    description: String,
    url: String,
    status: String,
    dtstart_raw: String,
    dtstart_is_date: bool,
    dtend_raw: String,
    rrule: Option<String>,
    attendees: Vec<String>,
}

/// Fetches and parses events from an ICS URL that overlap `[window_start, window_end]`.
pub async fn fetch_ics_events(
    url: &str,
    window_start: i64,
    window_end: i64,
) -> anyhow::Result<Vec<CalendarEvent>> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        anyhow::bail!("URL de calendario ICS inválida: {}", trimmed);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let resp = client.get(trimmed).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("Error HTTP {} al leer calendario ICS", resp.status());
    }
    let body = resp.text().await?;
    Ok(parse_ics_events(&body, window_start, window_end))
}

pub fn parse_ics_events(ics_text: &str, window_start: i64, window_end: i64) -> Vec<CalendarEvent> {
    let unfolded = unfold_ics_lines(ics_text);
    let mut cal_name = "Calendario ICS".to_string();
    let mut in_event = false;
    let mut current = RawVEvent::default();
    let mut out = Vec::new();

    for line in unfolded {
        if !in_event {
            if let Some(rest) = line.strip_prefix("X-WR-CALNAME:") {
                let n = unescape_ics_text(rest).trim().to_string();
                if !n.is_empty() {
                    cal_name = n;
                }
            } else if line.trim() == "BEGIN:VEVENT" {
                in_event = true;
                current = RawVEvent::default();
            }
            continue;
        }

        if line.trim() == "END:VEVENT" {
            in_event = false;
            expand_vevent(&current, &cal_name, window_start, window_end, &mut out);
            continue;
        }

        let Some((key_part, val_part)) = line.split_once(':') else {
            continue;
        };
        let key_upper = key_part.to_uppercase();
        let prop_name = key_upper.split(';').next().unwrap_or("");

        match prop_name {
            "UID" => current.uid = val_part.trim().to_string(),
            "SUMMARY" => current.summary = unescape_ics_text(val_part),
            "LOCATION" => current.location = unescape_ics_text(val_part),
            "DESCRIPTION" => current.description = unescape_ics_text(val_part),
            "URL" => current.url = val_part.trim().to_string(),
            "STATUS" => current.status = val_part.trim().to_uppercase(),
            "RRULE" => current.rrule = Some(val_part.trim().to_string()),
            "DTSTART" => {
                current.dtstart_is_date = key_upper.contains("VALUE=DATE");
                current.dtstart_raw = val_part.trim().to_string();
            }
            "DTEND" => {
                current.dtend_raw = val_part.trim().to_string();
            }
            "ATTENDEE" => {
                if current.attendees.len() < 12 {
                    if let Some(cn) = extract_cn_param(key_part) {
                        current.attendees.push(cn);
                    } else {
                        let clean = val_part
                            .trim()
                            .trim_start_matches("mailto:")
                            .trim_start_matches("MAILTO:")
                            .to_string();
                        if !clean.is_empty() {
                            current.attendees.push(clean);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    out
}

fn expand_vevent(
    ev: &RawVEvent,
    cal_name: &str,
    window_start: i64,
    window_end: i64,
    out: &mut Vec<CalendarEvent>,
) {
    if ev.status == "CANCELLED" || ev.dtstart_raw.is_empty() {
        return;
    }

    let is_all_day = ev.dtstart_is_date || ev.dtstart_raw.len() == 8;
    let Some(start_dt) = parse_ics_timestamp(&ev.dtstart_raw) else {
        return;
    };
    let end_dt = parse_ics_timestamp(&ev.dtend_raw)
        .filter(|e| *e > start_dt)
        .unwrap_or_else(|| start_dt + Duration::minutes(if is_all_day { 1440 } else { 30 }));
    let duration = end_dt - start_dt;

    let occurrences = if let Some(rrule) = ev.rrule.as_deref() {
        expand_rrule(start_dt, duration, rrule, window_start, window_end)
    } else {
        vec![start_dt]
    };

    let (meeting_url, platform) =
        detect_meeting_link_and_platform(&ev.url, &ev.location, &ev.description);

    for occ_start in occurrences {
        let occ_end = occ_start + duration;
        let s_ep = occ_start.timestamp();
        let e_ep = occ_end.timestamp();
        if e_ep < window_start || s_ep > window_end {
            continue;
        }
        let title = if ev.summary.trim().is_empty() {
            "Reunión sin título".to_string()
        } else {
            ev.summary.trim().to_string()
        };
        let id = if ev.uid.is_empty() {
            format!("ics::{}::{}", title, s_ep)
        } else {
            format!("ics::{}", ev.uid)
        };
        out.push(CalendarEvent {
            id,
            title,
            start_epoch: s_ep,
            end_epoch: e_ep,
            start_iso: occ_start.to_rfc3339(),
            end_iso: occ_end.to_rfc3339(),
            calendar_name: cal_name.to_string(),
            location: ev.location.clone(),
            meeting_url: meeting_url.clone(),
            platform: platform.clone(),
            attendees: ev.attendees.clone(),
            is_all_day,
            source: "ics".to_string(),
        });
    }
}

fn expand_rrule(
    start_dt: DateTime<Utc>,
    duration: Duration,
    rrule: &str,
    window_start: i64,
    window_end: i64,
) -> Vec<DateTime<Utc>> {
    let mut freq = "";
    let mut interval: i64 = 1;
    let mut count: Option<usize> = None;
    let mut until: Option<DateTime<Utc>> = None;
    let mut byday: Vec<Weekday> = Vec::new();

    for part in rrule.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            match k.to_uppercase().as_str() {
                "FREQ" => freq = v,
                "INTERVAL" => {
                    if let Ok(n) = v.parse::<i64>() {
                        interval = n.max(1);
                    }
                }
                "COUNT" => {
                    count = v.parse::<usize>().ok();
                }
                "UNTIL" => {
                    until = parse_ics_timestamp(v);
                }
                "BYDAY" => {
                    for token in v.split(',') {
                        let code = token.trim().chars().rev().take(2).collect::<String>();
                        let rev: String = code.chars().rev().collect();
                        let wd = match rev.to_uppercase().as_str() {
                            "MO" => Some(Weekday::Mon),
                            "TU" => Some(Weekday::Tue),
                            "WE" => Some(Weekday::Wed),
                            "TH" => Some(Weekday::Thu),
                            "FR" => Some(Weekday::Fri),
                            "SA" => Some(Weekday::Sat),
                            "SU" => Some(Weekday::Sun),
                            _ => None,
                        };
                        if let Some(w) = wd {
                            byday.push(w);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let mut results = Vec::new();
    let max_limit = count.unwrap_or(500).min(1500);
    let effective_end = until
        .map(|u| u.timestamp().min(window_end))
        .unwrap_or(window_end);

    if start_dt.timestamp() > effective_end {
        return results;
    }

    match freq.to_uppercase().as_str() {
        "DAILY" => {
            // Fast-forward near window_start when no COUNT is specified
            let mut cursor = start_dt;
            let mut produced = 0usize;
            if count.is_none() && cursor.timestamp() < window_start - duration.num_seconds() {
                let diff_days = (window_start - duration.num_seconds() - cursor.timestamp())
                    / (86400 * interval);
                if diff_days > 1 {
                    cursor += Duration::days((diff_days - 1) * interval);
                }
            }
            while cursor.timestamp() <= effective_end && produced < max_limit {
                if (cursor + duration).timestamp() >= window_start {
                    results.push(cursor);
                }
                cursor += Duration::days(interval);
                produced += 1;
            }
        }
        "WEEKLY" => {
            let days = if byday.is_empty() {
                vec![start_dt.with_timezone(&Local).weekday()]
            } else {
                byday
            };
            // Scan day-by-day only within the window (or from start if COUNT set)
            let scan_start_epoch = if count.is_some() {
                start_dt.timestamp()
            } else {
                start_dt
                    .timestamp()
                    .max(window_start - duration.num_seconds() - 86400)
            };
            let start_local = start_dt.with_timezone(&Local);
            let start_week_day = start_local.date_naive().num_days_from_ce();

            let mut day_offset = ((scan_start_epoch - start_dt.timestamp()) / 86400).max(0);
            let mut produced = 0usize;
            for _ in 0..4000 {
                let candidate = start_dt + Duration::days(day_offset);
                if candidate.timestamp() > effective_end || produced >= max_limit {
                    break;
                }
                let cand_local = candidate.with_timezone(&Local);
                let weeks_since = (cand_local.date_naive().num_days_from_ce() - start_week_day) / 7;
                if weeks_since >= 0
                    && weeks_since % (interval as i32) == 0
                    && days.contains(&cand_local.weekday())
                {
                    produced += 1;
                    if (candidate + duration).timestamp() >= window_start {
                        results.push(candidate);
                    }
                }
                day_offset += 1;
            }
        }
        _ => {
            if (start_dt + duration).timestamp() >= window_start
                && start_dt.timestamp() <= effective_end
            {
                results.push(start_dt);
            }
        }
    }

    results
}

fn unfold_ics_lines(input: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in input.replace("\r\n", "\n").split('\n') {
        if let Some(cont) = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t')) {
            if let Some(last) = lines.last_mut() {
                last.push_str(cont);
            }
        } else if !raw.is_empty() {
            lines.push(raw.to_string());
        }
    }
    lines
}

fn parse_ics_timestamp(raw: &str) -> Option<DateTime<Utc>> {
    let s = raw.trim();
    if s.ends_with('Z') && s.len() == 16 {
        let naive = NaiveDateTime::parse_from_str(&s[..15], "%Y%m%dT%H%M%S").ok()?;
        return Some(Utc.from_utc_datetime(&naive));
    }
    if s.len() == 15 && s.as_bytes().get(8) == Some(&b'T') {
        let naive = NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").ok()?;
        return Local
            .from_local_datetime(&naive)
            .earliest()
            .map(|d| d.with_timezone(&Utc));
    }
    if s.len() == 8 {
        let date = NaiveDate::parse_from_str(s, "%Y%m%d").ok()?;
        let naive = date.and_hms_opt(0, 0, 0)?;
        return Local
            .from_local_datetime(&naive)
            .earliest()
            .map(|d| d.with_timezone(&Utc));
    }
    None
}

fn extract_cn_param(key_part: &str) -> Option<String> {
    for param in key_part.split(';').skip(1) {
        if let Some((k, v)) = param.split_once('=') {
            if k.eq_ignore_ascii_case("CN") {
                let cleaned = v.trim().trim_matches('"').trim().to_string();
                if !cleaned.is_empty() {
                    return Some(cleaned);
                }
            }
        }
    }
    None
}

fn unescape_ics_text(raw: &str) -> String {
    raw.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ics_event_with_google_meet_link_and_attendees() {
        let sample = "\
BEGIN:VCALENDAR
X-WR-CALNAME:Trabajo
BEGIN:VEVENT
UID:abc-123@google.com
DTSTART:20261204T210000Z
DTEND:20261204T213000Z
SUMMARY:Sync semanal de producto
LOCATION:https://meet.google.com/abc-defg-hij
ATTENDEE;CN=\"Sofía Pérez\":mailto:sofia@example.com
ATTENDEE;CN=Mateo:mailto:mateo@example.com
END:VEVENT
END:VCALENDAR";

        let start = DateTime::parse_from_rfc3339("2026-12-04T20:00:00Z")
            .unwrap()
            .timestamp();
        let end = DateTime::parse_from_rfc3339("2026-12-04T23:00:00Z")
            .unwrap()
            .timestamp();

        let events = parse_ics_events(sample, start, end);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Sync semanal de producto");
        assert_eq!(events[0].platform, "google_meet");
        assert_eq!(
            events[0].meeting_url.as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );
        assert_eq!(events[0].attendees, vec!["Sofía Pérez", "Mateo"]);
    }
}
