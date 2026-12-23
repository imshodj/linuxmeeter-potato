//! The assembled engine: one thread owning the PipeWire main loop, driven by
//! [`EngineCommand`]s, emitting [`EngineEvent`]s.
//!
//! Everything the spikes proved lives here: in-process filter-chain modules
//! (strips/buses), the link reconciler (routing matrix + meter taps), Props
//! pods for volume/mute/DSP params, and the 30 Hz meter drain.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use lm_protocol::{
    AppState, BusId, BusState, CompParams, DeviceInfo, EngineCommand, EngineEvent, EqParams, FxStatus,
    GateParams, LimiterParams, StripId, StripKind, StripState, Target,
};
use pipewire::context::ContextRc;
use pipewire::core::CoreRc;
use pipewire::main_loop::MainLoopRc;
use pipewire::metadata::Metadata;
use pipewire::node::Node;
use pipewire::proxy::Listener as ProxyListener;
use pipewire::types::ObjectType;

use crate::filterchain::{bass_pairs, bus_args, hardware_strip_args, virtual_strip_args, LoadedModule};
use crate::fx::FxHost;
use crate::links::LinkManager;
use crate::meter::MeterTap;
use crate::params;
use crate::registry::{parse, GraphModel};

pub struct EngineHandle {
    pub cmd_tx: pipewire::channel::Sender<EngineCommand>,
    pub evt_rx: mpsc::Receiver<EngineEvent>,
}

pub fn spawn() -> EngineHandle {
    let (cmd_tx, cmd_rx) = pipewire::channel::channel::<EngineCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<EngineEvent>();
    std::thread::Builder::new()
        .name("lm-engine".into())
        .spawn(move || {
            if let Err(e) = run(cmd_rx, evt_tx) {
                tracing::error!("engine thread died: {e}");
            }
        })
        .expect("spawn engine thread");
    EngineHandle { cmd_tx, evt_rx }
}

struct Engine {
    context: ContextRc,
    core: CoreRc,
    evt_tx: mpsc::Sender<EngineEvent>,
    app: AppState,
    model: GraphModel,
    links: LinkManager,
    strip_modules: HashMap<StripId, LoadedModule>,
    bus_modules: HashMap<BusId, LoadedModule>,
    strip_taps: Vec<MeterTap>,
    bus_taps: Vec<MeterTap>,
    /// Control-node name -> (global id, bound proxy), the Props target for
    /// volume/mute/DSP. The id tells our node from another with its name.
    nodes: HashMap<String, (u32, Node)>,
    /// Names we want to bind when they appear.
    wanted_controls: HashSet<String>,
    /// Keep metadata proxy + listener alive.
    metadata: Option<(Metadata, Box<dyn ProxyListener>)>,
    default_sink: Option<String>,
    default_source: Option<String>,
    built: bool,
    dirty: bool,
    seq: u32,
    /// Whether the 30 Hz drain emits. Off while the window is hidden.
    meters_on: bool,
    /// Path of the RNNoise LADSPA plugin, if installed (DENOISE).
    rnnoise: Option<String>,
    /// Running plugin racks, by `fx_node()` name.
    fx_hosts: HashMap<String, FxHost>,
    /// Racks that are switched on but whose Carla quit or never started.
    fx_failed: HashSet<String>,
}

impl Engine {
    fn send_state(&mut self) {
        self.refresh_devices();
        self.dirty = true;
        let _ = self.evt_tx.send(EngineEvent::State(self.app.clone()));
    }

    fn save_now(&mut self) {
        if !self.built {
            return;
        }
        let profile = crate::persist::Profile {
            take_default_output: self.app.take_default_output,
            strips: self.app.strips.clone(),
            buses: self.app.buses.clone(),
        };
        if let Err(e) = crate::persist::save_profile(&self.app.profile_name, &profile) {
            tracing::warn!("profile save failed: {e}");
        }
        let _ = crate::persist::save_config(&crate::persist::Config {
            last_profile: self.app.profile_name.clone(),
        });
        self.dirty = false;
    }

    fn refresh_devices(&mut self) {
        let mut devices: Vec<DeviceInfo> = self
            .model
            .nodes
            .values()
            .filter(|n| {
                (n.media_class == "Audio/Sink" || n.media_class == "Audio/Source")
                    && (n.name.starts_with("alsa_") || n.name.starts_with("bluez_"))
            })
            .map(|n| DeviceInfo {
                node_name: n.name.clone(),
                description: n.description.clone(),
                media_class: n.media_class.clone(),
                serial: n.serial,
                channels: 2,
            })
            .collect();
        devices.sort_by(|a, b| a.node_name.cmp(&b.node_name));
        self.app.devices = devices;
    }

    // ---- graph construction -------------------------------------------------

