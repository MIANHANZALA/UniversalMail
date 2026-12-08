use crate::db::{AccountFull, CalendarAttendee, CalendarEventInput, CalendarEventItem, VaultDb};
use crate::oauth::{refresh_oauth_token, refresh_outlook_calendar_token};
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEventPayload {
    pub account_id: String,
    pub title: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: Option<bool>,
    pub attendees: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarAccountSyncStatus {
    pub account_id: String,
    pub email: String,
    pub provider: String,
    pub ok: bool,
    pub synced_count: usize,
    pub needs_reconnect: bool,
    pub error: Option<String>,
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("UniversalMail/1.0")
        .build()
        .map_err(|e| e.to_string())
}

fn ms_to_rfc3339(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(Utc::now)
        .to_rfc3339()
}

fn ms_to_date_str(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(Utc::now)
        .format("%Y-%m-%d")
        .to_string()
}

fn parse_iso_or_date_ms(s: &str, is_end_all_day: bool) -> Option<i64> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.timestamp_millis());
    }
    // Microsoft Graph sometimes omits timezone suffix (UTC by default when Prefer: outlook.timezone="UTC")
    if let Ok(ndt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f") {
        return Some(Utc.from_utc_datetime(&ndt).timestamp_millis());
    }
    if let Ok(nd) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        let mut dt = Utc.from_utc_datetime(&nd.and_hms_opt(0, 0, 0)?);
        if is_end_all_day {
            dt -= chrono::Duration::milliseconds(1);
        }
        return Some(dt.timestamp_millis());
    }
    None
}

fn ensure_google_token(vault: &VaultDb, acc: &AccountFull) -> Result<String, String> {
    let mut creds = acc.credentials.clone();
    let now = Utc::now().timestamp_millis();
    let expires_at = creds.get("expiresAt").and_then(|v| v.as_i64()).unwrap_or(0);
    if creds.get("accessToken").and_then(|v| v.as_str()).is_none() || now + 60_000 >= expires_at {
        creds = refresh_oauth_token("google", &creds)?;
        vault.update_account_credentials(&acc.summary.id, &creds)?;
    }
    creds
        .get("accessToken")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "CALENDAR_SCOPE_REQUIRED: Missing Google access token".to_string())
}

fn ensure_outlook_calendar_token(vault: &VaultDb, acc: &AccountFull) -> Result<String, String> {
    let mut creds = acc.credentials.clone();
    let now = Utc::now().timestamp_millis();
    let expires_at = creds
        .get("calendarExpiresAt")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let has_token = creds
        .get("calendarAccessToken")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    if !has_token || now + 60_000 >= expires_at {
        creds = refresh_outlook_calendar_token(&creds)?;
        vault.update_account_credentials(&acc.summary.id, &creds)?;
    }
    creds
        .get("calendarAccessToken")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "CALENDAR_SCOPE_REQUIRED: Click Enable Calendar for Outlook".to_string())
}

fn zoho_caldav_base(acc: &AccountFull) -> String {
    let host = acc.summary.imap_host.to_lowercase();
    let tld = if host.contains(".eu") {
        "eu"
    } else if host.contains(".in") {
        "in"
    } else if host.contains(".com.au") {
        "com.au"
    } else {
        "com"
    };
    let encoded_email = url::form_urlencoded::byte_serialize(acc.summary.email.as_bytes()).collect::<String>();
    format!("https://calendar.zoho.{tld}/caldav/{encoded_email}/events/")
}

