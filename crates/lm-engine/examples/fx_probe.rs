//! Start one plugin rack and talk to it for a while: `cargo run --example fx_probe [secs] [show]`.
use std::time::{Duration, Instant};
fn main() {
    tracing_subscriber::fmt().with_env_filter("lm_engine=debug").init();
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    let show = std::env::args().nth(2).is_some();
    let mut host = lm_engine::fx::FxHost::start("lm.fx.probe", "Probe", show).expect("start");
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        host.poll();
        if host.exited() { println!("exited early"); return; }
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(host);
    std::thread::sleep(Duration::from_secs(2));
}
