//! Plugin racks: VST3 (and VST2, LV2, LADSPA, CLAP…) through Carla.
//!
//! PipeWire's filter-chain cannot host VST3, so a strip or bus with FX on gets
//! its own `carla-rack` process: one JACK client (PipeWire's JACK layer makes
//! it an ordinary node) named after the strip, `lm.fx.s1`, with two audio
//! inputs and two outputs. The engine routes through it like any other node
//! (`Engine::sync_routes`), and bypasses it whenever it is missing.
//!
//! We start Carla as its session manager, speaking just enough of the NSM
//! protocol (OSC over UDP on localhost, one socket per rack) to:
//! - name the JACK client and the project file (`open`),
//! - start with the window hidden, and show it on demand (`optional-gui`);
//!   closing the window then only hides it, so audio keeps flowing,
//! - save the rack whenever its window is hidden and on the way out.
//!
//! A new rack starts with Carla's built-in stereo gain at unity, because an
//! empty Carla rack outputs silence rather than passing audio through.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::osc;

/// While the window is open, plugin settings change without us hearing about
/// it; save this often so a crash loses little.
const SAVE_EVERY: Duration = Duration::from_secs(20);

/// Carla's `.carxp` for a rack nobody has touched yet: a unity-gain
/// pass-through, so switching FX on never silences the strip.
const STARTER_PROJECT: &str = "<?xml version='1.0' encoding='UTF-8'?>
<!DOCTYPE CARLA-PROJECT>
<CARLA-PROJECT VERSION='2.5'>
 <Plugin>
  <Info>
   <Type>INTERNAL</Type>
   <Name>Pass-through</Name>
   <Label>audiogain_s</Label>
  </Info>
  <Data>
   <Active>Yes</Active>
  </Data>
 </Plugin>
</CARLA-PROJECT>
";

pub fn dir() -> PathBuf {
    crate::persist::config_dir().join("fx")
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?
        .to_str()?
        .split(':')
        .map(|d| Path::new(d).join(name))
        .find(|p| p.is_file())
}

/// The Carla front end that forces rack mode: one client, stereo in and out.
pub fn carla_rack() -> Option<PathBuf> {
    which("carla-rack")
}

/// `<dir>/lm.fx.s1`: Carla appends `.carxp` itself.
fn project_base(node: &str) -> PathBuf {
    dir().join(node)
}

