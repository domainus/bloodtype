//! Calendars on EventKit, after Tinycast's `CalendarStore.swift`
//! (`Tinycast/Features/Calendar/Service/`). `EKEventStore` isn't `Send`, so one worker thread
//! owns the store and every read runs there; it is built on first use (a Mac that never opens a
//! calendar never loads EventKit) and rebuilt after a grant (a store made before it never sees
//! the calendars). Changes arrive as `EKEventStoreChangedNotification`, plus the Mac waking.

use std::ptr::NonNull;
use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObjectProtocol, ProtocolObject};
use objc2::sel;
use objc2_app_kit::{NSColorSpace, NSWorkspace, NSWorkspaceDidWakeNotification};
use objc2_event_kit::{
    EKAuthorizationStatus, EKCalendar, EKEntityType, EKEvent, EKEventStatus, EKEventStore, EKEventStoreChangedNotification, EKParticipant,
    EKParticipantStatus,
};
use objc2_foundation::{NSArray, NSDate, NSError, NSNotification, NSNotificationCenter, NSOperationQueue};

use crate::calendar::{Access, Attendee, CalendarInfo, Calendars, Event, Status, WatchHandle};
use crate::{OsError, OsResult};

type Job = Box<dyn FnOnce(&EKEventStore) + Send>;

pub struct EventKit {
    /// The worker that owns the store, once started.
    worker: Mutex<Option<mpsc::Sender<Job>>>,
}

impl EventKit {
    pub fn new() -> Self {
        Self { worker: Mutex::new(None) }
    }

    /// Runs `read` on the store's thread and waits for it.
    fn with<T: Send + 'static>(&self, read: impl FnOnce(&EKEventStore) -> T + Send + 'static) -> OsResult<T> {
        if access() != Access::Granted {
            return Err(denied());
        }
        let (tx, rx) = mpsc::channel();
        let job: Job = Box::new(move |store| {
            tx.send(read(store)).ok();
        });
        let mut worker = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        let sender = match worker.as_ref() {
            Some(s) => s.clone(),
            None => {
                let (s, jobs) = mpsc::channel::<Job>();
                std::thread::Builder::new().name("rycast-calendar".into()).spawn(move || {
                    // SAFETY: a plain allocation of EventKit's store, owned by this thread alone.
                    let store = unsafe { EKEventStore::new() };
                    for job in jobs {
                        job(&store);
                    }
                })?;
                *worker = Some(s.clone());
                s
            }
        };
        drop(worker);
        sender.send(job).map_err(|_| OsError::Failed("the calendar reader stopped".into()))?;
        rx.recv().map_err(|_| OsError::Failed("the calendar reader stopped".into()))
    }
}

fn denied() -> OsError {
    OsError::Denied("Rycast can't read your calendars. Allow it in System Settings → Privacy & Security → Calendars.".into())
}

fn access() -> Access {
    // SAFETY: a class method taking a plain enum.
    let status = unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) };
    match status {
        EKAuthorizationStatus::FullAccess => Access::Granted,
        EKAuthorizationStatus::NotDetermined => Access::NotDetermined,
        // Write-only access can add events but read none.
        _ => Access::Denied,
    }
}

fn millis(date: &NSDate) -> f64 {
    date.timeIntervalSince1970() * 1000.0
}

fn date(ms: f64) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(ms / 1000.0)
}

/// `#rrggbb` in sRGB.
fn hex(calendar: &EKCalendar) -> String {
    // SAFETY: reading a calendar's colour.
    let color = unsafe { calendar.color() };
    let Some(c) = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) else { return "#8E8E93".into() };
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(c.redComponent()), byte(c.greenComponent()), byte(c.blueComponent()))
}

fn status(s: EKParticipantStatus) -> Status {
    match s {
        EKParticipantStatus::Accepted => Status::Accepted,
        EKParticipantStatus::Tentative => Status::Tentative,
        EKParticipantStatus::Declined => Status::Declined,
        _ => Status::Pending,
    }
}