    fn build_graph(&mut self) {
        if self.built {
            return;
        }
        let profile_name = crate::persist::load_config().last_profile;
        if let Some(p) = crate::persist::load_profile(&profile_name) {
            self.app.strips = p.strips;
            self.app.buses = p.buses;
            self.app.take_default_output = p.take_default_output;
            self.app.profile_name = profile_name;
            for s in &mut self.app.strips {
                if s.kind == StripKind::Hardware {
                    s.online = s
                        .hw_key
                        .as_deref()
                        .is_some_and(|k| self.model.nodes.values().any(|n| n.name == k));
                }
            }
            self.finish_build();
            return;
        }
        let default_sink = self
            .default_sink
            .clone()
            .or_else(|| self.first_node("Audio/Sink"));
        let Some(default_sink) = default_sink else {
            tracing::warn!("no audio sink found yet; deferring graph build");
            return;
        };
        let default_source = self.default_source.clone().or_else(|| self.first_node("Audio/Source"));
        let second_sink = self
            .model
            .nodes
            .values()
            .filter(|n| n.media_class == "Audio/Sink" && n.name.starts_with("alsa_output") && n.name != default_sink)
            .map(|n| n.name.clone())
            .next();

        // Default mixer: safe routes only (mic never feeds speakers by default).
        let mut strips = Vec::new();
        let mut next_id: StripId = 1;
        if let Some(src) = &default_source {
            strips.push(StripState {
                id: next_id,
                kind: StripKind::Hardware,
                label: "Mic".into(),
                hw_key: Some(src.clone()),
                online: true,
                gain_db: 0.0,
                mute: false,
                solo: false,
                mono: false,
                routes: routes(&[BusId::B1]),
                gate: GateParams::default(),
                comp: CompParams::default(),
                eq: EqParams::default(),
                bass: Default::default(),
                denoise: Default::default(),
                deess: Default::default(),
                fx: false,
            });
            next_id += 1;
        }
        for (label, on) in [("System", vec![BusId::A1]), ("Music", vec![BusId::A1]), ("Chat", vec![BusId::A1, BusId::B1])] {
            strips.push(StripState {
                id: next_id,
                kind: StripKind::Virtual,
                label: label.into(),
                hw_key: None,
                online: true,
                gain_db: 0.0,
                mute: false,
                solo: false,
                mono: false,
                routes: routes(&on),
                gate: GateParams::default(),
                comp: CompParams::default(),
                eq: EqParams::default(),
                bass: Default::default(),
                denoise: Default::default(),
                deess: Default::default(),
                fx: false,
            });
            next_id += 1;
        }
        let mut buses = vec![
            bus(BusId::A1, "Speakers", Some(default_sink.clone())),
            bus(BusId::A2, "Headphones", second_sink),
            bus(BusId::B1, "Stream Mic", None),
            bus(BusId::B2, "Aux", None),
            bus(BusId::B3, "VAIO 3", None),
        ];
        // Potato layout: 5 hardware + 3 virtual strips, A1–A5 + B1–B3.
        crate::persist::fill_potato_layout(&mut strips, &mut buses);
        self.app.strips = strips;
        self.app.buses = buses;
        self.app.profile_name = "Default".into();
        self.finish_build();
    }

    /// Loads modules, routes, and taps for whatever `self.app` describes.
    fn finish_build(&mut self) {
        // Load modules.
        for strip in self.app.strips.clone() {
            self.load_strip_module(&strip);
        }
        for b in self.app.buses.clone() {
            self.load_bus_module(&b);
        }

        // Meter taps (linked through the same reconciler; strip taps and the
        // routing matrix by `sync_routes`, since a plugin rack moves them).
        for strip in &self.app.strips {
            match MeterTap::new(self.core.clone(), &format!("s{}", strip.id)) {
                Ok(tap) => self.strip_taps.push(tap),
                Err(e) => tracing::warn!("strip tap failed: {e}"),
            }
        }
        for b in &self.app.buses {
            match MeterTap::new(self.core.clone(), &format!("b{:?}", b.id).to_lowercase()) {
                Ok(tap) => {
                    self.links.set_route(&b.tap_node(), &tap.node_name.clone(), true);
                    self.bus_taps.push(tap);
                }
                Err(e) => tracing::warn!("bus tap failed: {e}"),
            }
        }

        // Plugin racks that were on last time. Hidden: this may be boot.
        let racks: Vec<(String, String)> = (self.app.strips.iter().filter(|s| s.fx).map(|s| (s.fx_node(), s.label.clone())))
            .chain(self.app.buses.iter().filter(|b| b.fx).map(|b| (b.fx_node(), b.label.clone())))
            .collect();
        for (node, label) in racks {
            self.start_fx(&node, &label, false);
        }

        self.built = true;
        self.reconcile();
        if self.app.take_default_output {
            self.apply_default_output(true);
        }
        self.send_state();
        self.save_now(); // ensure the profile file exists from first launch
        tracing::info!("graph built: {} strips, {} buses", self.app.strips.len(), self.app.buses.len());
    }

    fn load_strip_module(&mut self, strip: &StripState) {
        let denoise = self.rnnoise.as_deref().filter(|_| strip.denoise.enabled);
        let args = match (&strip.kind, &strip.hw_key) {
            (StripKind::Hardware, Some(hw)) => hardware_strip_args(&strip.node_base(), &strip.label, hw, denoise),
            // Unassigned hardware slot: nothing to capture until a device is picked.
            (StripKind::Hardware, None) => return,
            (StripKind::Virtual, _) => virtual_strip_args(&strip.node_base(), &strip.label, false),
        };
        let mut loaded = LoadedModule::load(&self.context, "libpipewire-module-filter-chain", &args);
        if let (Err(e), Some(_), Some(hw)) = (&loaded, denoise, strip.hw_key.as_deref()) {
            // A broken or incompatible RNNoise build must not cost the mic.
            tracing::warn!("strip {} with DENOISE failed ({e}); loading without it", strip.label);
            let args = hardware_strip_args(&strip.node_base(), &strip.label, hw, None);
            loaded = LoadedModule::load(&self.context, "libpipewire-module-filter-chain", &args);
        }
        match loaded {
            Ok(m) => {
                self.strip_modules.insert(strip.id, m);
            }
            Err(e) => tracing::error!("strip {} failed to load: {e}", strip.label),
        }
        self.wanted_controls.insert(strip.control_node());
    }

    fn load_bus_module(&mut self, b: &BusState) {
        if b.id.is_hardware() && b.target_hw_key.is_none() {
            return; // A bus with no output device assigned yet
        }
        let args = bus_args(&b.node_base(), &b.label, b.target_hw_key.as_deref());
        match LoadedModule::load(&self.context, "libpipewire-module-filter-chain", &args) {
            Ok(m) => {
                self.bus_modules.insert(b.id, m);
            }
            Err(e) => tracing::error!("bus {:?} failed to load: {e}", b.id),
        }
        self.wanted_controls.insert(b.in_node());
    }

