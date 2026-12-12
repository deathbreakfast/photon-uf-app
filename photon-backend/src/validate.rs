//! Blank-id rejection, unsafe-id rejection, event-list limit capping, and
//! path-segment encoding for ops UI hrefs.

use chrono::{DateTime, Duration, NaiveDate, Utc};

use crate::types::{EventsQuery, EventsRange, PhotonIdError, MAX_EVENTS_PAGE};

/// Maximum events returned by a single `get_events` / `get_recent_events` call.
pub const MAX_EVENT_LIST_LIMIT: u32 = 100;

/// Maximum Unicode scalar count for topic names, subscription ids, and event ids
/// accepted by ops detail lookups.
pub const MAX_PHOTON_ID_CHARS: usize = 256;

/// ASCII controls (C0 + DEL) plus path separators. Avoids `char::is_control`,
/// which is not `const` on the leptos-lints pinned nightly.
const fn is_unsafe_ops_id_char(c: char) -> bool {
    c <= '\u{1f}' || c == '\u{7f}' || c == '/' || c == '\\'
}

fn check_ops_id(raw: &str) -> Result<&str, PhotonIdErrorKind> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PhotonIdErrorKind::Empty);
    }
    if trimmed.chars().count() > MAX_PHOTON_ID_CHARS {
        return Err(PhotonIdErrorKind::TooLong);
    }
    if trimmed == "." || trimmed == ".." {
        return Err(PhotonIdErrorKind::Unsafe);
    }
    if trimmed.chars().any(is_unsafe_ops_id_char) {
        return Err(PhotonIdErrorKind::Unsafe);
    }
    Ok(trimmed)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhotonIdErrorKind {
    Empty,
    TooLong,
    Unsafe,
}

/// Rejects blank, oversized, path-separating, control, or `.` / `..` topic names
/// before registry / detail lookups.
///
/// # Errors
///
/// Returns a [`PhotonIdError`] variant when the name is empty/whitespace-only,
/// longer than [`MAX_PHOTON_ID_CHARS`], contains `/` `\` or ASCII controls, or is
/// exactly `.` / `..`.
pub fn validate_topic_name(topic_name: &str) -> Result<(), PhotonIdError> {
    match check_ops_id(topic_name) {
        Ok(_) => Ok(()),
        Err(PhotonIdErrorKind::Empty) => Err(PhotonIdError::EmptyTopicName),
        Err(PhotonIdErrorKind::TooLong) => Err(PhotonIdError::TopicNameTooLong),
        Err(PhotonIdErrorKind::Unsafe) => Err(PhotonIdError::UnsafeTopicName),
    }
}

/// Rejects blank, oversized, path-separating, control, or `.` / `..` subscription
/// ids before detail lookups.
///
/// # Errors
///
/// Returns a [`PhotonIdError`] variant when the id fails the same rules as
/// [`validate_topic_name`].
pub fn validate_subscription_id(id: &str) -> Result<(), PhotonIdError> {
    match check_ops_id(id) {
        Ok(_) => Ok(()),
        Err(PhotonIdErrorKind::Empty) => Err(PhotonIdError::EmptySubscriptionId),
        Err(PhotonIdErrorKind::TooLong) => Err(PhotonIdError::SubscriptionIdTooLong),
        Err(PhotonIdErrorKind::Unsafe) => Err(PhotonIdError::UnsafeSubscriptionId),
    }
}

/// Rejects blank, oversized, path-separating, control, or `.` / `..` event ids
/// before detail lookups.
///
/// # Errors
///
/// Returns a [`PhotonIdError`] variant when the id fails the same rules as
/// [`validate_topic_name`].
pub fn validate_event_id(id: &str) -> Result<(), PhotonIdError> {
    match check_ops_id(id) {
        Ok(_) => Ok(()),
        Err(PhotonIdErrorKind::Empty) => Err(PhotonIdError::EmptyEventId),
        Err(PhotonIdErrorKind::TooLong) => Err(PhotonIdError::EventIdTooLong),
        Err(PhotonIdErrorKind::Unsafe) => Err(PhotonIdError::UnsafeEventId),
    }
}

