//! The `Calendar` service: `rycast_os::calendar` read on a worker thread and handed to plugins
//! as the contract's `CalendarInfo`, `CalendarEvent` and `CalendarAttendee`. Read-only; a
//! plugin that wants to act on an event opens it (`Open.Url("ical://ekevent/…")`).

use rycast_os::Os;
use rycast_os::calendar::{Access, Attendee, CalendarInfo, Event};
use rycast_plugin_runtime::{Call, Data};
use rycast_plugin_spec::Method;

use super::engines::EngineEvent;
use crate::shell::core::Msg;

type Job = Box<dyn FnOnce() -> Result<Data, String> + Send>;

fn map(fields: impl IntoIterator<Item = (&'static str, Data)>) -> Data {
    Data::Map(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn opt(s: Option<String>) -> Data {
    s.map_or(Data::Nil, Data::String)
}

fn calendar(c: CalendarInfo) -> Data {
    map([("id", Data::String(c.id)), ("title", Data::String(c.title)), ("color", Data::String(c.color)), ("source", Data::String(c.source))])
}

fn event(e: Event) -> Data {
    map([
        ("id", Data::String(e.id)),
        ("itemId", Data::String(e.item_id)),
        ("title", Data::String(e.title)),
        ("start", Data::Number(e.start)),
        ("end", Data::Number(e.end)),
        ("allDay", Data::Bool(e.all_day)),
        ("calendar", Data::String(e.calendar)),
        ("status", Data::String(e.status.name().to_owned())),
        ("attendees", Data::Integer(e.attendees.into())),
        ("account", opt(e.account)),
        ("url", opt(e.url)),
        ("location", opt(e.location)),
        ("notes", opt(e.notes)),
    ])
}

fn attendee(a: Attendee) -> Data {
    map([
        ("name", Data::String(a.name)),
        ("email", opt(a.email)),
        ("status", Data::String(a.status.name().to_owned())),
        ("organizer", Data::Bool(a.organizer)),
        ("me", Data::Bool(a.me)),
    ])
}

/// The worker-thread job for one `Calendar` call. A grant tells the app (`inbox`), which starts
/// watching for changes and runs plugins' calendar tasks.
pub fn job(os: &Os, inbox: &crate::shell::core::Inbox, call: &Call) -> Job {
    let cal = os.calendar.clone();
    let num = |i: usize| call.args.get(i).and_then(Data::as_f64).unwrap_or_default();
    let err = |e: rycast_os::OsError| e.to_string();
    match call.method {
        Method::CalendarRequestAccess => {
            let inbox = inbox.clone();
            Box::new(move || {
                let before = cal.access();
                let after = cal.request().map_err(err)?;
                if before != after && after == Access::Granted {
                    inbox.send(Msg::Engine(EngineEvent::Task(super::tasks::sources::Source::Calendar)));
                }
                Ok(Data::String(after.name().to_owned()))
            })
        }
        Method::CalendarCalendars => Box::new(move || Ok(Data::List(cal.calendars().map_err(err)?.into_iter().map(calendar).collect()))),
        Method::CalendarEvents => {
            let (start, end) = (num(0), num(1));
            Box::new(move || Ok(Data::List(cal.events(start, end).map_err(err)?.into_iter().map(event).collect())))
        }
        Method::CalendarAttendees => {
            let id = call.args.first().and_then(Data::as_str).unwrap_or_default().to_owned();
            Box::new(move || Ok(Data::List(cal.attendees(&id).map_err(err)?.into_iter().map(attendee).collect())))
        }
        _ => Box::new(move || Ok(Data::String(cal.access().name().to_owned()))),
    }
}