    /// Tear down and re-create a strip's filter-chain (e.g. new capture
    /// device). Node names stay identical, so the LinkManager's desired routes
    /// and the meter tap re-link automatically as the new ports appear.
    fn reload_strip(&mut self, id: StripId) {
        let Some(strip) = self.app.strips.iter().find(|s| s.id == id).cloned() else { return };
        self.nodes.remove(&strip.control_node());
        self.strip_modules.remove(&id); // drop unloads the old module
        self.load_strip_module(&strip);
        self.reconcile();
    }

    fn reload_bus(&mut self, id: BusId) {
        let Some(b) = self.app.buses.iter().find(|b| b.id == id).cloned() else { return };
        self.nodes.remove(&b.in_node());
        self.bus_modules.remove(&id);
        self.load_bus_module(&b);
        self.reconcile();
    }

    fn first_node(&self, class: &str) -> Option<String> {
        self.model
            .nodes
            .values()
            .filter(|n| n.media_class == class && n.name.starts_with("alsa_"))
            .map(|n| n.name.clone())
            .next()
    }

    fn reconcile(&mut self) {
        if self.built {
            self.sync_routes();
        }
        let Engine { links, core, model, .. } = self;
        links.reconcile(core, model);
        if self.built && self.refresh_fx_status() {
            self.send_state();
        }
    }

    // ---- plugin racks -------------------------------------------------------

    /// Audio goes through a rack only once it has its stereo ports; until
    /// then (Carla starting, crashed, being closed) the route skips it, so
    /// switching FX on never drops the signal for longer than a relink.
    fn fx_ready(&self, node: &str) -> bool {
        use crate::registry::PortDirection;
        self.model
            .node_by_name(node)
            .is_some_and(|n| {
                self.model.node_ports(n.id, PortDirection::In).len() >= 2
                    && self.model.node_ports(n.id, PortDirection::Out).len() >= 2
            })
    }

    fn fx_live(&self, node: &str) -> bool {
        self.fx_hosts.contains_key(node) && self.fx_ready(node)
    }

    /// Lay the routing matrix and strip meter taps over the plugin racks:
    ///
    /// strip.out -> [lm.fx.sN] -> [lm.fx.<bus>] -> bus.in
    ///                         \-> strip meter tap
    ///
    /// Every candidate pair is set or cleared, so a rack appearing or going
    /// away re-wires everything around it.
    fn sync_routes(&mut self) {
        let buses: Vec<(BusId, String, String, bool)> = self
            .app
            .buses
            .iter()
            .map(|b| (b.id, b.in_node(), b.fx_node(), b.fx && self.fx_live(&b.fx_node())))
            .collect();
        let strips: Vec<StripPlan> = self
            .app
            .strips
            .iter()
            .enumerate()
            .map(|(i, s)| StripPlan {
                out: s.out_node(),
                fx: s.fx_node(),
                live: s.fx && self.fx_live(&s.fx_node()),
                tap: self.strip_taps.get(i).map(|t| t.node_name.clone()),
                routes: s.routes.clone(),
            })
            .collect();
        for (from, to, on) in plan_routes(&strips, &buses) {
            self.links.set_route(&from, &to, on);
        }
    }

    /// Recompute `app.fx_status`; true if it changed.
    fn refresh_fx_status(&mut self) -> bool {
        let on: Vec<String> = (self.app.strips.iter().filter(|s| s.fx).map(|s| s.fx_node()))
            .chain(self.app.buses.iter().filter(|b| b.fx).map(|b| b.fx_node()))
            .collect();
        let status: std::collections::BTreeMap<String, FxStatus> = on
            .into_iter()
            .map(|node| {
                let st = if self.fx_failed.contains(&node) || !self.fx_hosts.contains_key(&node) {
                    FxStatus::Failed
                } else if self.fx_ready(&node) {
                    FxStatus::Running
                } else {
                    FxStatus::Starting
                };
                (node, st)
            })
            .collect();
        let changed = status != self.app.fx_status;
        self.app.fx_status = status;
        changed
    }

    fn start_fx(&mut self, node: &str, label: &str, show: bool) {
        self.app.fx_available = crate::fx::carla_rack().is_some();
        if let Some(host) = self.fx_hosts.get_mut(node) {
            if show {
                host.show();
            }
            return;
        }
        match FxHost::start(node, label, show) {
            Ok(host) => {
                self.fx_failed.remove(node);
                self.fx_hosts.insert(node.to_string(), host);
            }
            Err(e) => {
                tracing::warn!("plugin rack {node} did not start: {e}");
                self.fx_failed.insert(node.to_string());
            }
        }
    }

    /// Saves the rack and closes Carla (see `FxHost`'s Drop).
    fn stop_fx(&mut self, node: &str) {
        self.fx_hosts.remove(node);
        self.fx_failed.remove(node);
    }

    fn fx_target(&self, target: Target) -> Option<(String, String)> {
        match target {
            Target::Strip { strip } => self.app.strips.iter().find(|s| s.id == strip).map(|s| (s.fx_node(), s.label.clone())),
            Target::Bus { bus } => self.app.buses.iter().find(|b| b.id == bus).map(|b| (b.fx_node(), b.label.clone())),
        }
    }