/// Cap requested event list limits to [`MAX_EVENT_LIST_LIMIT`].
#[must_use]
pub fn clamp_event_list_limit(limit: u32) -> usize {
    limit.min(MAX_EVENT_LIST_LIMIT) as usize
}

/// Longest custom range the Events list accepts, in days.
pub const MAX_EVENTS_RANGE_DAYS: i64 = 366;

/// Clamp a requested Events page to `1..=MAX_EVENTS_PAGE`.
#[must_use]
pub fn clamp_events_page(page: u32) -> u32 {
    page.clamp(1, MAX_EVENTS_PAGE)
}

/// Trimmed search text, or `None` when blank. Longer than [`MAX_PHOTON_ID_CHARS`] is an error.
///
/// # Errors
///
/// [`EventsQueryError::SearchTooLong`] for oversized input.
pub fn normalize_events_search(q: Option<&str>) -> Result<Option<&str>, EventsQueryError> {
    let Some(q) = q.map(str::trim).filter(|q| !q.is_empty()) else {
        return Ok(None);
    };
    if q.chars().count() > MAX_PHOTON_ID_CHARS {
        return Err(EventsQueryError::SearchTooLong);
    }
    Ok(Some(q))
}

/// Half-open time window `[since, until)` for an Events query; `until` is `None` for "now".
///
/// Custom ranges cover whole UTC days, `from` through `to` inclusive.
///
/// # Errors
///
/// An [`EventsQueryError`] when a custom range is missing a day, a day doesn't parse as
/// `YYYY-MM-DD`, `from` is after `to`, or the range is longer than
/// [`MAX_EVENTS_RANGE_DAYS`].
pub fn events_window(
    query: &EventsQuery,
    now: DateTime<Utc>,
) -> Result<(DateTime<Utc>, Option<DateTime<Utc>>), EventsQueryError> {
    match query.range {
        EventsRange::LastHour => Ok((now - Duration::hours(1), None)),
        EventsRange::Last24h => Ok((now - Duration::hours(24), None)),
        EventsRange::Last7d => Ok((now - Duration::days(7), None)),
        EventsRange::Custom => {
            let day = |raw: Option<&String>| -> Result<NaiveDate, EventsQueryError> {
                let raw = raw
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .ok_or(EventsQueryError::MissingDates)?;
                NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| EventsQueryError::BadDate)
            };
            let from = day(query.from.as_ref())?;
            let to = day(query.to.as_ref())?;
            if from > to {
                return Err(EventsQueryError::FromAfterTo);
            }
            if (to - from).num_days() >= MAX_EVENTS_RANGE_DAYS {
                return Err(EventsQueryError::RangeTooLong);
            }
            let until = to.succ_opt().ok_or(EventsQueryError::BadDate)?;
            Ok((
                from.and_time(chrono::NaiveTime::MIN).and_utc(),
                Some(until.and_time(chrono::NaiveTime::MIN).and_utc()),
            ))
        }
    }
}

/// An Events query the server refuses before reading Photon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EventsQueryError {
    /// A custom range without both days.
    MissingDates,
    /// A day that isn't `YYYY-MM-DD`.
    BadDate,
    /// The first day is after the last.
    FromAfterTo,
    /// The range is longer than [`MAX_EVENTS_RANGE_DAYS`].
    RangeTooLong,
    /// The search text is longer than [`MAX_PHOTON_ID_CHARS`].
    SearchTooLong,
}

impl std::fmt::Display for EventsQueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingDates => write!(f, "Pick both days for a custom range"),
            Self::BadDate => write!(f, "Dates must look like 2026-11-24"),
            Self::FromAfterTo => write!(f, "The first day must come before the last"),
            Self::RangeTooLong => write!(
                f,
                "A custom range can cover at most {MAX_EVENTS_RANGE_DAYS} days"
            ),
            Self::SearchTooLong => write!(f, "Search text is too long"),
        }
    }
}