fn sync_google_calendar(
    vault: &VaultDb,
    acc: &AccountFull,
    start_ms: i64,
    end_ms: i64,
) -> Result<usize, String> {
    let token = ensure_google_token(vault, acc)?;
    let client = http_client()?;
    let mut url = url::Url::parse("https://www.googleapis.com/calendar/v3/calendars/primary/events")
        .map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("timeMin", &ms_to_rfc3339(start_ms))
        .append_pair("timeMax", &ms_to_rfc3339(end_ms))
        .append_pair("singleEvents", "true")
        .append_pair("orderBy", "startTime")
        .append_pair("maxResults", "250");

    let res = client
        .get(url)
        .bearer_auth(&token)
        .send()
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let body: serde_json::Value = res.json().unwrap_or_default();
    if !status.is_success() {
        let reason = body["error"]["errors"][0]["reason"].as_str().unwrap_or("");
        let msg = body["error"]["message"]
            .as_str()
            .unwrap_or("Google Calendar sync failed");
        if status.as_u16() == 401
            || reason == "insufficientPermissions"
            || msg.to_lowercase().contains("insufficient")
        {
            return Err("CALENDAR_SCOPE_REQUIRED: Click Enable Calendar to grant Google Calendar access".to_string());
        }
        if reason == "accessNotConfigured" || msg.to_lowercase().contains("has not been used") {
            return Err("Enable Google Calendar API in Google Cloud Console (Library -> Google Calendar API)".to_string());
        }
        return Err(msg.to_string());
    }

    let items = body["items"].as_array().cloned().unwrap_or_default();
    let mut parsed = Vec::with_capacity(items.len());
    for item in items {
        let Some(remote_id) = item["id"].as_str() else {
            continue;
        };
        let status_str = item["status"].as_str().unwrap_or("confirmed").to_string();
        if status_str == "cancelled" {
            continue;
        }
        let all_day = item["start"]["date"].is_string() && item["start"]["dateTime"].is_null();
        let start_raw = item["start"]["dateTime"]
            .as_str()
            .or_else(|| item["start"]["date"].as_str())
            .unwrap_or("");
        let end_raw = item["end"]["dateTime"]
            .as_str()
            .or_else(|| item["end"]["date"].as_str())
            .unwrap_or(start_raw);
        let Some(s_ms) = parse_iso_or_date_ms(start_raw, false) else {
            continue;
        };
        let e_ms = parse_iso_or_date_ms(end_raw, all_day).unwrap_or(s_ms + 3_600_000);

        let mut attendees = Vec::new();
        let mut my_response = "accepted".to_string();
        if let Some(arr) = item["attendees"].as_array() {
            for a in arr {
                let em = a["email"].as_str().unwrap_or("").to_string();
                let nm = a["displayName"].as_str().unwrap_or(&em).to_string();
                let st = a["responseStatus"].as_str().unwrap_or("needsAction").to_string();
                if a["self"].as_bool().unwrap_or(false)
                    || em.eq_ignore_ascii_case(&acc.summary.email)
                {
                    my_response = st.clone();
                }
                if !em.is_empty() {
                    attendees.push(CalendarAttendee {
                        email: em,
                        name: nm,
                        status: st,
                    });
                }
            }
        }

        let meeting_url = item["hangoutLink"]
            .as_str()
            .or_else(|| {
                item["conferenceData"]["entryPoints"]
                    .as_array()
                    .and_then(|eps| {
                        eps.iter()
                            .find(|ep| ep["entryPointType"].as_str() == Some("video"))
                            .and_then(|ep| ep["uri"].as_str())
                    })
            })
            .unwrap_or("")
            .to_string();

        parsed.push(CalendarEventInput {
            id: None,
            remote_id: remote_id.to_string(),
            calendar_id: "primary".to_string(),
            title: item["summary"].as_str().unwrap_or("(No title)").to_string(),
            description: item["description"].as_str().unwrap_or("").to_string(),
            location: item["location"].as_str().unwrap_or("").to_string(),
            start_ms: s_ms,
            end_ms: e_ms.max(s_ms + 60_000),
            all_day,
            status: status_str,
            response_status: my_response,
            attendees,
            meeting_url,
            etag: item["etag"].as_str().unwrap_or("").to_string(),
            raw_href: item["htmlLink"].as_str().unwrap_or("").to_string(),
            is_demo: false,
        });
    }

    vault.upsert_calendar_events_batch(&acc.summary.id, parsed, Some((start_ms, end_ms)))
}