    fn set_fx_flag(&mut self, target: Target, on: bool) {
        match target {
            Target::Strip { strip } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.fx = on;
                }
            }
            Target::Bus { bus } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    b.fx = on;
                }
            }
        }
    }

    /// Talk to the racks, and notice one whose Carla went away.
    fn poll_fx(&mut self) {
        let mut gone = Vec::new();
        for (node, host) in &mut self.fx_hosts {
            host.poll();
            if host.exited() {
                gone.push(node.clone());
            }
        }
        if gone.is_empty() {
            return;
        }
        for node in gone {
            self.fx_hosts.remove(&node);
            self.fx_failed.insert(node);
        }
        self.reconcile();
    }

    // ---- param application --------------------------------------------------

    fn set_props(&self, node_name: &str, bytes: &[u8]) {
        let Some((_, node)) = self.nodes.get(node_name) else {
            tracing::debug!("{node_name} is not bound; parameter change deferred");
            return;
        };
        if let Some(pod) = libspa::pod::Pod::from_bytes(bytes) {
            node.set_param(libspa::param::ParamType::Props, 0, pod);
        }
    }

    fn apply_gain(&self, target: Target) {
        let (node, db) = match target {
            Target::Strip { strip } => match self.app.strips.iter().find(|s| s.id == strip) {
                Some(s) => (s.control_node(), s.gain_db),
                None => return,
            },
            Target::Bus { bus } => match self.app.buses.iter().find(|b| b.id == bus) {
                Some(b) => (b.in_node(), b.gain_db),
                None => return,
            },
        };
        let lin = if db == f32::NEG_INFINITY || db <= -71.0 { 0.0 } else { params::db_to_linear(db) };
        self.set_props(&node, &params::channel_volumes(lin));
    }

    /// Mutes are solo-aware: any active solo silences every non-solo strip.
    fn apply_strip_mutes(&self) {
        let any_solo = self.app.strips.iter().any(|s| s.solo);
        for s in &self.app.strips {
            let effective = s.mute || (any_solo && !s.solo);
            self.set_props(&s.control_node(), &params::mute(effective));
        }
    }

    fn apply_bus_mute(&self, bus: BusId) {
        if let Some(b) = self.app.buses.iter().find(|b| b.id == bus) {
            self.set_props(&b.in_node(), &params::mute(b.mute));
        }
    }

    fn apply_gate(&self, strip: &StripState) {
        let g = &strip.gate;
        let pairs: Vec<(&str, f32)> = vec![
            ("gate:enabled", g.enabled as u32 as f32),
            ("gate:gt", params::db_to_linear(g.threshold_db)),
            ("gate:at", g.attack_ms),
            ("gate:rt", g.release_ms),
            ("gate:hold", g.hold_ms),
        ];
        self.set_props(&strip.control_node(), &params::filter_params(&pairs));
    }

    fn apply_comp(&self, strip: &StripState) {
        let c = &strip.comp;
        let pairs: Vec<(&str, f32)> = vec![
            ("comp:enabled", c.enabled as u32 as f32),
            ("comp:al", params::db_to_linear(c.threshold_db)),
            ("comp:cr", c.ratio),
            ("comp:at", c.attack_ms),
            ("comp:rt", c.release_ms),
            ("comp:mk", params::db_to_linear(c.makeup_db)),
        ];
        self.set_props(&strip.control_node(), &params::filter_params(&pairs));
    }

    fn apply_deess(&self, strip: &StripState) {
        let pairs = crate::filterchain::deess_pairs(&strip.deess);
        self.set_props(&strip.control_node(), &params::filter_params(&pairs));
    }

    fn apply_denoise(&self, strip: &StripState) {
        if !strip.denoise.enabled || self.rnnoise.is_none() {
            return; // no `dn` node in the graph
        }
        let pairs = crate::filterchain::denoise_pairs(&strip.denoise);
        self.set_props(&strip.control_node(), &params::filter_params(&pairs));
    }

    fn apply_mono(&self, strip: &StripState) {
        let pairs = crate::filterchain::mono_gains(strip.mono);
        self.set_props(&strip.control_node(), &params::filter_params(&pairs));
    }

    fn apply_limiter(&self, bus: &BusState) {
        let l = &bus.limiter;
        let pairs: Vec<(&str, f32)> = vec![
            ("lim:enabled", l.enabled as u32 as f32),
            ("lim:th", params::db_to_linear(l.threshold_db)),
            ("lim:rt", l.release_ms),
        ];
        self.set_props(&bus.in_node(), &params::filter_params(&pairs));
    }

    fn apply_eq(&self, target: Target) {
        match target {
            Target::Strip { strip } => {
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.set_props(&s.control_node(), &params::eq_params(&s.eq));
                }
            }
            Target::Bus { bus } => {
                if let Some(b) = self.app.buses.iter().find(|b| b.id == bus) {
                    self.set_props(&b.in_node(), &params::eq_params(&b.eq));
                }
            }
        }
    }

    fn apply_bass(&self, target: Target) {
        let (node, bass) = match target {
            Target::Strip { strip } => match self.app.strips.iter().find(|s| s.id == strip) {
                Some(s) => (s.control_node(), &s.bass),
                None => return,
            },
            Target::Bus { bus } => match self.app.buses.iter().find(|b| b.id == bus) {
                Some(b) => (b.in_node(), &b.bass),
                None => return,
            },
        };
        self.set_props(&node, &params::filter_params(&bass_pairs(bass)));
    }

    /// Push the full parameter set for whichever strip/bus owns `node_name`.
    fn apply_all_for(&self, node_name: &str) {
        if let Some(s) = self.app.strips.iter().find(|s| s.control_node() == node_name) {
            self.apply_gain(Target::Strip { strip: s.id });
            self.apply_mono(s);
            self.apply_gate(s);
            self.apply_comp(s);
            self.apply_deess(s);
            self.apply_denoise(s);
            self.apply_eq(Target::Strip { strip: s.id });
            self.apply_bass(Target::Strip { strip: s.id });
            self.apply_strip_mutes();
        }
        if let Some(b) = self.app.buses.iter().find(|b| b.in_node() == node_name) {
            self.apply_gain(Target::Bus { bus: b.id });
            self.apply_eq(Target::Bus { bus: b.id });
            self.apply_bass(Target::Bus { bus: b.id });
            self.apply_limiter(b);
            self.apply_bus_mute(b.id);
        }
    }

    // ---- command handling ---------------------------------------------------

    fn handle(&mut self, cmd: EngineCommand) {
        match cmd {
            EngineCommand::SetGain { target, db } => {
                match target {
                    Target::Strip { strip } => {
                        if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                            s.gain_db = db;
                        }
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.gain_db = db;
                        }
                    }
                }
                self.apply_gain(target);
                // No state event: gains stream at rAF rate and the frontend is
                // optimistic. Still mark dirty so the debounced save picks it up.
                self.dirty = true;
            }
            EngineCommand::SetMute { target, mute } => {
                match target {
                    Target::Strip { strip } => {
                        if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                            s.mute = mute;
                        }
                        self.apply_strip_mutes();
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.mute = mute;
                        }
                        self.apply_bus_mute(bus);
                    }
                }
                self.send_state();
            }
            EngineCommand::SetSolo { strip, solo } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.solo = solo;
                }
                self.apply_strip_mutes();
                self.send_state();
            }
            EngineCommand::SetMono { strip, mono } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.mono = mono;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_mono(s);
                }
                self.send_state();
            }
            EngineCommand::SetRoute { strip, bus, on } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.routes.insert(bus, on);
                }
                self.reconcile();
                self.send_state();
            }
            EngineCommand::SetGateParams { strip, params } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.gate = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_gate(s);
                }
            }
            EngineCommand::SetCompParams { strip, params } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.comp = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_comp(s);
                }
            }
            EngineCommand::SetDeessParams { strip, params } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.deess = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_deess(s);
                }
                self.dirty = true;
            }
            EngineCommand::SetDenoiseParams { strip, params } => {
                let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
                if s.kind != StripKind::Hardware {
                    return; // reloading a virtual strip would knock apps off its sink
                }
                let toggled = s.denoise.enabled != params.enabled;
                s.denoise = params;
                if toggled {
                    // RNNoise is only in the graph while on: rebuild the strip.
                    // The new control node gets every param when it binds.
                    self.reload_strip(strip);
                    self.send_state();
                } else if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_denoise(s);
                }
                self.dirty = true;
            }
            EngineCommand::SetEqParams { target, params } => {
                tracing::debug!(
                    "SetEqParams {target:?} enabled={} gains={:?}",
                    params.enabled,
                    params.bands.iter().map(|b| b.gain_db).collect::<Vec<_>>()
                );
                match target {
                    Target::Strip { strip } => {
                        if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                            s.eq = params;
                        }
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.eq = params;
                        }
                    }
                }
                self.apply_eq(target);
                self.dirty = true;
            }
            EngineCommand::SetBassParams { target, params } => {
                match target {
                    Target::Strip { strip } => {
                        if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                            s.bass = params;
                        }
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.bass = params;
                        }
                    }
                }
                self.apply_bass(target);
                self.dirty = true;
            }
            EngineCommand::SetLimiterParams { bus, params } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    b.limiter = params;
                }
                if let Some(b) = self.app.buses.iter().find(|b| b.id == bus) {
                    self.apply_limiter(b);
                }
            }
            EngineCommand::SetStripDevice { strip, hw_key } => {
                let known = self.model.node_by_name(&hw_key).is_some();
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    if s.kind != StripKind::Hardware {
                        return;
                    }
                    s.hw_key = Some(hw_key);
                    s.online = known;
                }
                self.reload_strip(strip);
                self.send_state();
            }
            EngineCommand::SetBusTarget { bus, hw_key } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    if !b.id.is_hardware() {
                        return; // B buses are virtual sources; no target to set
                    }
                    b.target_hw_key = Some(hw_key);
                    b.online = true;
                }
                self.reload_bus(bus);
                self.send_state();
            }
            EngineCommand::SetDefaultOutput { on } => {
                self.apply_default_output(on);
                self.send_state();
            }
            EngineCommand::SetMetersEnabled { on } => {
                // The taps keep accumulating while disabled — peak is a latched
                // max — so discard whatever piled up rather than opening with a
                // stale spike from minutes ago.
                if on && !self.meters_on {
                    self.meter_frame();
                }
                self.meters_on = on;
            }
            EngineCommand::SetFx { target, on } => {
                let Some((node, label)) = self.fx_target(target) else { return };
                self.set_fx_flag(target, on);
                if on {
                    self.start_fx(&node, &label, false);
                } else {
                    self.stop_fx(&node);
                }
                self.reconcile();
                self.send_state();
            }
            EngineCommand::ShowFx { target } => {
                let Some((node, label)) = self.fx_target(target) else { return };
                self.set_fx_flag(target, true);
                if self.fx_failed.contains(&node) {
                    self.fx_failed.remove(&node);
                }
                self.start_fx(&node, &label, true);
                self.reconcile();
                self.send_state();
            }
            EngineCommand::Snapshot(reply) => {
                if self.built {
                    let _ = reply.send(self.app.clone());
                }
            }
            EngineCommand::Restore { strips, buses, take_default_output } => {
                self.restore(strips, buses, take_default_output);
            }
            EngineCommand::Shutdown => unreachable!("handled by caller"),
        }
    }

    /// Modules are only reloaded where the device differs, so apps recording
    /// from a virtual mic or playing into a strip keep their connection.
    fn restore(&mut self, strips: Vec<StripState>, buses: Vec<BusState>, take_default_output: bool) {
        if !self.built {
            return;
        }
        if !crate::persist::same_layout((&self.app.strips, &self.app.buses), (&strips, &buses)) {
            // Shutdown saves this, and the next start builds from it.
            self.app.strips = strips;
            self.app.buses = buses;
            self.app.take_default_output = take_default_output;
            self.save_now();
            return;
        }

        let mut moved_strips = Vec::new();
        let mut moved_buses = Vec::new();
        // In place, because the meter taps follow the existing order.
        for mut new in strips {
            let Some(old) = self.app.strips.iter_mut().find(|s| s.id == new.id) else { continue };
            if new.kind == StripKind::Hardware {
                new.online = new.hw_key.as_deref().is_some_and(|k| self.model.node_by_name(k).is_some());
                if new.hw_key != old.hw_key || new.denoise.enabled != old.denoise.enabled {
                    moved_strips.push(new.id);
                }
            }
            *old = new;
        }
        for new in buses {
            let Some(old) = self.app.buses.iter_mut().find(|b| b.id == new.id) else { continue };
            if new.target_hw_key != old.target_hw_key {
                moved_buses.push(new.id);
            }
            *old = new;
        }
        // Racks switched on or off by the backup.
        let racks: Vec<(String, String, bool)> = (self.app.strips.iter().map(|s| (s.fx_node(), s.label.clone(), s.fx)))
            .chain(self.app.buses.iter().map(|b| (b.fx_node(), b.label.clone(), b.fx)))
            .collect();
        for (node, label, on) in racks {
            if on {
                self.start_fx(&node, &label, false);
            } else {
                self.stop_fx(&node);
            }
        }
        self.sync_routes();
        // Settings first: nothing may be heard through a new route or device
        // at the old volume or unmuted.
        let controls: Vec<String> = (self.app.strips.iter().map(|s| s.control_node()))
            .chain(self.app.buses.iter().map(|b| b.in_node()))
            .collect();
        for node in controls {
            self.apply_all_for(&node);
        }
        for id in moved_strips {
            self.reload_strip(id);
        }
        for id in moved_buses {
            self.reload_bus(id);
        }
        self.reconcile();
        if take_default_output != self.app.take_default_output {
            self.apply_default_output(take_default_output);
        }
        self.send_state();
        self.save_now();
        tracing::info!("settings restored");
    }

    fn apply_default_output(&mut self, on: bool) {
        let Some((md, _)) = &self.metadata else {
            tracing::warn!("no default metadata bound; cannot set default output");
            return;
        };
        if on {
            let Some(system) = self
                .app
                .strips
                .iter()
                .find(|s| s.kind == StripKind::Virtual)
                .map(|s| s.node_base())
            else {
                return;
            };
            md.set_property(
                0,
                "default.configured.audio.sink",
                Some("Spa:String:JSON"),
                Some(&format!("{{\"name\":\"{system}\"}}")),
            );
            tracing::info!("default output -> {system}");
        } else {
            // Restore the remembered hardware default, or clear so the
            // session manager picks the best available device.
            match &self.default_sink {
                Some(hw) => md.set_property(
                    0,
                    "default.configured.audio.sink",
                    Some("Spa:String:JSON"),
                    Some(&format!("{{\"name\":\"{hw}\"}}")),
                ),
                None => md.set_property(0, "default.configured.audio.sink", None, None),
            }
            tracing::info!("default output restored to {:?}", self.default_sink);
        }
        self.app.take_default_output = on;
    }

    // ---- metering -----------------------------------------------------------

    fn meter_frame(&mut self) -> lm_protocol::MeterFrame {
        self.seq = self.seq.wrapping_add(1);
        lm_protocol::MeterFrame {
            seq: self.seq,
            strips: self.strip_taps.iter().map(|t| t.accum.drain()).collect(),
            buses: self.bus_taps.iter().map(|t| t.accum.drain()).collect(),
        }
    }
}