impl std::error::Error for EventsQueryError {}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Percent-encode a single path segment for `/photon/...` hrefs.
///
/// Leaves RFC 3986 unreserved characters alone (`ALPHA` / `DIGIT` / `-` `.` `_`
/// `~`). Encodes `/`, `\`, controls, spaces, and other bytes so Orbital
/// `paths::*` format strings cannot smuggle extra path segments.
#[must_use]
pub fn encode_ops_path_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0f) as usize] as char);
            }
        }
    }
    out
}

/// `/photon/topics/{encoded}` detail href.
#[must_use]
pub fn photon_topic_path(topic_name: &str) -> String {
    format!("/photon/topics/{}", encode_ops_path_segment(topic_name))
}

/// `/photon/subscriptions/{encoded}` detail href.
#[must_use]
pub fn photon_subscription_path(subscription_id: &str) -> String {
    format!(
        "/photon/subscriptions/{}",
        encode_ops_path_segment(subscription_id)
    )
}

/// `/photon/events/{encoded}` detail href.
#[must_use]
pub fn photon_event_path(event_id: &str) -> String {
    format!("/photon/events/{}", encode_ops_path_segment(event_id))
}

/// Cap a waiting-events request to [`MAX_EVENT_LIST_LIMIT`], with at least one row.
#[must_use]
pub fn clamp_waiting_limit(limit: u32) -> usize {
    limit.clamp(1, MAX_EVENT_LIST_LIMIT) as usize
}

/// A replay start point the Replay dialog can't use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplayPointError {
    /// The sequence number was negative.
    NegativeSeq,
    /// The time was not an RFC 3339 timestamp.
    InvalidTime,
    /// The time is in the future, so nothing would replay.
    FutureTime,
    /// The event id failed validation.
    Event(PhotonIdError),
}

impl std::fmt::Display for ReplayPointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NegativeSeq => write!(f, "Replay sequence number can't be negative"),
            Self::InvalidTime => write!(f, "Replay time must be a date and a UTC time"),
            Self::FutureTime => write!(f, "Replay time is in the future"),
            Self::Event(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ReplayPointError {}

/// Checks a replay start point and returns the time as UTC when it is one.
///
/// # Errors
///
/// [`ReplayPointError`] for a negative seq, an unparsable or future time, or a bad event id.
pub fn validate_replay_point(
    point: &crate::ReplayPoint,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Option<chrono::DateTime<chrono::Utc>>, ReplayPointError> {
    match point {
        crate::ReplayPoint::AfterSeq(seq) if *seq < 0 => Err(ReplayPointError::NegativeSeq),
        crate::ReplayPoint::AfterSeq(_) => Ok(None),
        crate::ReplayPoint::Time(raw) => {
            let at = chrono::DateTime::parse_from_rfc3339(raw.trim())
                .map_err(|_| ReplayPointError::InvalidTime)?
                .with_timezone(&chrono::Utc);
            if at > now {
                return Err(ReplayPointError::FutureTime);
            }
            Ok(Some(at))
        }
        crate::ReplayPoint::Event(id) => validate_event_id(id)
            .map(|()| None)
            .map_err(ReplayPointError::Event),
    }
}

/// Whether the name typed into the Skip dialog matches the subscription's name exactly
/// (surrounding spaces ignored).
#[must_use]
pub fn confirm_name_matches(typed: &str, subscription_name: &str) -> bool {
    !subscription_name.is_empty() && typed.trim() == subscription_name
}

/// Largest test-event payload the Publish dialog accepts, in bytes of JSON text.
pub const MAX_TEST_PAYLOAD_BYTES: usize = 16 * 1024;

/// A test event the Publish dialog can't send.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TestEventError {
    /// The payload wasn't valid JSON; carries the parser's message.
    InvalidJson(String),
    /// The payload parsed but wasn't a JSON object.
    NotAnObject,
    /// The payload was longer than [`MAX_TEST_PAYLOAD_BYTES`].
    TooLarge,
    /// The key was longer than [`MAX_PHOTON_ID_CHARS`] or held control characters.
    InvalidKey,
}

impl std::fmt::Display for TestEventError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidJson(e) => write!(f, "Payload isn't valid JSON: {e}"),
            Self::NotAnObject => write!(f, "Payload must be a JSON object"),
            Self::TooLarge => write!(
                f,
                "Payload is over the {} KB limit for test events",
                MAX_TEST_PAYLOAD_BYTES / 1024
            ),
            Self::InvalidKey => write!(f, "Key is too long or holds control characters"),
        }
    }
}