/// A participant's address, out of its `mailto:` URL. EventKit's participant URLs are opaque
/// (their `path` is empty), so Tinycast reads the absolute string too.
fn address(p: &EKParticipant) -> Option<String> {
    // SAFETY: reading a participant's URL.
    let url = unsafe { p.URL() };
    let text = url.absoluteString()?.to_string();
    let addr = text.strip_prefix("mailto:")?;
    let decoded = percent_decode(addr);
    decoded.contains('@').then_some(decoded)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], bytes.get(i + 1..i + 3)) {
            (b'%', Some(h)) if std::str::from_utf8(h).ok().and_then(|h| u8::from_str_radix(h, 16).ok()).is_some() => {
                out.push(u8::from_str_radix(std::str::from_utf8(h).unwrap_or("00"), 16).unwrap_or(0));
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The id of one occurrence: a recurring series shares one event id (Tinycast's
/// `occurrenceID`).
fn occurrence(e: &EKEvent, start: f64) -> String {
    // SAFETY: reading identifiers.
    let id = unsafe { e.eventIdentifier() }.map_or_else(|| unsafe { e.calendarItemIdentifier() }.to_string(), |i| i.to_string());
    format!("{id}|{start}")
}

fn event(e: &EKEvent) -> Option<Event> {
    // SAFETY: reading properties of an event the store returned.
    unsafe {
        // A cancelled event isn't happening, so it never leaves here.
        if e.status() == EKEventStatus::Canceled {
            return None;
        }
        let calendar = e.calendar()?;
        let start = millis(&e.startDate());
        let attendees = e.attendees().map(|a| a.to_vec()).unwrap_or_default();
        let me = attendees.iter().find(|p| p.isCurrentUser());
        let organizer = e.organizer();
        let mine = organizer.as_ref().is_some_and(|o| o.isCurrentUser());
        let status = match (me, mine, attendees.is_empty()) {
            (_, true, _) => Status::Organizer,
            (Some(p), false, _) => status(p.participantStatus()),
            (None, false, true) => Status::None,
            (None, false, false) => Status::Pending,
        };
        let account = me.map(|p| address(p)).or_else(|| organizer.as_ref().map(|o| address(o))).flatten();
        Some(Event {
            id: occurrence(e, start),
            item_id: e.calendarItemIdentifier().to_string(),
            title: e.title().to_string(),
            start,
            end: millis(&e.endDate()),
            all_day: e.isAllDay(),
            calendar: calendar.calendarIdentifier().to_string(),
            status,
            attendees: attendees.len() as u32,
            account,
            url: e.URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()),
            location: e.location().map(|s| s.to_string()).filter(|s| !s.is_empty()),
            notes: e.notes().map(|s| s.to_string()).filter(|s| !s.is_empty()),
        })
    }
}

fn query(store: &EKEventStore, start: f64, end: f64, calendars: Option<&NSArray<EKCalendar>>) -> Vec<Retained<EKEvent>> {
    // SAFETY: the store's own predicate and query; the predicate expands recurrence itself.
    unsafe {
        let predicate = store.predicateForEventsWithStartDate_endDate_calendars(&date(start), &date(end), calendars);
        store.eventsMatchingPredicate(&predicate).to_vec()
    }
}

/// Observers that stop when dropped.
pub(crate) struct Observers(pub(crate) Vec<(Retained<NSNotificationCenter>, Retained<ProtocolObject<dyn NSObjectProtocol>>)>);

// SAFETY: the tokens are only handed back to their notification centers, which are thread-safe.
unsafe impl Send for Observers {}

impl Drop for Observers {
    fn drop(&mut self) {
        for (center, token) in &self.0 {
            // SAFETY: removing a token this center returned.
            unsafe { center.removeObserver(token.as_ref()) };
        }
    }
}

impl Calendars for EventKit {
    fn access(&self) -> Access {
        access()
    }

    fn request(&self) -> OsResult<Access> {
        if access() != Access::NotDetermined {
            return Ok(access());
        }
        let (tx, rx) = mpsc::channel();
        let done = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            tx.send(granted.as_bool()).ok();
        });
        // SAFETY: a fresh store asking for access; the block outlives the call (EventKit copies it).
        unsafe {
            let store = EKEventStore::new();
            let handler = RcBlock::as_ptr(&done);
            // macOS 14 split access into full and write-only; 13 has only the older call.
            if store.respondsToSelector(sel!(requestFullAccessToEventsWithCompletion:)) {
                store.requestFullAccessToEventsWithCompletion(handler);
            } else {
                #[allow(deprecated)]
                store.requestAccessToEntityType_completion(EKEntityType::Event, handler);
            }
        }
        let granted = rx.recv().unwrap_or(false);
        // A store built before the grant never sees the new calendars.
        if granted {
            self.worker.lock().unwrap_or_else(PoisonError::into_inner).take();
        }
        Ok(access())
    }

    fn calendars(&self) -> OsResult<Vec<CalendarInfo>> {
        self.with(|store| {
            // SAFETY: reading the store's calendars.
            let all = unsafe { store.calendarsForEntityType(EKEntityType::Event) };
            let mut list: Vec<CalendarInfo> = all
                .iter()
                .map(|c| CalendarInfo {
                    // SAFETY: reading a calendar's identifier, title and account.
                    id: unsafe { c.calendarIdentifier() }.to_string(),
                    title: unsafe { c.title() }.to_string(),
                    color: hex(&c),
                    source: unsafe { c.source() }.map(|s| unsafe { s.title() }.to_string()).unwrap_or_default(),
                })
                .collect();
            list.sort_by_key(|c| c.title.to_lowercase());
            list
        })
    }

    fn events(&self, start: f64, end: f64) -> OsResult<Vec<Event>> {
        self.with(move |store| {
            let mut events: Vec<Event> = query(store, start, end, None).iter().filter_map(|e| event(e)).collect();
            events.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
            events
        })
    }

    fn attendees(&self, id: &str) -> OsResult<Vec<Attendee>> {
        let id = id.to_owned();
        let start: f64 = id.rsplit('|').next().and_then(|s| s.parse().ok()).ok_or_else(|| OsError::Failed(format!("no event `{id}`")))?;
        self.with(move |store| {
            // Only this occurrence's window, padded so a zero-length event is inside its own.
            let found = query(store, start, start + 1000.0, None).into_iter().find(|e| occurrence(e, start) == id);
            let Some(e) = found else { return Err(OsError::Failed("This event is no longer available".into())) };
            // SAFETY: reading an event's participants.
            unsafe {
                let organizer = e.organizer();
                let organizer_url = organizer.as_ref().map(|o| o.URL());
                let mut people: Vec<Attendee> = e
                    .attendees()
                    .map(|a| a.to_vec())
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|p| {
                        let email = address(p);
                        let name = p.name().map(|n| n.to_string()).or_else(|| email.clone())?;
                        Some(Attendee {
                            name,
                            email,
                            status: status(p.participantStatus()),
                            organizer: organizer_url.as_ref().is_some_and(|u| u.isEqual(Some(&p.URL()))),
                            me: p.isCurrentUser(),
                        })
                    })
                    .collect();
                // The organizer leads; everyone else keeps the invite's order.
                people.sort_by_key(|a| !a.organizer);
                Ok(people)
            }
        })?
    }

    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) -> OsResult<WatchHandle> {
        // A store must be alive for EventKit to post its changes.
        self.with(|_| ())?;
        let changed = std::sync::Arc::new(changed);
        let block = |f: std::sync::Arc<Box<dyn Fn() + Send + Sync>>| RcBlock::new(move |_: NonNull<NSNotification>| f());
        // SAFETY: observers on the main queue for two system notifications; the tokens are
        // removed when the handle drops.
        unsafe {
            let main = NSOperationQueue::mainQueue();
            let center = NSNotificationCenter::defaultCenter();
            let store = center.addObserverForName_object_queue_usingBlock(Some(EKEventStoreChangedNotification), None, Some(&main), &block(changed.clone()));
            let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
            let wake = workspace.addObserverForName_object_queue_usingBlock(Some(NSWorkspaceDidWakeNotification), None, Some(&main), &block(changed));
            Ok(Box::new(Observers(vec![(center, store), (workspace, wake)])))
        }
    }
}