fn sync_outlook_calendar(
    vault: &VaultDb,
    acc: &AccountFull,
    start_ms: i64,
    end_ms: i64,
) -> Result<usize, String> {
    let token = ensure_outlook_calendar_token(vault, acc)?;
    let client = http_client()?;
    let mut url = url::Url::parse("https://graph.microsoft.com/v1.0/me/calendarView")
        .map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("startDateTime", &ms_to_rfc3339(start_ms))
        .append_pair("endDateTime", &ms_to_rfc3339(end_ms))
        .append_pair("$top", "250")
        .append_pair("$orderby", "start/dateTime");

    let res = client
        .get(url)
        .bearer_auth(&token)
        .header("Prefer", "outlook.timezone=\"UTC\"")
        .send()
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let body: serde_json::Value = res.json().unwrap_or_default();
    if !status.is_success() {
        let msg = body["error"]["message"]
            .as_str()
            .unwrap_or("Outlook Calendar sync failed");
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(format!("CALENDAR_SCOPE_REQUIRED: {msg}"));
        }
        return Err(msg.to_string());
    }

    let items = body["value"].as_array().cloned().unwrap_or_default();
    let mut parsed = Vec::with_capacity(items.len());
    for item in items {
        let Some(remote_id) = item["id"].as_str() else {
            continue;
        };
        if item["isCancelled"].as_bool().unwrap_or(false) {
            continue;
        }
        let all_day = item["isAllDay"].as_bool().unwrap_or(false);
        let s_raw = item["start"]["dateTime"].as_str().unwrap_or("");
        let e_raw = item["end"]["dateTime"].as_str().unwrap_or(s_raw);
        let Some(s_ms) = parse_iso_or_date_ms(s_raw, false) else {
            continue;
        };
        let e_ms = parse_iso_or_date_ms(e_raw, all_day).unwrap_or(s_ms + 3_600_000);

        let mut attendees = Vec::new();
        if let Some(arr) = item["attendees"].as_array() {
            for a in arr {
                let em = a["emailAddress"]["address"].as_str().unwrap_or("").to_string();
                let nm = a["emailAddress"]["name"].as_str().unwrap_or(&em).to_string();
                let st = match a["status"]["response"].as_str().unwrap_or("none") {
                    "accepted" | "organizer" => "accepted",
                    "tentativelyAccepted" => "tentative",
                    "declined" => "declined",
                    _ => "needsAction",
                }
                .to_string();
                if !em.is_empty() {
                    attendees.push(CalendarAttendee {
                        email: em,
                        name: nm,
                        status: st,
                    });
                }
            }
        }
        let my_resp = match item["responseStatus"]["response"].as_str().unwrap_or("accepted") {
            "accepted" | "organizer" | "none" => "accepted",
            "tentativelyAccepted" => "tentative",
            "declined" => "declined",
            _ => "needsAction",
        }
        .to_string();

        let meeting_url = item["onlineMeeting"]["joinUrl"]
            .as_str()
            .or_else(|| item["onlineMeetingUrl"].as_str())
            .unwrap_or("")
            .to_string();

        parsed.push(CalendarEventInput {
            id: None,
            remote_id: remote_id.to_string(),
            calendar_id: "primary".to_string(),
            title: item["subject"].as_str().unwrap_or("(No title)").to_string(),
            description: item["bodyPreview"].as_str().unwrap_or("").to_string(),
            location: item["location"]["displayName"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            start_ms: s_ms,
            end_ms: e_ms.max(s_ms + 60_000),
            all_day,
            status: "confirmed".to_string(),
            response_status: my_resp,
            attendees,
            meeting_url,
            etag: item["changeKey"].as_str().unwrap_or("").to_string(),
            raw_href: item["webLink"].as_str().unwrap_or("").to_string(),
            is_demo: false,
        });
    }

    vault.upsert_calendar_events_batch(&acc.summary.id, parsed, Some((start_ms, end_ms)))
}

fn parse_ics_dt(raw: &str, is_end_all_day: bool) -> Option<(i64, bool)> {
    let val = raw.trim();
    if val.len() == 8 && val.chars().all(|c| c.is_ascii_digit()) {
        let nd = NaiveDate::parse_from_str(val, "%Y%m%d").ok()?;
        let mut dt = Utc.from_utc_datetime(&nd.and_hms_opt(0, 0, 0)?);
        if is_end_all_day {
            dt -= chrono::Duration::milliseconds(1);
        }
        return Some((dt.timestamp_millis(), true));
    }
    if val.ends_with('Z') {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(val.trim_end_matches('Z'), "%Y%m%dT%H%M%S") {
            return Some((Utc.from_utc_datetime(&ndt).timestamp_millis(), false));
        }
    }
    if let Ok(ndt) = NaiveDateTime::parse_from_str(val, "%Y%m%dT%H%M%S") {
        return Some((Utc.from_utc_datetime(&ndt).timestamp_millis(), false));
    }
    None
}

fn unescape_ics(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\N", "\n")
        .replace("\\,", ",")
        .replace("\\;", ";")
        .replace("\\\\", "\\")
}