impl std::error::Error for TestEventError {}

/// Checks a test event's key and payload; returns the trimmed key (`None` when blank) and
/// the parsed payload.
///
/// # Errors
///
/// [`TestEventError`] when the payload is over the size cap, isn't JSON or isn't an object,
/// or the key is too long or holds control characters.
pub fn validate_test_event(
    topic_key: Option<&str>,
    payload: &str,
) -> Result<(Option<String>, serde_json::Value), TestEventError> {
    let key = topic_key.map(str::trim).filter(|k| !k.is_empty());
    if let Some(k) = key {
        if k.chars().count() > MAX_PHOTON_ID_CHARS || k.chars().any(char::is_control) {
            return Err(TestEventError::InvalidKey);
        }
    }
    if payload.len() > MAX_TEST_PAYLOAD_BYTES {
        return Err(TestEventError::TooLarge);
    }
    let value: serde_json::Value =
        serde_json::from_str(payload).map_err(|e| TestEventError::InvalidJson(e.to_string()))?;
    if !value.is_object() {
        return Err(TestEventError::NotAnObject);
    }
    Ok((key.map(str::to_string), value))
}

#[cfg(test)]
mod action_input_tests {
    use super::*;
    use crate::ReplayPoint;

    fn now() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-11-28T08:20:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc)
    }

    #[test]
    fn waiting_limit_is_clamped() {
        assert_eq!(clamp_waiting_limit(0), 1);
        assert_eq!(clamp_waiting_limit(20), 20);
        assert_eq!(clamp_waiting_limit(10_000), MAX_EVENT_LIST_LIMIT as usize);
    }

    #[test]
    fn replay_points_validate() {
        assert_eq!(
            validate_replay_point(&ReplayPoint::AfterSeq(40), now()),
            Ok(None)
        );
        assert_eq!(
            validate_replay_point(&ReplayPoint::AfterSeq(-1), now()),
            Err(ReplayPointError::NegativeSeq)
        );
        assert!(matches!(
            validate_replay_point(&ReplayPoint::Time("2026-11-28T07:30:00Z".into()), now()),
            Ok(Some(_))
        ));
        assert_eq!(
            validate_replay_point(&ReplayPoint::Time("07:30".into()), now()),
            Err(ReplayPointError::InvalidTime)
        );
        assert_eq!(
            validate_replay_point(&ReplayPoint::Time("2026-11-29T07:30:00Z".into()), now()),
            Err(ReplayPointError::FutureTime)
        );
        assert_eq!(
            validate_replay_point(&ReplayPoint::Event("  ".into()), now()),
            Err(ReplayPointError::Event(PhotonIdError::EmptyEventId))
        );
    }

    #[test]
    fn skip_confirm_needs_the_exact_name() {
        assert!(confirm_name_matches(" warehouse ", "warehouse"));
        assert!(!confirm_name_matches("Warehouse", "warehouse"));
        assert!(!confirm_name_matches("", ""));
    }

    #[test]
    fn test_events_validate() {
        let (key, value) = validate_test_event(Some("  "), r#"{"value": 1}"#).unwrap();
        assert_eq!(key, None);
        assert_eq!(value["value"], 1);
        assert_eq!(
            validate_test_event(Some(" k-1 "), "{}")
                .unwrap()
                .0
                .as_deref(),
            Some("k-1")
        );
        assert!(matches!(
            validate_test_event(None, "{"),
            Err(TestEventError::InvalidJson(_))
        ));
        assert_eq!(
            validate_test_event(None, "[1]"),
            Err(TestEventError::NotAnObject)
        );
        let big = format!(r#"{{"x": "{}"}}"#, "a".repeat(MAX_TEST_PAYLOAD_BYTES));
        assert_eq!(
            validate_test_event(None, &big),
            Err(TestEventError::TooLarge)
        );
        assert_eq!(
            validate_test_event(Some("a\nb"), "{}"),
            Err(TestEventError::InvalidKey)
        );
    }
}
