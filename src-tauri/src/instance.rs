//! One mixer per session.
//!
//! Two engines would both publish `lm.*` nodes under the same names, and apps
//! would stay on the first while the visible faders drive the second. So the
//! first process listens on a socket, and later launches ask it to show its
//! window and exit. The socket is in Linux's abstract namespace: binding is
//! atomic and the kernel drops it when the process dies, so a crash can never
//! leave a stale lock behind.

use std::io::{self, Read, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::time::{Duration, Instant};

const ACK: u8 = b'k';
const MAX_REQUEST: u64 = 4096;

pub enum Instance {
    /// We are the only mixer; pass the listener to [`serve`].
    First(UnixListener),
    /// A running mixer handled the launch; exit.
    AlreadyRunning,
}

#[derive(Debug, PartialEq)]
pub struct Request {
    /// False for a `--minimized` launch, which only wants a mixer running.
    pub show: bool,
    /// Wayland activation token, so the compositor lets the window take focus.
    pub token: Option<String>,
}

/// The runtime directory is per user, so it keeps sessions apart.
pub fn session_name() -> String {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    format!("linuxmeeter:{dir}")
}

/// Claim the name, or hand the request to whoever holds it. If the holder goes
/// away without answering (it was quitting), take over instead.
pub fn acquire(name: &str, req: &Request, timeout: Duration) -> io::Result<Instance> {
    let addr = SocketAddr::from_abstract_name(name)?;
    let deadline = Instant::now() + timeout;
    loop {
        match UnixListener::bind_addr(&addr) {
            Ok(l) => return Ok(Instance::First(l)),
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => {}
            Err(e) => return Err(e),
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "running mixer did not answer"));
        }
        if ask(&addr, req, left).unwrap_or(false) {
            return Ok(Instance::AlreadyRunning);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn ask(addr: &SocketAddr, req: &Request, timeout: Duration) -> io::Result<bool> {
    let mut s = UnixStream::connect_addr(addr)?;
    s.set_read_timeout(Some(timeout))?;
    let verb = if req.show { "show" } else { "ping" };
    write!(s, "{verb} {}", req.token.as_deref().unwrap_or(""))?;
    s.shutdown(std::net::Shutdown::Write)?;
    let mut b = [0u8];
    Ok(s.read(&mut b)? == 1 && b[0] == ACK)
}

/// Answer later launches. `handle` must call [`Reply::done`] once it has acted;
/// dropping the reply tells the launcher that nobody did.
pub fn serve(listener: UnixListener, handle: impl Fn(Request, Reply) + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new().name("lm-instance".into()).spawn(move || {
        for mut s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let mut msg = String::new();
            if (&mut s).take(MAX_REQUEST).read_to_string(&mut msg).is_err() {
                continue;
            }
            if let Some(req) = parse(&msg) {
                handle(req, Reply(s));
            }
        }
    })?;
    Ok(())
}

fn parse(msg: &str) -> Option<Request> {
    let (verb, token) = msg.split_once(' ')?;
    let show = match verb {
        "show" => true,
        "ping" => false,
        _ => return None,
    };
    let token = (!token.is_empty() && !token.contains('\0')).then(|| token.to_string());
    Some(Request { show, token })
}

pub struct Reply(UnixStream);

impl Reply {
    pub fn done(mut self) {
        let _ = self.0.write_all(&[ACK]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const T: Duration = Duration::from_secs(3);

    fn name(t: &str) -> String {
        format!("linuxmeeter-test:{}:{t}", std::process::id())
    }
    fn req(show: bool, token: Option<&str>) -> Request {
        Request { show, token: token.map(Into::into) }
    }
    fn first(n: &str) -> UnixListener {
        match acquire(n, &req(true, None), T).unwrap() {
            Instance::First(l) => l,
            Instance::AlreadyRunning => panic!("name already held"),
        }
    }

    #[test]
    fn later_launches_reach_the_first() {
        let n = name("reach");
        let (tx, rx) = mpsc::channel();
        serve(first(&n), move |r, reply| {
            tx.send(r).unwrap();
            reply.done();
        })
        .unwrap();
        for r in [req(true, Some("tok-1")), req(false, None)] {
            assert!(matches!(acquire(&n, &r, T).unwrap(), Instance::AlreadyRunning));
            assert_eq!(rx.recv().unwrap(), r);
        }
    }

    #[test]
    fn launch_during_startup_waits_for_the_first() {
        let n = name("startup");
        let l = first(&n);
        let n2 = n.clone();
        let second = std::thread::spawn(move || acquire(&n2, &req(true, None), T).unwrap());
        std::thread::sleep(Duration::from_millis(300));
        serve(l, |_, reply| reply.done()).unwrap();
        assert!(matches!(second.join().unwrap(), Instance::AlreadyRunning));
    }

    #[test]
    fn takes_over_when_the_first_quits_without_answering() {
        let n = name("quit");
        let l = first(&n);
        let n2 = n.clone();
        let second = std::thread::spawn(move || acquire(&n2, &req(true, None), T).unwrap());
        std::thread::sleep(Duration::from_millis(200));
        drop(l);
        assert!(matches!(second.join().unwrap(), Instance::First(_)));
    }

    #[test]
    fn a_hung_first_is_an_error_not_a_second_mixer() {
        let n = name("hung");
        let _l = first(&n);
        assert!(acquire(&n, &req(true, None), Duration::from_millis(300)).is_err());
    }
}
