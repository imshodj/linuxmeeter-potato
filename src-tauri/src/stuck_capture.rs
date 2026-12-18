//! Find and reopen jammed ALSA capture streams (part of FIX AUDIO).
//!
//! A USB capture device's stream can jam in the kernel: the PCM sits in XRUN, or
//! RUNNING with a frozen `hw_ptr`, while PipeWire keeps the node "running" and feeds
//! the graph silence or a gap-chopped buzz. Closing and reopening the PCM (suspend
//! and resume the PipeWire source) unjams it without a replug.
//!
//! Safety: only capture PCMs that are open *and* jammed are touched. Working cards,
//! closed or paused streams, and every playback device are left alone. A split
//! device (e.g. GoXLR, owned by an `Audio/Source/Internal` node) is only reported,
//! because pausing its child sources would not reopen the hardware.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const ASOUND: &str = "/proc/asound";
const SAMPLES: usize = 5;
const INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq)]
pub struct PcmSample {
    pub state: String,
    pub hw_ptr: Option<u64>,
}

fn parse_status(text: &str) -> PcmSample {
    if text.trim() == "closed" {
        return PcmSample { state: "closed".into(), hw_ptr: None };
    }
    let field = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key).map(|r| r.trim_start_matches([' ', '\t', ':']).trim().to_string()))
    };
    PcmSample {
        state: field("state").unwrap_or_else(|| "unknown".into()),
        hw_ptr: field("hw_ptr").and_then(|v| v.parse().ok()),
    }
}

fn read_status(sub: &Path) -> PcmSample {
    std::fs::read_to_string(sub.join("status"))
        .map(|t| parse_status(&t))
        .unwrap_or(PcmSample { state: "closed".into(), hw_ptr: None })
}

fn read_rate(sub: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(sub.join("hw_params")).ok()?;
    let line = text.lines().find(|l| l.starts_with("rate:"))?;
    line["rate:".len()..].split_whitespace().next()?.parse().ok()
}

/// Is an open capture PCM jammed, judged from samples taken `interval` apart?
/// Only XRUN, or RUNNING without the pointer moving, counts.
pub fn judge_stuck(samples: &[PcmSample], rate: Option<u64>, interval: Duration) -> bool {
    if samples.iter().any(|s| s.state != "RUNNING" && s.state != "XRUN") {
        return false;
    }
    if samples.iter().any(|s| s.state == "XRUN") {
        return true;
    }
    let Some(rate) = rate else { return false };
    let moved: u64 = samples
        .windows(2)
        .filter_map(|w| Some(w[1].hw_ptr?.saturating_sub(w[0].hw_ptr?)))
        .sum();
    let expected = rate as f64 * interval.as_secs_f64() * (samples.len().saturating_sub(1)) as f64;
    (moved as f64) < expected * 0.25
}

/// `(card, device)` from `.../cardN/pcmDc/subS`.
fn card_device(sub: &Path) -> Option<(u32, u32)> {
    let pcm = sub.parent()?.file_name()?.to_str()?;
    let card = sub.parent()?.parent()?.file_name()?.to_str()?;
    let dev = pcm.strip_prefix("pcm")?.strip_suffix('c')?.parse().ok()?;
    Some((card.strip_prefix("card")?.parse().ok()?, dev))
}

fn capture_subs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(cards) = std::fs::read_dir(root) else { return out };
    for card in cards.flatten() {
        if !card.file_name().to_string_lossy().starts_with("card") {
            continue;
        }
        let Ok(pcms) = std::fs::read_dir(card.path()) else { continue };
        for pcm in pcms.flatten() {
            let name = pcm.file_name().to_string_lossy().to_string();
            if !(name.starts_with("pcm") && name.ends_with('c')) {
                continue;
            }
            let Ok(subs) = std::fs::read_dir(pcm.path()) else { continue };
            for sub in subs.flatten() {
                if sub.file_name().to_string_lossy().starts_with("sub") && sub.path().join("status").exists() {
                    out.push(sub.path());
                }
            }
        }
    }
    out.sort();
    out
}

/// Open capture streams under `root` that are jammed, as `(card, device)`.
pub fn find_stuck(root: &Path, samples: usize, interval: Duration) -> Vec<(u32, u32)> {
    let subs = capture_subs(root);
    if subs.is_empty() {
        return Vec::new();
    }
    let mut seen: Vec<Vec<PcmSample>> = vec![Vec::new(); subs.len()];
    for i in 0..samples {
        for (j, sub) in subs.iter().enumerate() {
            seen[j].push(read_status(sub));
        }
        if i + 1 < samples {
            std::thread::sleep(interval);
        }
    }
    let mut out: Vec<(u32, u32)> = subs
        .iter()
        .zip(&seen)
        .filter(|(sub, s)| judge_stuck(s, read_rate(sub), interval))
        .filter_map(|(sub, _)| card_device(sub))
        .collect();
    out.sort();
    out.dedup();
    out
}

#[derive(Debug, Clone)]
struct AlsaSource {
    card: u32,
    device: u32,
    name: String,
    class: String,
    label: String,
}