struct StripPlan {
    out: String,
    fx: String,
    /// The strip's rack is on and has its ports.
    live: bool,
    tap: Option<String>,
    routes: std::collections::BTreeMap<BusId, bool>,
}

/// Every route that touches a strip's output, a rack or a bus input, each
/// with whether it should exist. `buses` is (id, in node, rack node, rack live).
///
/// strip.out -> [strip rack] -> [bus rack] -> bus.in, and the strip's meter
/// tap after its rack. Racks that are off or not ready are skipped.
fn plan_routes(strips: &[StripPlan], buses: &[(BusId, String, String, bool)]) -> Vec<(String, String, bool)> {
    let mut set = Vec::new();
    for (_, in_node, fx, live) in buses {
        set.push((fx.clone(), in_node.clone(), *live));
    }
    for s in strips {
        set.push((s.out.clone(), s.fx.clone(), s.live));
        let feed = if s.live { &s.fx } else { &s.out };
        if let Some(tap) = &s.tap {
            set.push((s.out.clone(), tap.clone(), !s.live));
            set.push((s.fx.clone(), tap.clone(), s.live));
        }
        for (bus, in_node, bus_fx, bus_live) in buses {
            let on = s.routes.get(bus).copied().unwrap_or(false);
            let into = if *bus_live { bus_fx } else { in_node };
            for from in [&s.out, &s.fx] {
                for to in [in_node, bus_fx] {
                    set.push((from.clone(), to.clone(), on && from == feed && to == into));
                }
            }
        }
    }
    set
}

