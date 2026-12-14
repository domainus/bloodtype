//! The user's calendars and events, read-only: EventKit on macOS (every account set up in
//! Calendar.app), nothing yet on Linux. After Tinycast's `CalendarStore.swift`
//! (`Tinycast/Features/Calendar/Service/`): recurrence is expanded by the store's own query, a
//! cancelled event never leaves here, an occurrence's id is its event id plus its start (a
//! series shares one event id), attendees are read for one event at a time, and the store says
//! when it changed, so nothing polls.

use crate::{OsError, OsResult};

/// Whether Rycast may read calendars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Granted,
    Denied,
    /// Never asked: [`Calendars::request`] asks.
    NotDetermined,
    /// This platform has no calendar store Rycast reads yet.
    Unsupported,
}

impl Access {
    /// The contract's spelling (`CalendarAccess`).
    pub fn name(self) -> &'static str {
        match self {
            Access::Granted => "granted",
            Access::Denied => "denied",
            Access::NotDetermined => "notDetermined",
            Access::Unsupported => "unsupported",
        }
    }
}

/// One calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarInfo {
    pub id: String,
    pub title: String,
    /// `#rrggbb`.
    pub color: String,
    /// The account it belongs to.
    pub source: String,
}

/// Someone's answer to an invitation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Accepted,
    Tentative,
    /// Invited, not answered.
    Pending,
    Declined,
    /// The user's own event.
    Organizer,
    /// An event with no invitees.
    None,
}

impl Status {
    /// The contract's spelling (`CalendarStatus`).
    pub fn name(self) -> &'static str {
        match self {
            Status::Accepted => "accepted",
            Status::Tentative => "tentative",
            Status::Pending => "pending",
            Status::Declined => "declined",
            Status::Organizer => "organizer",
            Status::None => "none",
        }
    }
}

/// One occurrence of an event.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// The event id plus the occurrence's start: unique per occurrence.
    pub id: String,
    /// The calendar's own id for the event (Calendar.app opens it by this).
    pub item_id: String,
    pub title: String,
    /// Milliseconds since 1970.
    pub start: f64,
    pub end: f64,
    pub all_day: bool,
    /// [`CalendarInfo::id`].
    pub calendar: String,
    /// The user's answer.
    pub status: Status,
    /// Invitees, the user included.
    pub attendees: u32,
    /// The address the user carries in the invite (their attendee entry, or the organizer's when
    /// there are no guests): Google Meet opens as this account (Tinycast's `accountEmail`).
    pub account: Option<String>,
    pub url: Option<String>,
    pub location: Option<String>,
    pub notes: Option<String>,
}

/// Someone invited to an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attendee {
    pub name: String,
    pub email: Option<String>,
    pub status: Status,
    pub organizer: bool,
    pub me: bool,
}

/// Stops a [`Calendars::watch`] when dropped.
pub type WatchHandle = Box<dyn Send>;

/// A platform's calendar store. Every call may block (EventKit's first query warms up a
/// connection): call them off the UI thread.
pub trait Calendars: Send + Sync {
    /// Whether Rycast may read calendars. Never asks.
    fn access(&self) -> Access;
    /// Asks the user for access if they haven't been asked, and waits for the answer.
    fn request(&self) -> OsResult<Access>;
    fn calendars(&self) -> OsResult<Vec<CalendarInfo>>;
    /// The occurrences overlapping `start`..`end` (milliseconds since 1970), in start order.
    fn events(&self, start: f64, end: f64) -> OsResult<Vec<Event>>;
    /// Who is invited to the occurrence `id`, the organizer first.
    fn attendees(&self, id: &str) -> OsResult<Vec<Attendee>>;
    /// Calls `changed` whenever calendars or events change (and after the computer wakes, when
    /// the day may have turned) until the handle is dropped.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) -> OsResult<WatchHandle>;
}