fn alsa_sources() -> Vec<AlsaSource> {
    let Ok(out) = Command::new("pw-dump").output() else { return Vec::new() };
    let Ok(objs) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout) else { return Vec::new() };
    objs.iter()
        .filter_map(|o| {
            let p = o.get("info")?.get("props")?;
            let s = |k: &str| p.get(k).and_then(|v| v.as_str());
            let n = |k: &str| p.get(k).and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()));
            let class = s("media.class")?;
            if s("device.api") != Some("alsa") || !class.starts_with("Audio/Source") {
                return None;
            }
            let name = s("node.name")?.to_string();
            Some(AlsaSource {
                card: n("api.alsa.pcm.card").or_else(|| n("alsa.card"))? as u32,
                device: n("alsa.device").unwrap_or(0) as u32,
                label: s("node.description").unwrap_or(&name).to_string(),
                class: class.to_string(),
                name,
            })
        })
        .collect()
}

fn pactl_suspend(name: &str, on: bool) {
    let r = Command::new("pactl").args(["suspend-source", name, if on { "1" } else { "0" }]).output();
    if let Err(e) = r {
        tracing::warn!("pactl suspend-source {name}: {e}");
    }
}

/// Reopen every jammed capture card. Returns (reopened, still jammed) labels.
pub fn fix() -> (Vec<String>, Vec<String>) {
    let root = Path::new(ASOUND);
    let stuck = find_stuck(root, SAMPLES, INTERVAL);
    if stuck.is_empty() {
        tracing::info!("audio check: every capture card is running normally");
        return (Vec::new(), Vec::new());
    }
    let nodes = alsa_sources();
    let label = |cd: (u32, u32)| {
        nodes.iter().find(|n| (n.card, n.device) == cd).map(|n| n.label.clone()).unwrap_or(format!("ALSA card {}", cd.0))
    };
    let (mut fixed, mut failed) = (Vec::new(), Vec::new());
    let mut reset: Vec<(u32, u32)> = Vec::new();
    for &cd in &stuck {
        let mine: Vec<&AlsaSource> = nodes.iter().filter(|n| (n.card, n.device) == cd).collect();
        let split = mine.iter().any(|n| n.class != "Audio/Source");
        if mine.is_empty() || split {
            tracing::warn!("audio check: {} is jammed but can't be reopened safely; replug it", label(cd));
            failed.push(label(cd));
            continue;
        }
        for n in &mine {
            tracing::warn!("audio check: {} ({}) is jammed; reopening it", n.label, n.name);
            pactl_suspend(&n.name, true);
        }
        std::thread::sleep(Duration::from_millis(400));
        for n in &mine {
            pactl_suspend(&n.name, false);
        }
        reset.push(cd);
    }
    if !reset.is_empty() {
        std::thread::sleep(Duration::from_secs(1));
        let again = find_stuck(root, SAMPLES, INTERVAL);
        for cd in reset {
            if again.contains(&cd) {
                tracing::warn!("audio check: {} is still jammed after reopening; replug it", label(cd));
                failed.push(label(cd));
            } else {
                tracing::info!("audio check: {} is running again", label(cd));
                fixed.push(label(cd));
            }
        }
    }
    (fixed, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(state: &str, ptr: Option<u64>) -> PcmSample {
        PcmSample { state: state.into(), hw_ptr: ptr }
    }
    const I: Duration = Duration::from_millis(200);

    #[test]
    fn parses_proc_status() {
        let t = "state: XRUN\nowner_pid   : 1575\ntrigger_time: 32.4\n-----\nhw_ptr      : 528\nappl_ptr    : 1023\n";
        assert_eq!(parse_status(t), s("XRUN", Some(528)));
        assert_eq!(parse_status("closed\n"), s("closed", None));
    }

    #[test]
    fn judges_jams_and_leaves_the_rest() {
        assert!(judge_stuck(&[s("XRUN", Some(528)), s("RUNNING", Some(0)), s("XRUN", Some(144))], Some(48000), I));
        assert!(judge_stuck(&vec![s("RUNNING", Some(0)); 5], Some(48000), I));
        let healthy: Vec<_> = (0..5).map(|i| s("RUNNING", Some(i * 9600))).collect();
        assert!(!judge_stuck(&healthy, Some(48000), I));
        assert!(!judge_stuck(&vec![s("closed", None); 5], Some(48000), I));
        assert!(!judge_stuck(&vec![s("PREPARED", Some(0)); 5], Some(48000), I));
        assert!(!judge_stuck(&[s("RUNNING", Some(0)), s("closed", None)], Some(48000), I));
        assert!(!judge_stuck(&vec![s("RUNNING", Some(0)); 5], None, I));
    }

    #[test]
    fn finds_only_jammed_capture_streams() {
        let root = std::env::temp_dir().join(format!("lm-stuck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mk = |card: u32, kind: char, status: &str| {
            let d = root.join(format!("card{card}/pcm0{kind}/sub0"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("status"), status).unwrap();
            std::fs::write(d.join("hw_params"), "rate: 48000 (48000/1)\n").unwrap();
        };
        mk(0, 'c', "state: XRUN\nhw_ptr      : 0\n"); // jammed capture
        mk(2, 'c', "closed\n"); // not open
        mk(3, 'p', "state: XRUN\nhw_ptr      : 0\n"); // playback: never touched
        assert_eq!(find_stuck(&root, 3, Duration::from_millis(1)), vec![(0, 0)]);
        assert_eq!(card_device(&root.join("card7/pcm2c/sub0")), Some((7, 2)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