fn routes(on: &[BusId]) -> std::collections::BTreeMap<BusId, bool> {
    BusId::ALL.iter().map(|b| (*b, on.contains(b))).collect()
}

fn bus(id: BusId, label: &str, target: Option<String>) -> BusState {
    BusState {
        id,
        label: label.into(),
        online: !id.is_hardware() || target.is_some(),
        target_hw_key: target,
        gain_db: 0.0,
        mute: false,
        limiter: LimiterParams::default(),
        eq: EqParams::default(),
        bass: Default::default(),
        fx: false,
    }
}

fn run(
    cmd_rx: pipewire::channel::Receiver<EngineCommand>,
    evt_tx: mpsc::Sender<EngineEvent>,
) -> Result<(), Box<dyn std::error::Error>> {
    pipewire::init();
    let mainloop = MainLoopRc::new(None)?;
    let context = ContextRc::new(&mainloop, None)?;
    let core = context.connect_rc(None)?;
    let registry = core.get_registry_rc()?;

    let engine = Rc::new(RefCell::new(Engine {
        context: context.clone(),
        core: core.clone(),
        evt_tx,
        app: AppState::default(),
        model: GraphModel::default(),
        links: LinkManager::default(),
        strip_modules: HashMap::new(),
        bus_modules: HashMap::new(),
        strip_taps: Vec::new(),
        bus_taps: Vec::new(),
        nodes: HashMap::new(),
        wanted_controls: HashSet::new(),
        metadata: None,
        default_sink: None,
        default_source: None,
        built: false,
        dirty: false,
        seq: 0,
        meters_on: true,
        rnnoise: None,
        fx_hosts: HashMap::new(),
        fx_failed: HashSet::new(),
    }));
    engine.borrow_mut().app.fx_available = crate::fx::carla_rack().is_some();
    {
        let mut e = engine.borrow_mut();
        e.rnnoise = crate::filterchain::find_rnnoise().map(|p| p.to_string_lossy().into_owned());
        e.app.denoise_available = e.rnnoise.is_some();
        match &e.rnnoise {
            Some(p) => tracing::info!("RNNoise found at {p}: DENOISE available"),
            None => tracing::info!("RNNoise ({}) not found: DENOISE unavailable", crate::filterchain::RNNOISE_LIB),
        }
    }

    // --- registry events -> model + binding + reconcile ---
    let _reg_listener = {
        let engine = engine.clone();
        let engine_rm = engine.clone();
        let registry_weak = registry.downgrade();
        registry
            .add_listener_local()
            .global(move |global| {
                let mut e = engine.borrow_mut();
                match global.type_ {
                    ObjectType::Node => {
                        let Some(props) = global.props else { return };
                        let Some(n) = parse::node(global.id, props) else { return };
                        let name = n.name.clone();
                        let is_device = n.media_class == "Audio/Sink" || n.media_class == "Audio/Source";
                        e.model.nodes.insert(global.id, n);
                        if e.wanted_controls.contains(&name) && !e.nodes.contains_key(&name) {
                            if let Some(registry) = registry_weak.upgrade() {
                                if let Ok(node) = registry.bind::<Node, _>(global) {
                                    e.nodes.insert(name.clone(), (global.id, node));
                                    e.apply_all_for(&name);
                                }
                            }
                        }
                        // Hardware strip target reappeared -> back online.
                        let mut changed = false;
                        for s in &mut e.app.strips {
                            if s.hw_key.as_deref() == Some(name.as_str()) && !s.online {
                                s.online = true;
                                changed = true;
                            }
                        }
                        if e.built && (is_device || changed) {
                            e.send_state();
                        }
                    }
                    ObjectType::Port => {
                        let Some(props) = global.props else { return };
                        if let Some(p) = parse::port(global.id, props) {
                            e.model.ports.insert(global.id, p);
                            if e.built {
                                e.reconcile();
                            }
                        }
                    }
                    ObjectType::Link => {
                        let Some(props) = global.props else { return };
                        if let Some(l) = parse::link(global.id, props) {
                            e.model.links.insert(global.id, l);
                        }
                    }
                    ObjectType::Metadata => {
                        let Some(props) = global.props else { return };
                        if props.get("metadata.name") != Some("default") || e.metadata.is_some() {
                            return;
                        }
                        let Some(registry) = registry_weak.upgrade() else { return };
                        if let Ok(md) = registry.bind::<Metadata, _>(global) {
                            let engine2 = engine.clone();
                            let listener = md
                                .add_listener_local()
                                .property(move |_subject, key, _type, value| {
                                    let mut e = engine2.borrow_mut();
                                    let name = value.and_then(parse_default_name);
                                    // Ignore our own nodes: while we ARE the
                                    // default, keep remembering the hardware
                                    // device underneath (A1 target, restore).
                                    if name.as_deref().is_some_and(|n| n.starts_with("lm.")) {
                                        return 0;
                                    }
                                    match key {
                                        Some("default.audio.sink") => e.default_sink = name,
                                        Some("default.audio.source") => e.default_source = name,
                                        _ => {}
                                    }
                                    0
                                })
                                .register();
                            e.metadata = Some((md, Box::new(listener)));
                        }
                    }
                    _ => {}
                }
            })
            .global_remove(move |id| {
                let mut e = engine_rm.borrow_mut();
                let removed_name = e.model.nodes.get(&id).map(|n| n.name.clone());
                e.model.remove_global(id);
                {
                    let Engine { links, model, .. } = &mut *e;
                    links.prune_dead(model);
                }
                if let Some(name) = removed_name {
                    // Drop stale proxies so the node re-binds if it reappears
                    // (device replug, strip/bus module reload). Only for the
                    // node we bound: one that merely shares its name may go
                    // away without taking our controls with it.
                    if e.nodes.get(&name).is_some_and(|(bound, _)| *bound == id) {
                        e.nodes.remove(&name);
                    }
                    let mut changed = false;
                    for s in &mut e.app.strips {
                        if s.hw_key.as_deref() == Some(name.as_str()) {
                            s.online = false;
                            changed = true;
                        }
                    }
                    if e.built {
                        if changed {
                            tracing::info!("device {name} disappeared");
                        }
                        if name.starts_with("lm.fx.") {
                            e.reconcile(); // route around the rack that left
                        }
                        e.send_state();
                    }
                }
            })
            .register()
    };

    // --- initial enumeration done -> build graph ---
    let _core_listener = {
        let engine = engine.clone();
        core.add_listener_local()
            .done(move |_id, _seq| {
                engine.borrow_mut().build_graph();
            })
            .register()
    };
    core.sync(0)?;

    // --- commands from the Tauri side ---
    let _attached = {
        let engine = engine.clone();
        let ml = mainloop.clone();
        cmd_rx.attach(mainloop.loop_(), move |cmd| {
            if matches!(cmd, EngineCommand::Shutdown) {
                let mut e = engine.borrow_mut();
                e.save_now();
                // Saves each rack and closes its Carla (FxHost's Drop).
                e.fx_hosts.clear();
                drop(e);
                ml.quit();
                return;
            }
            engine.borrow_mut().handle(cmd);
        })
    };

    // --- 30 Hz meter drain ---
    let timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if !e.built || !e.meters_on {
                return;
            }
            let frame = e.meter_frame();
            let _ = e.evt_tx.send(EngineEvent::Meters(frame));
        })
    };
    timer
        .update_timer(Some(Duration::from_millis(33)), Some(Duration::from_millis(33)))
        .into_result()?;

    // Plugin racks: Carla's OSC messages, and racks that quit.
    let fx_timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if !e.fx_hosts.is_empty() {
                e.poll_fx();
            }
        })
    };
    fx_timer
        .update_timer(Some(Duration::from_millis(100)), Some(Duration::from_millis(100)))
        .into_result()?;

    // Debounced profile auto-save.
    let save_timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if e.built && e.dirty {
                e.save_now();
            }
        })
    };
    save_timer
        .update_timer(Some(Duration::from_secs(5)), Some(Duration::from_secs(5)))
        .into_result()?;

    tracing::info!("engine running");
    mainloop.run();
    tracing::info!("engine stopped");
    Ok(())
}