fn escape_ics(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

pub fn parse_ics_events(ics_text: &str, href_hint: &str) -> Vec<CalendarEventInput> {
    // Unfold RFC 5545 folded lines (CRLF + space/tab)
    let normalized = ics_text.replace("\r\n", "\n").replace('\r', "\n");
    let mut unfolded: Vec<String> = Vec::new();
    for line in normalized.lines() {
        if (line.starts_with(' ') || line.starts_with('\t')) && !unfolded.is_empty() {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            unfolded.push(line.to_string());
        }
    }

    let mut events = Vec::new();
    let mut in_event = false;
    let mut uid = String::new();
    let mut title = String::new();
    let mut desc = String::new();
    let mut loc = String::new();
    let mut start_ms: Option<i64> = None;
    let mut end_ms: Option<i64> = None;
    let mut all_day = false;
    let mut status = "confirmed".to_string();
    let mut url_str = String::new();
    let mut attendees: Vec<CalendarAttendee> = Vec::new();

    for line in unfolded {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            uid.clear();
            title.clear();
            desc.clear();
            loc.clear();
            start_ms = None;
            end_ms = None;
            all_day = false;
            status = "confirmed".to_string();
            url_str.clear();
            attendees.clear();
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") && in_event {
            in_event = false;
            if let Some(s_ms) = start_ms {
                let e_ms = end_ms.unwrap_or_else(|| {
                    if all_day {
                        s_ms + 86_399_000
                    } else {
                        s_ms + 3_600_000
                    }
                });
                events.push(CalendarEventInput {
                    id: None,
                    remote_id: if uid.is_empty() {
                        format!("ics-{}", Uuid::new_v4())
                    } else {
                        uid.clone()
                    },
                    calendar_id: "primary".to_string(),
                    title: if title.is_empty() {
                        "(No title)".to_string()
                    } else {
                        title.clone()
                    },
                    description: desc.clone(),
                    location: loc.clone(),
                    start_ms: s_ms,
                    end_ms: e_ms.max(s_ms + 60_000),
                    all_day,
                    status: status.clone(),
                    response_status: "accepted".to_string(),
                    attendees: attendees.clone(),
                    meeting_url: url_str.clone(),
                    etag: String::new(),
                    raw_href: href_hint.to_string(),
                    is_demo: false,
                });
            }
            continue;
        }
        if !in_event {
            continue;
        }
        let Some((key_part, val_part)) = trimmed.split_once(':') else {
            continue;
        };
        let key_upper = key_part.split(';').next().unwrap_or("").to_uppercase();
        match key_upper.as_str() {
            "UID" => uid = val_part.trim().to_string(),
            "SUMMARY" => title = unescape_ics(val_part.trim()),
            "DESCRIPTION" => desc = unescape_ics(val_part.trim()),
            "LOCATION" => loc = unescape_ics(val_part.trim()),
            "STATUS" => status = val_part.trim().to_lowercase(),
            "URL" => url_str = val_part.trim().to_string(),
            "DTSTART" => {
                if let Some((ms, is_date)) = parse_ics_dt(val_part, false) {
                    start_ms = Some(ms);
                    all_day = is_date;
                }
            }
            "DTEND" => {
                if let Some((ms, _)) = parse_ics_dt(val_part, all_day) {
                    end_ms = Some(ms);
                }
            }
            "ATTENDEE" => {
                let email = val_part
                    .trim()
                    .trim_start_matches("mailto:")
                    .trim_start_matches("MAILTO:")
                    .to_string();
                if !email.is_empty() {
                    attendees.push(CalendarAttendee {
                        name: email.clone(),
                        email,
                        status: "needsAction".to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    events
}

fn build_ics_event(uid: &str, payload: &CalendarEventPayload) -> String {
    let all_day = payload.all_day.unwrap_or(false);
    let dtstamp = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let (dtstart, dtend) = if all_day {
        let s = DateTime::<Utc>::from_timestamp_millis(payload.start_ms)
            .unwrap_or_else(Utc::now)
            .format("%Y%m%d");
        let e = DateTime::<Utc>::from_timestamp_millis(payload.end_ms + 86_400_000)
            .unwrap_or_else(Utc::now)
            .format("%Y%m%d");
        (format!("DTSTART;VALUE=DATE:{s}"), format!("DTEND;VALUE=DATE:{e}"))
    } else {
        let s = DateTime::<Utc>::from_timestamp_millis(payload.start_ms)
            .unwrap_or_else(Utc::now)
            .format("%Y%m%dT%H%M%SZ");
        let e = DateTime::<Utc>::from_timestamp_millis(payload.end_ms)
            .unwrap_or_else(Utc::now)
            .format("%Y%m%dT%H%M%SZ");
        (format!("DTSTART:{s}"), format!("DTEND:{e}"))
    };

    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//UniversalMail//UnifiedCalendar//EN".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:{uid}"),
        format!("DTSTAMP:{dtstamp}"),
        dtstart,
        dtend,
        format!("SUMMARY:{}", escape_ics(&payload.title)),
    ];
    if let Some(ref d) = payload.description {
        if !d.trim().is_empty() {
            lines.push(format!("DESCRIPTION:{}", escape_ics(d.trim())));
        }
    }
    if let Some(ref l) = payload.location {
        if !l.trim().is_empty() {
            lines.push(format!("LOCATION:{}", escape_ics(l.trim())));
        }
    }
    if let Some(ref atts) = payload.attendees {
        for a in atts {
            let clean = a.trim();
            if clean.contains('@') {
                lines.push(format!("ATTENDEE:mailto:{clean}"));
            }
        }
    }
    lines.push("STATUS:CONFIRMED".to_string());
    lines.push("END:VEVENT".to_string());
    lines.push("END:VCALENDAR".to_string());
    lines.join("\r\n") + "\r\n"
}

fn sync_zoho_caldav(
    vault: &VaultDb,
    acc: &AccountFull,
    start_ms: i64,
    end_ms: i64,
) -> Result<usize, String> {
    let password = acc
        .credentials
        .get("password")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing Zoho App Password".to_string())?;
    let base_url = zoho_caldav_base(acc);
    let start_ics = DateTime::<Utc>::from_timestamp_millis(start_ms)
        .unwrap_or_else(Utc::now)
        .format("%Y%m%dT%H%M%SZ")
        .to_string();
    let end_ics = DateTime::<Utc>::from_timestamp_millis(end_ms)
        .unwrap_or_else(Utc::now)
        .format("%Y%m%dT%H%M%SZ")
        .to_string();

    let report_body = format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:getetag/>
    <C:calendar-data/>
  </D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT">
        <C:time-range start="{start_ics}" end="{end_ics}"/>
      </C:comp-filter>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>"#
    );

    let client = http_client()?;
    let method = Method::from_bytes(b"REPORT").map_err(|e| e.to_string())?;
    let res = client
        .request(method, &base_url)
        .basic_auth(&acc.summary.email, Some(password))
        .header("Depth", "1")
        .header("Content-Type", "application/xml; charset=utf-8")
        .body(report_body)
        .send()
        .map_err(|e| e.to_string())?;

    if !res.status().is_success() && res.status().as_u16() != 207 {
        return Err(format!("Zoho CalDAV returned HTTP {}", res.status().as_u16()));
    }
    let xml = res.text().map_err(|e| e.to_string())?;
    let mut parsed_all = Vec::new();

    // Extract every BEGIN:VCALENDAR ... END:VCALENDAR block from WebDAV XML multistatus
    let mut cursor = xml.as_str();
    while let Some(start_idx) = cursor.find("BEGIN:VCALENDAR") {
        let rest = &cursor[start_idx..];
        if let Some(end_idx) = rest.find("END:VCALENDAR") {
            let block = &rest[..end_idx + "END:VCALENDAR".len()];
            let decoded = block
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&#13;", "\r");
            let mut evs = parse_ics_events(&decoded, &base_url);
            for e in &mut evs {
                if !e.remote_id.is_empty() {
                    e.raw_href = format!("{}{}.ics", base_url, e.remote_id);
                }
            }
            parsed_all.extend(evs);
            cursor = &rest[end_idx + "END:VCALENDAR".len()..];
        } else {
            break;
        }
    }

    vault.upsert_calendar_events_batch(&acc.summary.id, parsed_all, Some((start_ms, end_ms)))
}

pub fn sync_account_calendar(
    vault: &VaultDb,
    acc: &AccountFull,
    start_ms: i64,
    end_ms: i64,
) -> CalendarAccountSyncStatus {
    if acc.summary.is_demo {
        return CalendarAccountSyncStatus {
            account_id: acc.summary.id.clone(),
            email: acc.summary.email.clone(),
            provider: acc.summary.provider.clone(),
            ok: true,
            synced_count: 0,
            needs_reconnect: false,
            error: None,
        };
    }

    let res = match (acc.summary.provider.as_str(), acc.summary.auth_mode.as_str()) {
        ("google", "oauth2") => sync_google_calendar(vault, acc, start_ms, end_ms),
        ("outlook", "oauth2") => sync_outlook_calendar(vault, acc, start_ms, end_ms),
        ("zoho", _) => sync_zoho_caldav(vault, acc, start_ms, end_ms),
        _ => Ok(0),
    };

    match res {
        Ok(count) => CalendarAccountSyncStatus {
            account_id: acc.summary.id.clone(),
            email: acc.summary.email.clone(),
            provider: acc.summary.provider.clone(),
            ok: true,
            synced_count: count,
            needs_reconnect: false,
            error: None,
        },
        Err(err) => {
            let needs_reconnect = err.starts_with("CALENDAR_SCOPE_REQUIRED");
            CalendarAccountSyncStatus {
                account_id: acc.summary.id.clone(),
                email: acc.summary.email.clone(),
                provider: acc.summary.provider.clone(),
                ok: false,
                synced_count: 0,
                needs_reconnect,
                error: Some(err.trim_start_matches("CALENDAR_SCOPE_REQUIRED: ").to_string()),
            }
        }
    }
}

pub fn create_calendar_event(
    vault: &VaultDb,
    acc: &AccountFull,
    payload: &CalendarEventPayload,
) -> Result<CalendarEventItem, String> {
    let all_day = payload.all_day.unwrap_or(false);
    let desc = payload.description.clone().unwrap_or_default();
    let loc = payload.location.clone().unwrap_or_default();
    let attendee_list: Vec<CalendarAttendee> = payload
        .attendees
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| s.contains('@'))
        .map(|em| CalendarAttendee {
            name: em.clone(),
            email: em,
            status: "needsAction".to_string(),
        })
        .collect();

    if acc.summary.is_demo {
        let local_id = format!("local-{}", Uuid::new_v4());
        return vault.upsert_calendar_event(
            &acc.summary.id,
            &CalendarEventInput {
                id: None,
                remote_id: local_id,
                calendar_id: "primary".to_string(),
                title: payload.title.clone(),
                description: desc,
                location: loc,
                start_ms: payload.start_ms,
                end_ms: payload.end_ms,
                all_day,
                status: "confirmed".to_string(),
                response_status: "accepted".to_string(),
                attendees: attendee_list,
                meeting_url: String::new(),
                etag: String::new(),
                raw_href: String::new(),
                is_demo: true,
            },
        );
    }

    let (remote_id, meeting_url, raw_href) = match (acc.summary.provider.as_str(), acc.summary.auth_mode.as_str()) {
        ("google", "oauth2") => {
            let token = ensure_google_token(vault, acc)?;
            let client = http_client()?;
            let mut body = serde_json::json!({
                "summary": payload.title,
                "description": desc,
                "location": loc,
                "start": if all_day {
                    serde_json::json!({ "date": ms_to_date_str(payload.start_ms) })
                } else {
                    serde_json::json!({ "dateTime": ms_to_rfc3339(payload.start_ms) })
                },
                "end": if all_day {
                    serde_json::json!({ "date": ms_to_date_str(payload.end_ms + 86_400_000) })
                } else {
                    serde_json::json!({ "dateTime": ms_to_rfc3339(payload.end_ms) })
                }
            });
            if !attendee_list.is_empty() {
                body["attendees"] = serde_json::Value::Array(
                    attendee_list
                        .iter()
                        .map(|a| serde_json::json!({ "email": a.email }))
                        .collect(),
                );
            }
            let res = client
                .post("https://www.googleapis.com/calendar/v3/calendars/primary/events")
                .bearer_auth(&token)
                .json(&body)
                .send()
                .map_err(|e| e.to_string())?;
            let status = res.status();
            let json: serde_json::Value = res.json().unwrap_or_default();
            if !status.is_success() {
                let msg = json["error"]["message"]
                    .as_str()
                    .unwrap_or("Failed to create Google Calendar event");
                return Err(msg.to_string());
            }
            (
                json["id"].as_str().unwrap_or("").to_string(),
                json["hangoutLink"].as_str().unwrap_or("").to_string(),
                json["htmlLink"].as_str().unwrap_or("").to_string(),
            )
        }
        ("outlook", "oauth2") => {
            let token = ensure_outlook_calendar_token(vault, acc)?;
            let client = http_client()?;
            let mut body = serde_json::json!({
                "subject": payload.title,
                "body": { "contentType": "text", "content": desc },
                "location": { "displayName": loc },
                "isAllDay": all_day,
                "start": { "dateTime": ms_to_rfc3339(payload.start_ms), "timeZone": "UTC" },
                "end": { "dateTime": ms_to_rfc3339(payload.end_ms), "timeZone": "UTC" }
            });
            if !attendee_list.is_empty() {
                body["attendees"] = serde_json::Value::Array(
                    attendee_list
                        .iter()
                        .map(|a| serde_json::json!({ "emailAddress": { "address": a.email }, "type": "required" }))
                        .collect(),
                );
            }
            let res = client
                .post("https://graph.microsoft.com/v1.0/me/events")
                .bearer_auth(&token)
                .json(&body)
                .send()
                .map_err(|e| e.to_string())?;
            let status = res.status();
            let json: serde_json::Value = res.json().unwrap_or_default();
            if !status.is_success() {
                let msg = json["error"]["message"]
                    .as_str()
                    .unwrap_or("Failed to create Outlook event");
                return Err(msg.to_string());
            }
            (
                json["id"].as_str().unwrap_or("").to_string(),
                json["onlineMeeting"]["joinUrl"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
                json["webLink"].as_str().unwrap_or("").to_string(),
            )
        }
        ("zoho", _) => {
            let password = acc
                .credentials
                .get("password")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "Missing Zoho App Password".to_string())?;
            let uid = format!("UniversalMail-{}", Uuid::new_v4());
            let href = format!("{}{}.ics", zoho_caldav_base(acc), uid);
            let ics = build_ics_event(&uid, payload);
            let client = http_client()?;
            let res = client
                .put(&href)
                .basic_auth(&acc.summary.email, Some(password))
                .header("Content-Type", "text/calendar; charset=utf-8")
                .body(ics)
                .send()
                .map_err(|e| e.to_string())?;
            if !res.status().is_success() {
                return Err(format!("Zoho CalDAV create failed (HTTP {})", res.status().as_u16()));
            }
            (uid, String::new(), href)
        }
        _ => (format!("local-{}", Uuid::new_v4()), String::new(), String::new()),
    };

    vault.upsert_calendar_event(
        &acc.summary.id,
        &CalendarEventInput {
            id: None,
            remote_id: if remote_id.is_empty() {
                format!("local-{}", Uuid::new_v4())
            } else {
                remote_id
            },
            calendar_id: "primary".to_string(),
            title: payload.title.clone(),
            description: desc,
            location: loc,
            start_ms: payload.start_ms,
            end_ms: payload.end_ms,
            all_day,
            status: "confirmed".to_string(),
            response_status: "accepted".to_string(),
            attendees: attendee_list,
            meeting_url,
            etag: String::new(),
            raw_href,
            is_demo: false,
        },
    )
}

pub fn update_calendar_event(
    vault: &VaultDb,
    acc: &AccountFull,
    existing: &CalendarEventItem,
    payload: &CalendarEventPayload,
) -> Result<CalendarEventItem, String> {
    let all_day = payload.all_day.unwrap_or(existing.all_day);
    let desc = payload
        .description
        .clone()
        .unwrap_or_else(|| existing.description.clone());
    let loc = payload
        .location
        .clone()
        .unwrap_or_else(|| existing.location.clone());
    let attendee_list: Vec<CalendarAttendee> = match &payload.attendees {
        Some(list) => list
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| s.contains('@'))
            .map(|em| CalendarAttendee {
                name: em.clone(),
                email: em,
                status: "needsAction".to_string(),
            })
            .collect(),
        None => existing.attendees.clone(),
    };

    if !existing.is_demo && !existing.remote_id.starts_with("local-") {
        match (acc.summary.provider.as_str(), acc.summary.auth_mode.as_str()) {
            ("google", "oauth2") => {
                let token = ensure_google_token(vault, acc)?;
                let client = http_client()?;
                let body = serde_json::json!({
                    "summary": payload.title,
                    "description": desc,
                    "location": loc,
                    "start": if all_day {
                        serde_json::json!({ "date": ms_to_date_str(payload.start_ms) })
                    } else {
                        serde_json::json!({ "dateTime": ms_to_rfc3339(payload.start_ms) })
                    },
                    "end": if all_day {
                        serde_json::json!({ "date": ms_to_date_str(payload.end_ms + 86_400_000) })
                    } else {
                        serde_json::json!({ "dateTime": ms_to_rfc3339(payload.end_ms) })
                    }
                });
                let url = format!(
                    "https://www.googleapis.com/calendar/v3/calendars/primary/events/{}",
                    existing.remote_id
                );
                let res = client
                    .patch(&url)
                    .bearer_auth(&token)
                    .json(&body)
                    .send()
                    .map_err(|e| e.to_string())?;
                if !res.status().is_success() {
                    return Err(format!("Google update failed (HTTP {})", res.status().as_u16()));
                }
            }
            ("outlook", "oauth2") => {
                let token = ensure_outlook_calendar_token(vault, acc)?;
                let client = http_client()?;
                let body = serde_json::json!({
                    "subject": payload.title,
                    "body": { "contentType": "text", "content": desc },
                    "location": { "displayName": loc },
                    "isAllDay": all_day,
                    "start": { "dateTime": ms_to_rfc3339(payload.start_ms), "timeZone": "UTC" },
                    "end": { "dateTime": ms_to_rfc3339(payload.end_ms), "timeZone": "UTC" }
                });
                let url = format!("https://graph.microsoft.com/v1.0/me/events/{}", existing.remote_id);
                let res = client
                    .patch(&url)
                    .bearer_auth(&token)
                    .json(&body)
                    .send()
                    .map_err(|e| e.to_string())?;
                if !res.status().is_success() {
                    return Err(format!("Outlook update failed (HTTP {})", res.status().as_u16()));
                }
            }
            ("zoho", _) => {
                if let Some(password) = acc.credentials.get("password").and_then(|v| v.as_str()) {
                    let href = if !existing.raw_href.is_empty() {
                        existing.raw_href.clone()
                    } else {
                        format!("{}{}.ics", zoho_caldav_base(acc), existing.remote_id)
                    };
                    let ics = build_ics_event(&existing.remote_id, payload);
                    let client = http_client()?;
                    let res = client
                        .put(&href)
                        .basic_auth(&acc.summary.email, Some(password))
                        .header("Content-Type", "text/calendar; charset=utf-8")
                        .body(ics)
                        .send()
                        .map_err(|e| e.to_string())?;
                    if !res.status().is_success() {
                        return Err(format!("Zoho update failed (HTTP {})", res.status().as_u16()));
                    }
                }
            }
            _ => {}
        }
    }

    vault.upsert_calendar_event(
        &acc.summary.id,
        &CalendarEventInput {
            id: Some(existing.id.clone()),
            remote_id: existing.remote_id.clone(),
            calendar_id: existing.calendar_id.clone(),
            title: payload.title.clone(),
            description: desc,
            location: loc,
            start_ms: payload.start_ms,
            end_ms: payload.end_ms,
            all_day,
            status: existing.status.clone(),
            response_status: existing.response_status.clone(),
            attendees: attendee_list,
            meeting_url: existing.meeting_url.clone(),
            etag: existing.etag.clone(),
            raw_href: existing.raw_href.clone(),
            is_demo: existing.is_demo,
        },
    )
}

pub fn delete_calendar_event_remote(
    vault: &VaultDb,
    acc: &AccountFull,
    existing: &CalendarEventItem,
) -> Result<(), String> {
    if !existing.is_demo && !existing.remote_id.starts_with("local-") {
        match (acc.summary.provider.as_str(), acc.summary.auth_mode.as_str()) {
            ("google", "oauth2") => {
                let token = ensure_google_token(vault, acc)?;
                let client = http_client()?;
                let url = format!(
                    "https://www.googleapis.com/calendar/v3/calendars/primary/events/{}",
                    existing.remote_id
                );
                let res = client.delete(&url).bearer_auth(&token).send().map_err(|e| e.to_string())?;
                if !res.status().is_success() && res.status().as_u16() != 404 && res.status().as_u16() != 410 {
                    return Err(format!("Google delete failed (HTTP {})", res.status().as_u16()));
                }
            }
            ("outlook", "oauth2") => {
                let token = ensure_outlook_calendar_token(vault, acc)?;
                let client = http_client()?;
                let url = format!("https://graph.microsoft.com/v1.0/me/events/{}", existing.remote_id);
                let res = client.delete(&url).bearer_auth(&token).send().map_err(|e| e.to_string())?;
                if !res.status().is_success() && res.status().as_u16() != 404 {
                    return Err(format!("Outlook delete failed (HTTP {})", res.status().as_u16()));
                }
            }
            ("zoho", _) => {
                if let Some(password) = acc.credentials.get("password").and_then(|v| v.as_str()) {
                    let href = if !existing.raw_href.is_empty() {
                        existing.raw_href.clone()
                    } else {
                        format!("{}{}.ics", zoho_caldav_base(acc), existing.remote_id)
                    };
                    let client = http_client()?;
                    let res = client
                        .delete(&href)
                        .basic_auth(&acc.summary.email, Some(password))
                        .send()
                        .map_err(|e| e.to_string())?;
                    if !res.status().is_success() && res.status().as_u16() != 404 {
                        return Err(format!("Zoho delete failed (HTTP {})", res.status().as_u16()));
                    }
                }
            }
            _ => {}
        }
    }
    vault.delete_calendar_event(&existing.id)?;
    Ok(())
}

pub fn rsvp_calendar_event(
    vault: &VaultDb,
    acc: &AccountFull,
    existing: &CalendarEventItem,
    response: &str,
) -> Result<CalendarEventItem, String> {
    let norm = match response {
        "accepted" | "tentative" | "declined" => response,
        _ => return Err("Invalid RSVP response (use accepted, tentative, or declined)".to_string()),
    };

    if !existing.is_demo && !existing.remote_id.starts_with("local-") {
        match (acc.summary.provider.as_str(), acc.summary.auth_mode.as_str()) {
            ("google", "oauth2") => {
                let token = ensure_google_token(vault, acc)?;
                let client = http_client()?;
                let mut atts: Vec<serde_json::Value> = existing
                    .attendees
                    .iter()
                    .map(|a| {
                        let st = if a.email.eq_ignore_ascii_case(&acc.summary.email) {
                            norm
                        } else {
                            a.status.as_str()
                        };
                        serde_json::json!({ "email": a.email, "responseStatus": st })
                    })
                    .collect();
                if !existing
                    .attendees
                    .iter()
                    .any(|a| a.email.eq_ignore_ascii_case(&acc.summary.email))
                {
                    atts.push(serde_json::json!({
                        "email": acc.summary.email,
                        "responseStatus": norm
                    }));
                }
                let url = format!(
                    "https://www.googleapis.com/calendar/v3/calendars/primary/events/{}",
                    existing.remote_id
                );
                let _ = client
                    .patch(&url)
                    .bearer_auth(&token)
                    .json(&serde_json::json!({ "attendees": atts }))
                    .send();
            }
            ("outlook", "oauth2") => {
                let token = ensure_outlook_calendar_token(vault, acc)?;
                let client = http_client()?;
                let action = match norm {
                    "accepted" => "accept",
                    "tentative" => "tentativelyAccept",
                    _ => "decline",
                };
                let url = format!(
                    "https://graph.microsoft.com/v1.0/me/events/{}/{}",
                    existing.remote_id, action
                );
                let _ = client
                    .post(&url)
                    .bearer_auth(&token)
                    .json(&serde_json::json!({ "sendResponse": true }))
                    .send();
            }
            _ => {}
        }
    }

    let mut updated_atts = existing.attendees.clone();
    for a in &mut updated_atts {
        if a.email.eq_ignore_ascii_case(&acc.summary.email) {
            a.status = norm.to_string();
        }
    }

    vault.upsert_calendar_event(
        &acc.summary.id,
        &CalendarEventInput {
            id: Some(existing.id.clone()),
            remote_id: existing.remote_id.clone(),
            calendar_id: existing.calendar_id.clone(),
            title: existing.title.clone(),
            description: existing.description.clone(),
            location: existing.location.clone(),
            start_ms: existing.start_ms,
            end_ms: existing.end_ms,
            all_day: existing.all_day,
            status: existing.status.clone(),
            response_status: norm.to_string(),
            attendees: updated_atts,
            meeting_url: existing.meeting_url.clone(),
            etag: existing.etag.clone(),
            raw_href: existing.raw_href.clone(),
            is_demo: existing.is_demo,
        },
    )
}
