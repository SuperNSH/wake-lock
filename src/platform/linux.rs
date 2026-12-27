//! The Linux bridge. The display goes to the session: `org.freedesktop.ScreenSaver`, then
//! GNOME's session manager, then the desktop portal. Idle and sleep go to logind, to GNOME when
//! it runs, and to the portal where neither answers.

use std::{
    collections::HashMap,
    future::{Future, ready},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use zbus::{Connection, DBusError, OwnedFd, OwnedObjectPath, Variant, fdo, proxy};

use crate::{
    backend::{Backend, BackendFuture, LockId},
    error::{ErrorKind, WakeLockError},
    options::WakeLockOptions,
    platform::deadline::within,
};

const DEFAULT_REASON: &str = "User requested";
const DEFAULT_APP_NAME: &str = "nsh-wake-lock";
const DEFAULT_APP_REVERSE_DOMAIN: &str = "io.github.supernsh.wake-lock";

const CALL_BOUND: Duration = Duration::from_secs(5);
const RELEASE_HEADROOM: Duration = Duration::from_secs(1);

const INHIBIT_SUSPEND: u32 = 4;
const INHIBIT_IDLE: u32 = 8;

const SCREENSAVER_NAME: &str = "org.freedesktop.ScreenSaver";
const GNOME_NAME: &str = "org.gnome.SessionManager";
const PORTAL_NAME: &str = "org.freedesktop.portal.Desktop";
const LOGIND_NAME: &str = "org.freedesktop.login1";

const NOTHING_THERE: [&str; 5] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.UnknownInterface",
    "org.freedesktop.DBus.Error.UnknownMethod",
];
const SANDBOX_HIDES: &str = "org.freedesktop.DBus.Error.AccessDenied";

#[proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Manager {
    fn inhibit(&self, what: &str, who: &str, why: &str, mode: &str) -> zbus::Result<OwnedFd>;
}

#[proxy(assume_defaults = true)]
trait ScreenSaver {
    fn inhibit(&self, application_name: &str, reason_for_inhibit: &str) -> zbus::Result<u32>;

    fn un_inhibit(&self, cookie: u32) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.gnome.SessionManager",
    default_service = "org.gnome.SessionManager",
    default_path = "/org/gnome/SessionManager"
)]
trait SessionManager {
    fn inhibit(
        &self,
        app_id: &str,
        toplevel_xid: u32,
        reason: &str,
        flags: u32,
    ) -> zbus::Result<u32>;

    fn uninhibit(&self, cookie: u32) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.portal.Inhibit",
    default_service = "org.freedesktop.portal.Desktop",
    default_path = "/org/freedesktop/portal/desktop"
)]
trait PortalInhibit {
    fn inhibit(
        &self,
        window: &str,
        flags: u32,
        options: HashMap<&str, Variant<'_>>,
    ) -> zbus::Result<OwnedObjectPath>;
}

#[proxy(
    interface = "org.freedesktop.portal.Request",
    default_service = "org.freedesktop.portal.Desktop"
)]
trait PortalRequest {
    fn close(&self) -> zbus::Result<()>;
}

struct LinuxBackend {
    locks: Mutex<HashMap<LockId, HeldLock>>,
    next_id: AtomicU64,
}

pub(crate) fn backend() -> Arc<dyn Backend> {
    Arc::new(LinuxBackend {
        locks: Mutex::new(HashMap::new()),
        next_id: AtomicU64::new(0),
    })
}