fn ensure_project(base: &Path) -> io::Result<()> {
    let file = PathBuf::from(format!("{}.carxp", base.display()));
    if !file.exists() {
        std::fs::create_dir_all(base.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(&file, STARTER_PROJECT)?;
    }
    Ok(())
}

pub struct FxHost {
    node: String,
    label: String,
    base: PathBuf,
    child: Option<Child>,
    sock: UdpSocket,
    /// Carla's own OSC address, learned from its announce.
    peer: Option<SocketAddr>,
    /// Carla has loaded the project under our name.
    opened: bool,
    show_pending: bool,
    gui_shown: bool,
    last_save: Instant,
}

impl FxHost {
    /// Start Carla for this rack. `show` opens its window once it is ready.
    pub fn start(node: &str, label: &str, show: bool) -> io::Result<FxHost> {
        let carla = carla_rack().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "carla-rack is not installed"))?;
        let base = project_base(node);
        ensure_project(&base)?;
        let sock = UdpSocket::bind("127.0.0.1:0")?;
        sock.set_nonblocking(true)?;
        let url = format!("osc.udp://127.0.0.1:{}/", sock.local_addr()?.port());

        // pw-jack makes sure Carla gets PipeWire's JACK, also on a system
        // where another libjack comes first.
        let mut cmd = match which("pw-jack") {
            Some(pw_jack) => {
                let mut c = Command::new(pw_jack);
                c.arg(&carla);
                c
            }
            None => Command::new(&carla),
        };
        cmd.env("NSM_URL", url)
            .env("CARLA_NSM_NAME", "linuxmeeter FX")
            .env_remove("LADISH_APP_NAME")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        // If we die without shutting down (crash, kill -9), take the rack
        // with us: a leftover `lm.fx.*` client would hold the name, and the
        // next start's rack would come up under another one.
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        tracing::info!("started Carla for {node} (pid {})", child.id());
        Ok(FxHost {
            node: node.to_string(),
            label: label.to_string(),
            base,
            child: Some(child),
            sock,
            peer: None,
            opened: false,
            show_pending: show,
            gui_shown: false,
            last_save: Instant::now(),
        })
    }

    fn send(&self, addr: &str, args: &[&str]) {
        let Some(peer) = self.peer else { return };
        if let Err(e) = self.sock.send_to(&osc::encode(addr, args), peer) {
            tracing::warn!("{}: OSC {addr} failed: {e}", self.node);
        }
    }

    /// Handle whatever Carla has said since last time. Call often.
    pub fn poll(&mut self) {
        let mut buf = [0u8; 2048];
        loop {
            let (n, from) = match self.sock.recv_from(&mut buf) {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    tracing::warn!("{}: OSC receive failed: {e}", self.node);
                    break;
                }
            };
            let Some(msg) = osc::decode(&buf[..n]) else { continue };
            self.handle(msg, from);
        }
        if self.gui_shown && self.last_save.elapsed() >= SAVE_EVERY {
            self.save();
        }
    }

    fn handle(&mut self, msg: osc::Message, from: SocketAddr) {
        tracing::debug!("{}: <- {} {:?}", self.node, msg.addr, msg.args);
        match msg.addr.as_str() {
            "/nsm/server/announce" => {
                self.peer = Some(from);
                self.send("/reply", &["/nsm/server/announce", "linuxmeeter", "linuxmeeter", ":optional-gui:"]);
                let base = self.base.to_string_lossy().into_owned();
                let display = format!("{} FX", self.label);
                let node = self.node.clone();
                self.send("/nsm/client/open", &[&base, &display, &node]);
            }
            "/reply" if msg.str_arg(0) == Some("/nsm/client/open") => {
                self.opened = true;
                if std::mem::take(&mut self.show_pending) {
                    self.send("/nsm/client/show_optional_gui", &[]);
                }
            }
            "/nsm/client/gui_is_shown" => self.gui_shown = true,
            "/nsm/client/gui_is_hidden" => {
                if std::mem::take(&mut self.gui_shown) {
                    self.save();
                }
            }
            "/error" => tracing::warn!("{}: Carla reported {:?}", self.node, msg.args),
            _ => {}
        }
    }

    /// Bring the rack's window up (as soon as Carla is ready, if it isn't).
    pub fn show(&mut self) {
        if self.opened {
            self.send("/nsm/client/show_optional_gui", &[]);
        } else {
            self.show_pending = true;
        }
    }

    pub fn save(&mut self) {
        self.last_save = Instant::now();
        if self.opened {
            self.send("/nsm/client/save", &[]);
        }
    }

    /// Carla quit or crashed.
    pub fn exited(&mut self) -> bool {
        match self.child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(Some(status))) => {
                tracing::warn!("Carla for {} exited: {status}", self.node);
                true
            }
            Some(Ok(None)) => false,
            Some(Err(_)) | None => true,
        }
    }
}

impl Drop for FxHost {
    /// Save and close. SIGUSR1 makes Carla save at once, SIGTERM then closes
    /// it without the "really quit?" question; it handles them in that order.
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else { return };
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        let pid = child.id() as libc::pid_t;
        unsafe {
            if self.opened {
                libc::kill(pid, libc::SIGUSR1);
            }
            libc::kill(pid, libc::SIGTERM);
        }
        tracing::info!("closing Carla for {}", self.node);
        // Reap it without holding up the engine thread.
        let _ = std::thread::Builder::new().name("lm-fx-reap".into()).spawn(move || {
            let _ = child.wait();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_project_passes_audio_through() {
        assert!(STARTER_PROJECT.contains("<Label>audiogain_s</Label>"), "stereo, not the mono gain");
        assert!(STARTER_PROJECT.contains("<Type>INTERNAL</Type>"));
        assert!(STARTER_PROJECT.trim_end().ends_with("</CARLA-PROJECT>"));
    }

    #[test]
    fn project_names_follow_the_node() {
        // Carla adds ".carxp" to the base we hand it.
        assert!(project_base("lm.fx.s1").ends_with("fx/lm.fx.s1"));
    }

    #[test]
    fn starter_project_is_written_once() {
        let tmp = std::env::temp_dir().join(format!("lm-fx-test-{}", std::process::id()));
        let base = tmp.join("lm.fx.s9");
        ensure_project(&base).unwrap();
        let file = tmp.join("lm.fx.s9.carxp");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), STARTER_PROJECT);
        std::fs::write(&file, "edited").unwrap();
        ensure_project(&base).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "edited", "never overwrite a saved rack");
        let _ = std::fs::remove_dir_all(tmp);
    }
}
