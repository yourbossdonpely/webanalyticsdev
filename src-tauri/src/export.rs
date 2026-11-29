//! Web Analytics Dev by Don PELY — CSV export.
//!
//! Two granularities, both honoring the dashboard's site/range/filter:
//!   timeseries — one row per day: date, visitors, pageviews, events
//!   events     — one row per raw event (capped, newest last)

use crate::analytics::{iso_utc, query_dashboard};
use crate::store::EventRow;
use serde::Serialize;

/// Upper bound on exported event rows: keeps one export to roughly ≤20 MB
/// so it stays snappy over IPC and opens in any spreadsheet.
pub const MAX_EVENT_ROWS: usize = 100_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub filename: String,
    /// UTF-8 CSV with BOM so Excel opens it correctly.
    pub csv: String,
    pub rows: usize,
    pub total: usize,
    pub truncated: bool,
}

pub fn csv_field(value: &str) -> String {
    if value.contains(&['"', ',', '\n', '\r'][..]) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn sanitize_filename(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

fn today_compact() -> String {
    iso_utc(crate::store::now_ms())[..10].replace('-', "")
}

pub fn export_timeseries(events: &[EventRow], site: Option<&str>, days: i64) -> ExportResult {
    let data = query_dashboard(events, days);
    let mut csv = String::from("\u{FEFF}date,visitors,pageviews,events\n");
    for d in &data.timeseries {
        csv.push_str(&format!("{},{},{},{}\n", d.date, d.visitors, d.pageviews, d.events));
    }
    let who = sanitize_filename(site.unwrap_or("all-sites"));
    ExportResult {
        filename: format!("wad-{who}-{days}d-timeseries-{}.csv", today_compact()),
        rows: data.timeseries.len(),
        total: data.timeseries.len(),
        truncated: false,
        csv,
    }
}

pub fn export_events(events: &[EventRow], site: Option<&str>, days: i64) -> ExportResult {
    let mut rows: Vec<&EventRow> = events.iter().collect();
    rows.sort_by_key(|e| e.t);
    let total = rows.len();
    let truncated = total > MAX_EVENT_ROWS;
    if truncated {
        rows = rows[total - MAX_EVENT_ROWS..].to_vec();
    }
    let mut csv = String::from("\u{FEFF}timestamp_utc,site,kind,name,path,referrer,source,medium,campaign,device,browser,os,country,lang,visitor,session,duration_ms\n");
    for e in &rows {
        let fields = [
            iso_utc(e.t),
            csv_field(&e.site),
            csv_field(&e.kind),
            csv_field(&e.name),
            csv_field(&e.path),
            csv_field(&e.referrer),
            csv_field(&e.source),
            csv_field(&e.medium),
            csv_field(&e.campaign),
            csv_field(&e.device),
            csv_field(&e.browser),
            csv_field(&e.os),
            csv_field(&e.country),
            csv_field(&e.lang),
            csv_field(&e.visitor),
            csv_field(&e.session),
            e.duration_ms.to_string(),
        ];
        csv.push_str(&fields.join(","));
        csv.push('\n');
    }
    let who = sanitize_filename(site.unwrap_or("all-sites"));
    ExportResult {
        filename: format!("wad-{who}-{days}d-events-{}.csv", today_compact()),
        rows: rows.len(),
        total,
        truncated,
        csv,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::now_ms;

    fn evt(path: &str, hours_ago: i64) -> EventRow {
        EventRow {
            t: now_ms() - hours_ago * 3_600_000,
            site: "a.com".into(),
            kind: "pageview".into(),
            path: path.into(),
            name: path.into(),
            visitor: "v1".into(),
            session: "s1".into(),
            ..Default::default()
        }
    }

    #[test]
    fn csv_field_escapes_only_when_needed() {
        assert_eq!(csv_field("plain"), "plain");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("a\"b"), "\"a\"\"b\"");
        assert_eq!(csv_field("a\nb"), "\"a\nb\"");
        assert_eq!(csv_field("/pricing?x=1"), "/pricing?x=1");
    }

    #[test]
    fn timeseries_export_shape() {
        let events = vec![evt("/", 1), evt("/pricing", 25)];
        let out = export_timeseries(&events, Some("a.com"), 7);
        assert!(out.filename.starts_with("wad-a.com-7d-timeseries-"));
        assert!(out.filename.ends_with(".csv"));
        assert!(!out.truncated);
        assert_eq!(out.rows, 7);
        let lines: Vec<&str> = out.csv.lines().collect();
        assert_eq!(lines.len(), 8); // header + 7 days
        assert!(lines[0].ends_with("date,visitors,pageviews,events"));
        assert!(out.csv.starts_with('\u{FEFF}'));
    }

    #[test]
    fn events_export_escapes_and_orders_chronologically() {
        let mut e2 = evt("/b,\"quoted\"", 1);
        e2.kind = "event".into();
        e2.name = "Signup".into();
        let events = vec![e2, evt("/a", 50)];
        let out = export_events(&events, None, 30);
        assert!(out.filename.starts_with("wad-all-sites-30d-events-"));
        assert_eq!(out.rows, 2);
        assert!(!out.truncated);
        let lines: Vec<&str> = out.csv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[1].contains("/a"), "oldest first, got: {}", lines[1]);
        assert!(lines[2].contains("\"/b,\"\"quoted\"\"\""), "quoting wrong: {}", lines[2]);
    }
}