enum Cookie {
    ScreenSaver(ScreenSaverProxy<'static>, u32),
    Gnome(SessionManagerProxy<'static>, u32),
    Portal(PortalRequestProxy<'static>),
}

impl Cookie {
    async fn release(self) -> Result<(), WakeLockError> {
        match self {
            Cookie::ScreenSaver(proxy, cookie) => bounded(proxy.un_inhibit(cookie)).await,
            Cookie::Gnome(proxy, cookie) => bounded(proxy.uninhibit(cookie)).await,
            Cookie::Portal(request) => bounded(request.close()).await,
        }
    }
}

#[derive(Default)]
struct HeldLock {
    cookies: Vec<Cookie>,
    inhibitors: Vec<OwnedFd>,
}

impl HeldLock {
    async fn release(self) -> Result<(), WakeLockError> {
        let mut answer = Ok(());
        for cookie in self.cookies {
            answer = answer.and(cookie.release().await);
        }
        answer
    }
}

async fn bounded<T, E>(call: impl Future<Output = Result<T, E>>) -> Result<T, WakeLockError> {
    within(CALL_BOUND, call)
        .await?
        .map_err(|_| WakeLockError::new(ErrorKind::Backend))
}

async fn offered<T>(
    call: impl Future<Output = zbus::Result<T>>,
    absent: impl FnOnce(&zbus::Error) -> bool,
) -> Result<Option<T>, WakeLockError> {
    match within(CALL_BOUND, call).await? {
        Ok(answer) => Ok(Some(answer)),
        Err(error) if absent(&error) => Ok(None),
        Err(_) => Err(WakeLockError::new(ErrorKind::Backend)),
    }
}

fn error_name(error: &zbus::Error) -> Option<String> {
    match error {
        zbus::Error::MethodError(name, ..) => Some(name.to_string()),
        zbus::Error::FDO(error) => Some(error.name().to_string()),
        _ => None,
    }
}

fn no_bus(error: &zbus::Error) -> bool {
    let io = match error {
        zbus::Error::InputOutput(io) => io,
        zbus::Error::Connection(io, _) => io,
        _ => return false,
    };
    matches!(
        io.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
    )
}

fn no_service(error: &zbus::Error) -> bool {
    error_name(error).is_some_and(|name| NOTHING_THERE.contains(&name.as_str()))
}

fn no_session_service(error: &zbus::Error) -> bool {
    no_service(error) || error_name(error).is_some_and(|name| name == SANDBOX_HIDES)
}

async fn session_bus() -> Result<Option<Connection>, WakeLockError> {
    offered(Connection::session(), no_bus).await
}

async fn system_bus() -> Result<Option<Connection>, WakeLockError> {
    offered(Connection::system(), no_bus).await
}

async fn screensaver(
    conn: &Connection,
    app: &str,
    reason: &str,
) -> Result<Option<Cookie>, WakeLockError> {
    let proxy = bounded(ScreenSaverProxy::new(conn)).await?;
    let cookie = offered(proxy.inhibit(app, reason), no_session_service).await?;
    Ok(cookie.map(|cookie| Cookie::ScreenSaver(proxy, cookie)))
}

async fn gnome(
    conn: &Connection,
    app: &str,
    reason: &str,
    flags: u32,
) -> Result<Option<Cookie>, WakeLockError> {
    let proxy = bounded(SessionManagerProxy::new(conn)).await?;
    let cookie = offered(proxy.inhibit(app, 0, reason, flags), no_session_service).await?;
    Ok(cookie.map(|cookie| Cookie::Gnome(proxy, cookie)))
}

async fn portal(
    conn: &Connection,
    reason: &str,
    flags: u32,
) -> Result<Option<Cookie>, WakeLockError> {
    let inhibit = bounded(PortalInhibitProxy::new(conn)).await?;
    let options = HashMap::from([("reason", Variant::from(reason))]);
    let Some(handle) = offered(inhibit.inhibit("", flags, options), no_session_service).await?
    else {
        return Ok(None);
    };
    let request = bounded(PortalRequestProxy::builder(conn).path(handle).build()).await?;
    Ok(Some(Cookie::Portal(request)))
}

async fn inhibit_display(app: &str, reason: &str) -> Result<Cookie, WakeLockError> {
    let not_supported = || WakeLockError::new(ErrorKind::NotSupported);
    let conn = session_bus().await?.ok_or_else(not_supported)?;
    if let Some(cookie) = screensaver(&conn, app, reason).await? {
        return Ok(cookie);
    }
    if let Some(cookie) = gnome(&conn, app, reason, INHIBIT_IDLE).await? {
        return Ok(cookie);
    }
    portal(&conn, reason, INHIBIT_IDLE)
        .await?
        .ok_or_else(not_supported)
}

async fn inhibit_logind(
    held: &mut HeldLock,
    options: &WakeLockOptions,
    why: &str,
) -> Result<bool, WakeLockError> {
    let Some(conn) = system_bus().await? else {
        return Ok(false);
    };
    let manager = bounded(ManagerProxy::new(&conn)).await?;
    let who = options.app_name.as_deref().unwrap_or(DEFAULT_APP_NAME);
    for (wanted, what) in [(options.idle, "idle"), (options.sleep, "sleep")] {
        if wanted {
            let Some(fd) = offered(manager.inhibit(what, who, why, "block"), no_service).await?
            else {
                return Ok(false);
            };
            held.inhibitors.push(fd);
        }
    }
    Ok(true)
}

async fn inhibit_suspend(
    held: &mut HeldLock,
    options: &WakeLockOptions,
    app: &str,
    reason: &str,
) -> Result<(), WakeLockError> {
    let logind = inhibit_logind(held, options, reason).await?;
    let session = session_bus().await;
    let session = if logind {
        session.ok().flatten()
    } else {
        session?
    };
    let Some(conn) = session else {
        return if logind {
            Ok(())
        } else {
            Err(WakeLockError::new(ErrorKind::NotSupported))
        };
    };
    if let Some(cookie) = gnome(&conn, app, reason, INHIBIT_SUSPEND).await? {
        held.cookies.push(cookie);
    } else if !logind {
        let cookie = portal(&conn, reason, INHIBIT_SUSPEND)
            .await?
            .ok_or_else(|| WakeLockError::new(ErrorKind::NotSupported))?;
        held.cookies.push(cookie);
    }
    Ok(())
}

async fn take_inhibits(
    held: &mut HeldLock,
    options: &WakeLockOptions,
) -> Result<(), WakeLockError> {
    let app = options
        .app_reverse_domain
        .as_deref()
        .unwrap_or(DEFAULT_APP_REVERSE_DOMAIN);
    let reason = options.reason.as_deref().unwrap_or(DEFAULT_REASON);
    if options.display {
        held.cookies.push(inhibit_display(app, reason).await?);
    }
    if options.idle || options.sleep {
        inhibit_suspend(held, options, app, reason).await?;
    }
    Ok(())
}

async fn acquire_inhibits(options: &WakeLockOptions) -> Result<HeldLock, WakeLockError> {
    let mut held = HeldLock::default();
    match take_inhibits(&mut held, options).await {
        Ok(()) => Ok(held),
        Err(error) => {
            let _ = held.release().await;
            Err(error)
        }
    }
}

async fn provides(conn: &Connection, names: &[&str]) -> Result<bool, WakeLockError> {
    let bus = bounded(fdo::DBusProxy::new(conn)).await?;
    let activatable = bounded(bus.list_activatable_names()).await?;
    for &name in names {
        if activatable.iter().any(|other| other.as_str() == name) {
            return Ok(true);
        }
        let name = name
            .try_into()
            .map_err(|_| WakeLockError::new(ErrorKind::Backend))?;
        if bounded(bus.name_has_owner(name)).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn release_elsewhere(held: HeldLock) -> Result<(), WakeLockError> {
    if held.cookies.is_empty() {
        return Ok(());
    }
    let calls = u32::try_from(held.cookies.len()).unwrap_or(u32::MAX);
    let bound = CALL_BOUND.saturating_mul(calls) + RELEASE_HEADROOM;
    let (sender, receiver) = mpsc::channel();
    // why: zbus::block_on panics inside another block_on, which a Drop in async code is.
    thread::Builder::new()
        .name("nsh-wake-lock-release".to_owned())
        .spawn(move || {
            let _ = sender.send(zbus::block_on(held.release()));
        })
        .map_err(|_| WakeLockError::new(ErrorKind::Backend))?;
    match receiver.recv_timeout(bound) {
        Ok(answer) => answer,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(WakeLockError::new(ErrorKind::Timeout)),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(WakeLockError::new(ErrorKind::Backend)),
    }
}

impl LinuxBackend {
    fn locks(&self) -> MutexGuard<'_, HashMap<LockId, HeldLock>> {
        self.locks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Backend for LinuxBackend {
    fn is_supported(&self) -> BackendFuture<'_, Result<bool, WakeLockError>> {
        Box::pin(async {
            if let Some(conn) = session_bus().await?
                && provides(&conn, &[SCREENSAVER_NAME, GNOME_NAME, PORTAL_NAME]).await?
            {
                return Ok(true);
            }
            match system_bus().await? {
                Some(conn) => provides(&conn, &[LOGIND_NAME]).await,
                None => Ok(false),
            }
        })
    }

    fn acquire(
        &self,
        options: &WakeLockOptions,
    ) -> BackendFuture<'_, Result<LockId, WakeLockError>> {
        let options = options.clone();
        Box::pin(async move {
            let held = acquire_inhibits(&options).await?;
            let id = LockId::new(self.next_id.fetch_add(1, Ordering::Relaxed));
            self.locks().insert(id, held);
            Ok(id)
        })
    }

    fn release(&self, id: LockId) -> Result<(), WakeLockError> {
        let Some(held) = self.locks().remove(&id) else {
            return Err(WakeLockError::new(ErrorKind::NotAcquired));
        };
        release_elsewhere(held)
    }

    fn is_active(&self) -> BackendFuture<'_, Result<bool, WakeLockError>> {
        let active = !self.locks().is_empty();
        Box::pin(ready(Ok::<bool, WakeLockError>(active)))
    }
}