/// Metadata values look like `{"name":"alsa_output.foo"}`.
fn parse_default_name(value: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(value)
        .ok()?
        .get("name")?
        .as_str()
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(live: bool, to: &[BusId]) -> StripPlan {
        StripPlan {
            out: "lm.strip.1.out".into(),
            fx: "lm.fx.s1".into(),
            live,
            tap: Some("lm.tap.s1".into()),
            routes: routes(to),
        }
    }

    fn bus(id: BusId, live: bool) -> (BusId, String, String, bool) {
        let b = id.node_base();
        (id, format!("{b}.in"), format!("lm.fx.{}", &b["lm.bus.".len()..]), live)
    }

    fn on(plan: &[(String, String, bool)]) -> Vec<(&str, &str)> {
        let mut v: Vec<_> = plan.iter().filter(|r| r.2).map(|r| (r.0.as_str(), r.1.as_str())).collect();
        v.sort();
        v
    }

    #[test]
    fn without_racks_strips_feed_buses_directly() {
        let plan = plan_routes(&[strip(false, &[BusId::A1])], &[bus(BusId::A1, false), bus(BusId::B1, false)]);
        assert_eq!(on(&plan), [("lm.strip.1.out", "lm.bus.a1.in"), ("lm.strip.1.out", "lm.tap.s1")]);
    }

    #[test]
    fn a_strip_rack_sits_between_the_strip_and_everything_after_it() {
        let plan = plan_routes(&[strip(true, &[BusId::A1, BusId::B1])], &[bus(BusId::A1, false), bus(BusId::B1, false)]);
        assert_eq!(
            on(&plan),
            [
                ("lm.fx.s1", "lm.bus.a1.in"),
                ("lm.fx.s1", "lm.bus.b1.in"),
                ("lm.fx.s1", "lm.tap.s1"),
                ("lm.strip.1.out", "lm.fx.s1"),
            ]
        );
    }

    #[test]
    fn a_bus_rack_takes_the_strips_and_feeds_the_bus() {
        let plan = plan_routes(&[strip(false, &[BusId::B1])], &[bus(BusId::A1, false), bus(BusId::B1, true)]);
        assert_eq!(
            on(&plan),
            [("lm.fx.b1", "lm.bus.b1.in"), ("lm.strip.1.out", "lm.fx.b1"), ("lm.strip.1.out", "lm.tap.s1")]
        );
    }

    /// Racks on both ends chain; a route that is off stays off through them.
    #[test]
    fn racks_chain_and_respect_the_routing_matrix() {
        let plan = plan_routes(&[strip(true, &[BusId::B1])], &[bus(BusId::A1, true), bus(BusId::B1, true)]);
        let on = on(&plan);
        assert!(on.contains(&("lm.fx.s1", "lm.fx.b1")));
        assert!(!on.iter().any(|r| r.1 == "lm.fx.a1"), "A1 is not routed: {on:?}");
        assert!(!on.iter().any(|r| r.0 == "lm.strip.1.out" && r.1 != "lm.fx.s1"), "{on:?}");
    }

    /// Every stale variant is explicitly cleared, so switching a rack off (or
    /// Carla dying) re-wires the direct route instead of leaving both.
    #[test]
    fn every_alternative_is_cleared() {
        let plan = plan_routes(&[strip(false, &[BusId::A1])], &[bus(BusId::A1, false)]);
        for (from, to) in [("lm.strip.1.out", "lm.fx.s1"), ("lm.fx.s1", "lm.bus.a1.in"), ("lm.fx.s1", "lm.tap.s1"), ("lm.strip.1.out", "lm.fx.a1")] {
            assert!(plan.iter().any(|r| r.0 == from && r.1 == to && !r.2), "{from} -> {to} not cleared");
        }
    }
}
