#![cfg(target_os = "linux")]

use std::{
    collections::HashMap,
    io::{PipeReader, Read, pipe},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

use nsh_wake_lock::{WakeLock, WakeLockOptions};
use zbus::{
    Connection,
    connection::Builder,
    fdo, interface,
    object_server::Interface,
    zvariant::{OwnedFd, OwnedObjectPath, OwnedValue},
};

const SCREENSAVER: (&str, &str) = (
    "org.freedesktop.ScreenSaver",
    "/org/freedesktop/ScreenSaver",
);
const GNOME: (&str, &str) = ("org.gnome.SessionManager", "/org/gnome/SessionManager");
const PORTAL: (&str, &str) = (
    "org.freedesktop.portal.Desktop",
    "/org/freedesktop/portal/desktop",
);
const LOGIND: (&str, &str) = ("org.freedesktop.login1", "/org/freedesktop/login1");
const REQUEST: &str = "/org/freedesktop/portal/desktop/request/nsh/1";

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    fn push(&self, entry: String) {
        self.0.lock().unwrap().push(entry);
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct ScreenSaver(Log);

#[interface(name = "org.freedesktop.ScreenSaver")]
impl ScreenSaver {
    fn inhibit(&self, _application: &str, reason: &str) -> u32 {
        self.0.push(format!("screensaver inhibit {reason}"));
        7
    }

    fn un_inhibit(&self, cookie: u32) {
        self.0.push(format!("screensaver uninhibit {cookie}"));
    }
}

struct Gnome(Log);

#[interface(name = "org.gnome.SessionManager")]
impl Gnome {
    fn inhibit(&self, _app_id: &str, _xid: u32, reason: &str, flags: u32) -> u32 {
        self.0.push(format!("gnome inhibit {flags} {reason}"));
        9
    }

    fn uninhibit(&self, cookie: u32) {
        self.0.push(format!("gnome uninhibit {cookie}"));
    }
}

struct Portal(Log);

#[interface(name = "org.freedesktop.portal.Inhibit")]
impl Portal {
    fn inhibit(
        &self,
        _window: &str,
        flags: u32,
        options: HashMap<String, OwnedValue>,
    ) -> OwnedObjectPath {
        let reason = options
            .get("reason")
            .and_then(|value| <&str>::try_from(value).ok())
            .unwrap_or_default();
        self.0.push(format!("portal inhibit {flags} {reason}"));
        OwnedObjectPath::try_from(REQUEST).unwrap()
    }
}

struct Request(Log);

#[interface(name = "org.freedesktop.portal.Request")]
impl Request {
    fn close(&self) {
        self.0.push("portal close".to_owned());
    }
}

#[derive(Clone, Default)]
struct Fds(Arc<Mutex<Vec<PipeReader>>>);

impl Fds {
    fn all_closed(&self) -> bool {
        let readers = std::mem::take(&mut *self.0.lock().unwrap());
        readers.into_iter().all(|mut reader| {
            let (sender, receiver) = mpsc::channel();
            thread::spawn(move || {
                let _ = reader.read_to_end(&mut Vec::new());
                let _ = sender.send(());
            });
            receiver.recv_timeout(Duration::from_secs(5)).is_ok()
        })
    }
}

struct Logind {
    log: Log,
    fds: Fds,
    deny: &'static str,
}

#[interface(name = "org.freedesktop.login1.Manager")]
impl Logind {
    fn inhibit(&self, what: &str, _who: &str, why: &str, mode: &str) -> fdo::Result<OwnedFd> {
        if what == self.deny {
            return Err(fdo::Error::AccessDenied("denied".to_owned()));
        }
        self.log.push(format!("logind {what} {mode} {why}"));
        let (reader, writer) = pipe().map_err(|error| fdo::Error::Failed(error.to_string()))?;
        self.fds.0.lock().unwrap().push(reader);
        Ok(OwnedFd::from(std::os::fd::OwnedFd::from(writer)))
    }
}

struct Service {
    connection: Connection,
    name: &'static str,
}

impl Service {
    fn start<I: Interface>(
        bus: zbus::Result<Builder<'static>>,
        (name, path): (&'static str, &'static str),
        interface: I,
    ) -> Self {
        let connection =
            zbus::block_on(async { bus?.serve_at(path, interface)?.name(name)?.build().await })
                .expect("a mock service starts");
        Self { connection, name }
    }

    fn portal(log: &Log) -> Self {
        let service = Self::start(Builder::session(), PORTAL, Portal(log.clone()));
        zbus::block_on(
            service
                .connection
                .object_server()
                .at(REQUEST, Request(log.clone())),
        )
        .expect("the request object is served");
        service
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = zbus::block_on(self.connection.release_name(self.name));
    }
}

fn options(display: bool, idle: bool, sleep: bool) -> WakeLockOptions {
    let mut options = WakeLockOptions::default();
    options.display = display;
    options.idle = idle;
    options.sleep = sleep;
    options.reason = Some("why".to_owned());
    options
}

fn acquire_and_release(options: &WakeLockOptions) -> Result<(), &'static str> {
    zbus::block_on(WakeLock::new().acquire(options))
        .and_then(|guard| guard.release())
        .map_err(|error| error.code())
}

fn logind(log: &Log, fds: &Fds, deny: &'static str) -> Service {
    let manager = Logind {
        log: log.clone(),
        fds: fds.clone(),
        deny,
    };
    Service::start(Builder::system(), LOGIND, manager)
}

#[test]
#[ignore = "needs two private buses"]
fn the_screensaver_holds_the_display() {
    let log = Log::default();
    let _screensaver = Service::start(Builder::session(), SCREENSAVER, ScreenSaver(log.clone()));
    assert_eq!(acquire_and_release(&options(true, false, false)), Ok(()));
    assert_eq!(
        log.take(),
        ["screensaver inhibit why", "screensaver uninhibit 7"]
    );
}

#[test]
#[ignore = "needs two private buses"]
fn gnome_holds_the_display_without_a_screensaver() {
    let log = Log::default();
    let _gnome = Service::start(Builder::session(), GNOME, Gnome(log.clone()));
    assert_eq!(acquire_and_release(&options(true, false, false)), Ok(()));
    assert_eq!(log.take(), ["gnome inhibit 8 why", "gnome uninhibit 9"]);
}

#[test]
#[ignore = "needs two private buses"]
fn the_portal_holds_the_display_without_a_screensaver() {
    let log = Log::default();
    let _portal = Service::portal(&log);
    assert_eq!(acquire_and_release(&options(true, false, false)), Ok(()));
    assert_eq!(log.take(), ["portal inhibit 8 why", "portal close"]);
}

#[test]
#[ignore = "needs two private buses"]
fn idle_and_sleep_also_tell_gnome_not_to_suspend() {
    for (idle, what) in [(true, "idle"), (false, "sleep")] {
        let (log, fds) = (Log::default(), Fds::default());
        let _logind = logind(&log, &fds, "");
        let _gnome = Service::start(Builder::session(), GNOME, Gnome(log.clone()));
        assert_eq!(acquire_and_release(&options(false, idle, !idle)), Ok(()));
        assert_eq!(
            log.take(),
            [
                format!("logind {what} block why"),
                "gnome inhibit 4 why".to_owned(),
                "gnome uninhibit 9".to_owned(),
            ]
        );
        assert!(fds.all_closed(), "the {what} inhibitor fd stayed open");
    }
}

#[test]
#[ignore = "needs two private buses"]
fn the_portal_covers_idle_and_sleep_without_logind() {
    let log = Log::default();
    let _portal = Service::portal(&log);
    assert_eq!(acquire_and_release(&options(false, true, true)), Ok(()));
    assert_eq!(log.take(), ["portal inhibit 4 why", "portal close"]);
}

#[test]
#[ignore = "needs two private buses"]
fn a_session_with_no_service_is_not_supported() {
    assert_eq!(zbus::block_on(WakeLock::new().is_supported()), Ok(false));
    for options in [
        options(true, false, false),
        options(false, true, false),
        options(false, false, true),
    ] {
        assert_eq!(
            acquire_and_release(&options),
            Err("ERR_WAKE_LOCK_NOT_SUPPORTED")
        );
    }
}

#[test]
#[ignore = "needs two private buses"]
fn one_service_is_enough_to_be_supported() {
    let _screensaver = Service::start(Builder::session(), SCREENSAVER, ScreenSaver(Log::default()));
    assert_eq!(zbus::block_on(WakeLock::new().is_supported()), Ok(true));
}

#[test]
#[ignore = "needs two private buses"]
fn a_denied_inhibitor_gives_back_what_was_taken() {
    let (log, fds) = (Log::default(), Fds::default());
    let _screensaver = Service::start(Builder::session(), SCREENSAVER, ScreenSaver(log.clone()));
    let _logind = logind(&log, &fds, "sleep");
    assert_eq!(
        acquire_and_release(&options(true, true, true)),
        Err("ERR_WAKE_LOCK_BACKEND")
    );
    assert!(log.take().contains(&"screensaver uninhibit 7".to_owned()));
    assert!(fds.all_closed(), "the idle inhibitor fd stayed open");
}