/// A platform with no calendar store yet.
pub struct NoCalendar(pub &'static str);

impl Calendars for NoCalendar {
    fn access(&self) -> Access {
        Access::Unsupported
    }
    fn request(&self) -> OsResult<Access> {
        Ok(Access::Unsupported)
    }
    fn calendars(&self) -> OsResult<Vec<CalendarInfo>> {
        Err(OsError::Unsupported(self.0.into()))
    }
    fn events(&self, _: f64, _: f64) -> OsResult<Vec<Event>> {
        Err(OsError::Unsupported(self.0.into()))
    }
    fn attendees(&self, _: &str) -> OsResult<Vec<Attendee>> {
        Err(OsError::Unsupported(self.0.into()))
    }
    fn watch(&self, _: Box<dyn Fn() + Send + Sync>) -> OsResult<WatchHandle> {
        Err(OsError::Unsupported(self.0.into()))
    }
}

/// A made-up day of meetings around the time it is asked: what headless looks at the app
/// (`--scene schedule`) show on a machine with no calendar, as the camera's test card does.
/// Times are laid out on half hours around now, so the view always has meetings over, one
/// under way and one next.
pub struct SampleCalendar {
    /// Milliseconds since 1970 that the day is laid out around.
    pub now: f64,
}

const MINUTE: f64 = 60_000.0;

/// (calendar, title, start and end in minutes from the half hour before now, status,
/// attendees, url or location)
type Sample = (&'static str, &'static str, i32, i32, Status, u32, &'static str);

const SAMPLES: [Sample; 11] = [
    ("team", "Platform Standup", -240, -225, Status::Accepted, 9, "https://meet.google.com/abc-defg-hij"),
    ("work", "Interview: Senior Backend Engineer", -210, -150, Status::Accepted, 3, "https://zoom.us/j/81234567890"),
    ("work", "GTM Enablement", -150, -120, Status::Tentative, 24, "https://zoom.us/j/81234567891"),
    ("personal", "Lunch with Jess", -90, -30, Status::Organizer, 0, "Tartine, 18th St"),
    ("work", "Design Review: Launcher v2", -10, 20, Status::Accepted, 6, "https://meet.google.com/xyz-abcd-efg"),
    ("work", "Ryan <> Brian", 30, 60, Status::Accepted, 2, "https://meet.google.com/brn-ryan-mtg"),
    ("team", "Data Team Sync", 90, 150, Status::Pending, 12, "https://teams.microsoft.com/l/meetup-join/19%3ameeting"),
    ("work", "Renewal Call", 180, 210, Status::Declined, 5, "https://zoom.us/j/81234567892"),
    ("family", "Owen's Holiday Party", 300, 480, Status::Accepted, 0, "Owen's place"),
    ("work", "1:1 with Maya", 1200, 1230, Status::Accepted, 2, "https://meet.google.com/one-onon-maya"),
    ("work", "Q1 Planning", 1290, 1380, Status::Pending, 14, "https://zoom.us/j/81234567893"),
];

const SAMPLE_CALENDARS: [(&str, &str, &str, &str); 4] =
    [("work", "Work", "#6E8BFF", "you@example.com"), ("team", "Platform Team", "#3FB8AF", "you@example.com"), ("personal", "Personal", "#B57BFF", "iCloud"), ("family", "Family", "#FF9F5A", "iCloud")];

impl SampleCalendar {
    fn all(&self) -> Vec<Event> {
        let base = (self.now / (30.0 * MINUTE)).floor() * 30.0 * MINUTE;
        SAMPLES
            .iter()
            .enumerate()
            .map(|(i, &(calendar, title, start, end, status, attendees, place))| {
                let start = base + f64::from(start) * MINUTE;
                let web = place.starts_with("https://");
                Event {
                    id: format!("sample-{i}|{start}"),
                    item_id: format!("sample-{i}"),
                    title: title.to_owned(),
                    start,
                    end: base + f64::from(end) * MINUTE,
                    all_day: false,
                    calendar: calendar.to_owned(),
                    status,
                    attendees,
                    account: Some("you@example.com".into()),
                    url: web.then(|| place.to_owned()),
                    location: (!web).then(|| place.to_owned()),
                    notes: Some("Quick sync on the launcher roadmap and what ships before the holidays.".into()),
                }
            })
            .collect()
    }
}

impl Calendars for SampleCalendar {
    fn access(&self) -> Access {
        Access::Granted
    }
    fn request(&self) -> OsResult<Access> {
        Ok(Access::Granted)
    }
    fn calendars(&self) -> OsResult<Vec<CalendarInfo>> {
        Ok(SAMPLE_CALENDARS
            .iter()
            .map(|&(id, title, color, source)| CalendarInfo { id: id.into(), title: title.into(), color: color.into(), source: source.into() })
            .collect())
    }
    fn events(&self, start: f64, end: f64) -> OsResult<Vec<Event>> {
        Ok(self.all().into_iter().filter(|e| e.end > start && e.start < end).collect())
    }
    fn attendees(&self, id: &str) -> OsResult<Vec<Attendee>> {
        let event = self.all().into_iter().find(|e| e.id == id).ok_or_else(|| OsError::Failed("This event is no longer available".into()))?;
        let names = ["Brian Okafor", "Maya Chen", "Sam Ortiz", "Jess Park", "Owen Hale", "Priya Nair"];
        Ok((0..event.attendees.min(6) as usize)
            .map(|i| {
                let me = i == 1 || event.attendees == 1;
                Attendee {
                    name: if me { "Alex Rivera".into() } else { names[i % names.len()].into() },
                    email: None,
                    status: if me { event.status } else { Status::Accepted },
                    organizer: i == 0,
                    me,
                }
            })
            .collect())
    }
    fn watch(&self, _: Box<dyn Fn() + Send + Sync>) -> OsResult<WatchHandle> {
        Ok(Box::new(()))
    }
}
