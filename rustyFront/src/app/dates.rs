//! Les dates et les heures en français.

use chrono::{DateTime, Datelike, Local, NaiveDate};

const MONTHS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// « Aujourd’hui », « Hier » ou « 24 décembre 2026 ».
pub fn day_label(day: NaiveDate, today: NaiveDate) -> String {
    match (today - day).num_days() {
        0 => "Aujourd’hui".to_string(),
        1 => "Hier".to_string(),
        _ => {
            let number = match day.day() {
                1 => "1er".to_string(),
                other => other.to_string(),
            };
            format!("{number} {} {}", MONTHS[day.month0() as usize], day.year())
        }
    }
}

/// Convertit des secondes depuis 1970 en date locale.
pub fn from_seconds(seconds: i64) -> DateTime<Local> {
    DateTime::from_timestamp(seconds, 0)
        .unwrap_or_default()
        .with_timezone(&Local)
}

/// « 14:28 »
pub fn clock(time: DateTime<Local>) -> String {
    time.format("%H:%M").to_string()
}
