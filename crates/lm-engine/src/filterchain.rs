//! Loading `libpipewire-module-filter-chain` into our own context, and
//! building the SPA-JSON module args for strip/bus DSP graphs.
//!
//! Modules are loaded in-process so every virtual device dies with the app —
//! `pw-dump` must show zero `lm.*` nodes after exit.

use std::ffi::CString;
use std::ptr::NonNull;

use pipewire::context::ContextRc;
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ModuleError {
    #[error("module args contained an interior NUL byte")]
    BadArgs(#[from] std::ffi::NulError),
    #[error("pw_context_load_module failed: {0}")]
    LoadFailed(std::io::Error),
}

/// An in-process PipeWire module. Destroying this unloads the module and
/// removes every node it created from the graph.
///
/// Must be dropped before the [`ContextRc`] it was loaded into; holding a
/// clone of the context here guarantees that ordering.
pub struct LoadedModule {
    ptr: NonNull<pipewire::sys::pw_impl_module>,
    _context: ContextRc,
}

impl LoadedModule {
    pub fn load(context: &ContextRc, name: &str, args: &str) -> Result<Self, ModuleError> {
        let cname = CString::new(name)?;
        let cargs = CString::new(args)?;
        // SAFETY: context pointer is valid for the lifetime of ContextRc, and
        // we keep a ContextRc clone alive for as long as the module exists.
        let ptr = unsafe {
            pipewire::sys::pw_context_load_module(
                context.as_raw_ptr(),
                cname.as_ptr(),
                cargs.as_ptr(),
                std::ptr::null_mut(),
            )
        };
        match NonNull::new(ptr) {
            Some(ptr) => Ok(Self { ptr, _context: context.clone() }),
            None => Err(ModuleError::LoadFailed(std::io::Error::last_os_error())),
        }
    }
}

impl Drop for LoadedModule {
    fn drop(&mut self) {
        // SAFETY: ptr came from pw_context_load_module and the context is
        // still alive (we hold an Rc on it).
        unsafe { pipewire::sys::pw_impl_module_destroy(self.ptr.as_ptr()) };
    }
}

const LV2_GATE: &str = "http://lsp-plug.in/plugins/lv2/gate_stereo";
const LV2_COMP: &str = "http://lsp-plug.in/plugins/lv2/compressor_stereo";
const LV2_EQ: &str = "http://lsp-plug.in/plugins/lv2/para_equalizer_x8_stereo";
const LV2_LIMITER: &str = "http://lsp-plug.in/plugins/lv2/limiter_stereo";

/// Gains of the `monol` / `monor` mixers as `(key, value)` Props pairs.
///
/// Stereo passes L→L and R→R; mono sends (L+R)/2 to both sides, so a
/// centered (identical L/R) signal keeps its level.
pub fn mono_gains(mono: bool) -> [(&'static str, f32); 4] {
    let (own, other) = if mono { (0.5, 0.5) } else { (1.0, 0.0) };
    [("monol:Gain 1", own), ("monol:Gain 2", other), ("monor:Gain 1", other), ("monor:Gain 2", own)]
}

/// File name of the RNNoise LADSPA plugin (`noise-suppression-for-voice`).
pub const RNNOISE_LIB: &str = "librnnoise_ladspa.so";
/// Its stereo variant's label inside that library.
const RNNOISE_LABEL: &str = "noise_suppressor_stereo";

/// Where the RNNoise plugin lives, if installed: `$LADSPA_PATH` first, then
/// the usual system and per-user LADSPA directories.
pub fn find_rnnoise() -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("LADSPA_PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    dirs.extend(["/usr/lib/ladspa", "/usr/lib64/ladspa", "/usr/local/lib/ladspa", "/usr/lib/x86_64-linux-gnu/ladspa"].map(Into::into));
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(std::path::Path::new(&home).join(".ladspa"));
    }
    dirs.into_iter().map(|d| d.join(RNNOISE_LIB)).find(|p| p.is_file())
}

/// Width of the deep-bass bell: at +9 dB around 36 Hz it leaves 80 Hz within
/// about 1 dB, so it lifts the lows without the boom.
pub const BASS_Q: f32 = 1.4;

/// Props pairs for the bus limiter. Both extras below are on by default in the
/// plugin: automatic level regulation pulls loud material down long before the
/// threshold, ducking the whole mix, and boost adds the threshold back as
/// gain, so the output would peak at 0 dBFS instead of at the threshold.
pub fn limiter_pairs(l: &lm_protocol::LimiterParams) -> [(&'static str, f32); 5] {
    [
        ("lim:enabled", l.enabled as u32 as f32),
        ("lim:th", crate::params::db_to_linear(l.threshold_db)),
        ("lim:rt", l.release_ms),
        ("lim:alr", 0.0),
        ("lim:boost", 0.0),
    ]
}

/// The deep-bass stage, per channel: a trim (`btl`/`btr`) into a peaking
/// biquad (`bassl`/`bassr`). Builtin filters, so it needs no plugin. Fed by
/// `eq`; starts flat and is driven by [`bass_pairs`].
fn bass_nodes() -> [serde_json::Value; 4] {
    let trim = |name: &str| json!({ "type": "builtin", "name": name, "label": "mixer", "control": { "Gain 1": 1.0 } });
    let bell = |name: &str| {
        json!({ "type": "builtin", "name": name, "label": "bq_peaking",
                "control": { "Freq": 36.0, "Q": BASS_Q, "Gain": 0.0 } })
    };
    [trim("btl"), trim("btr"), bell("bassl"), bell("bassr")]
}

fn bass_links() -> [serde_json::Value; 4] {
    [
        json!({ "output": "eq:out_l", "input": "btl:In 1" }),
        json!({ "output": "eq:out_r", "input": "btr:In 1" }),
        json!({ "output": "btl:Out", "input": "bassl:In" }),
        json!({ "output": "btr:Out", "input": "bassr:In" }),
    ]
}

/// Props pairs for the deep-bass stage. Off is exactly flat.
pub fn bass_pairs(b: &lm_protocol::BassParams) -> [(&'static str, f32); 6] {
    let gain = if b.enabled { b.gain_db.clamp(0.0, 12.0) } else { 0.0 };
    let freq = b.freq_hz.clamp(25.0, 55.0);
    let trim = crate::params::db_to_linear(if b.headroom { -gain } else { 0.0 });
    [
        ("btl:Gain 1", trim),
        ("btr:Gain 1", trim),
        ("bassl:Freq", freq),
        ("bassr:Freq", freq),
        ("bassl:Gain", gain),
        ("bassr:Gain", gain),
    ]
}

/// The input-strip DSP graph:
/// mono switch → [denoise] → gate → comp → de-esser → EQ → deep bass.
///
/// The mono switch is two builtin mixers fed by both channels. A graph input
/// maps to exactly one port, so each channel enters through a `copy` node
/// whose output fans out to both mixers. They start in stereo; the engine
/// flips them with [`mono_gains`].
///
/// `denoise` is the RNNoise plugin's path. It is only in the graph while
/// DENOISE is on, so an idle strip costs no neural-network CPU.
fn strip_graph(denoise: Option<&str>) -> serde_json::Value {
    let stereo = mono_gains(false);
    let mut nodes = vec![
        json!({ "type": "builtin", "name": "inl",   "label": "copy" }),
        json!({ "type": "builtin", "name": "inr",   "label": "copy" }),
        json!({ "type": "builtin", "name": "monol", "label": "mixer",
                "control": { "Gain 1": stereo[0].1, "Gain 2": stereo[1].1 } }),
        json!({ "type": "builtin", "name": "monor", "label": "mixer",
                "control": { "Gain 1": stereo[2].1, "Gain 2": stereo[3].1 } }),
    ];
    let mut links = vec![
        json!({ "output": "inl:Out", "input": "monol:In 1" }),
        json!({ "output": "inl:Out", "input": "monor:In 1" }),
        json!({ "output": "inr:Out", "input": "monol:In 2" }),
        json!({ "output": "inr:Out", "input": "monor:In 2" }),
    ];
    if let Some(path) = denoise {
        nodes.push(json!({ "type": "ladspa", "name": "dn", "plugin": path, "label": RNNOISE_LABEL }));
        links.extend([
            json!({ "output": "monol:Out", "input": "dn:Input (L)" }),
            json!({ "output": "monor:Out", "input": "dn:Input (R)" }),
            json!({ "output": "dn:Output (L)", "input": "gate:in_l" }),
            json!({ "output": "dn:Output (R)", "input": "gate:in_r" }),
        ]);
    } else {
        links.extend([
            json!({ "output": "monol:Out", "input": "gate:in_l" }),
            json!({ "output": "monor:Out", "input": "gate:in_r" }),
        ]);
    }
    nodes.extend([
        json!({ "type": "lv2", "name": "gate",  "plugin": LV2_GATE }),
        json!({ "type": "lv2", "name": "comp",  "plugin": LV2_COMP }),
        json!({ "type": "lv2", "name": "deess", "plugin": LV2_COMP }),
        json!({ "type": "lv2", "name": "eq",    "plugin": LV2_EQ }),
    ]);
    nodes.extend(bass_nodes());
    links.extend(bass_links());
    links.extend([
        json!({ "output": "gate:out_l",  "input": "comp:in_l" }),
        json!({ "output": "gate:out_r",  "input": "comp:in_r" }),
        json!({ "output": "comp:out_l",  "input": "deess:in_l" }),
        json!({ "output": "comp:out_r",  "input": "deess:in_r" }),
        json!({ "output": "deess:out_l", "input": "eq:in_l" }),
        json!({ "output": "deess:out_r", "input": "eq:in_r" }),
    ]);
    json!({
        "nodes": nodes,
        "links": links,
        "inputs":  [ "inl:In", "inr:In" ],
        "outputs": [ "bassl:Out", "bassr:Out" ],
    })
}

/// Props pairs for the de-esser. It is a second LSP compressor, keyed on a
/// 24 dB/oct high-passed peak sidechain with fast timing, so only loud
/// sibilance pulls the level down.
pub fn deess_pairs(d: &lm_protocol::DeessParams) -> Vec<(&'static str, f32)> {
    vec![
        ("deess:enabled", d.enabled as u32 as f32),
        ("deess:cm", 0.0),  // downward
        ("deess:scm", 0.0), // peak
        ("deess:shpm", 2.0), // 24 dB/oct
        ("deess:shpf", d.freq_hz.clamp(1000.0, 16000.0)),
        ("deess:slpm", 0.0),
        ("deess:al", crate::params::db_to_linear(d.threshold_db)),
        ("deess:cr", d.ratio.clamp(1.0, 20.0)),
        ("deess:at", 1.0),
        ("deess:rt", 40.0),
        ("deess:mk", 1.0),
    ]
}

/// Props pairs for the RNNoise node (only meaningful while it is loaded).
/// `Dry Mix` exists from noise-suppression-for-voice 1.21; older builds
/// ignore it and always run at full strength.
pub fn denoise_pairs(d: &lm_protocol::DenoiseParams) -> Vec<(&'static str, f32)> {
    vec![
        ("dn:VAD Threshold (%)", d.voice_gate.clamp(0.0, 95.0).round()),
        ("dn:VAD Grace Period (ms)", d.grace_ms.clamp(0.0, 1000.0).round()),
        ("dn:Retroactive VAD Grace (ms)", 0.0),
        ("dn:Dry Mix", 1.0 - d.amount.clamp(0.0, 100.0) / 100.0),
    ]
}

/// Module args for a virtual input strip: an `Audio/Sink` other apps play
/// into, processed through mono switch → gate → comp → EQ.
///
/// `sink_name` becomes the visible device (e.g. `lm.strip.v1`); the processed
/// output appears as stream node `<sink_name>.out`.
///
/// When `autoconnect_output` is true the output stream connects to the default
/// sink (useful for testing a strip in isolation before buses exist). In the
/// real graph it stays false and the routing matrix links it to bus inputs.
pub fn virtual_strip_args(sink_name: &str, label: &str, autoconnect_output: bool) -> String {
    let mut playback_props = json!({
        "node.name": format!("{sink_name}.out"),
        "node.description": format!("{label} (out)"),
        "media.class": "Stream/Output/Audio",
        "node.virtual": true,
            "state.restore-props": false,
        "node.dont-reconnect": true,
    });
    if !autoconnect_output {
        playback_props["node.autoconnect"] = json!(false);
    }
    json!({
        "node.description": label,
        "media.name": label,
        "filter.graph": strip_graph(None),
        "capture.props": {
            "node.name": sink_name,
            "node.description": label,
            "media.class": "Audio/Sink",
            "audio.position": [ "FL", "FR" ],
            "node.virtual": true,
            "state.restore-props": false,
        },
        "playback.props": playback_props,
    })
    .to_string()
}

/// Module args for a hardware input strip: captures from an existing source
/// node (`hw_target` = its `node.name`), processed through the same
/// DSP graph as virtual strips, plus RNNoise when `denoise` names the plugin.
/// Output appears as `<strip_name>.out`.
pub fn hardware_strip_args(strip_name: &str, label: &str, hw_target: &str, denoise: Option<&str>) -> String {
    json!({
        "node.description": label,
        "media.name": label,
        "filter.graph": strip_graph(denoise),
        "capture.props": {
            "node.name": format!("{strip_name}.cap"),
            "node.description": format!("{label} (capture)"),
            "target.object": hw_target,
            "stream.capture.sink": false,
            "node.dont-reconnect": true,
            "node.virtual": true,
            "state.restore-props": false,
        },
        "playback.props": {
            "node.name": format!("{strip_name}.out"),
            "node.description": format!("{label} (out)"),
            "media.class": "Stream/Output/Audio",
            "node.autoconnect": false,
            "node.dont-reconnect": true,
            "node.virtual": true,
            "state.restore-props": false,
        },
    })
    .to_string()
}

/// Module args for an output bus.
///
/// `hw_target` = Some(node.name of a hardware sink) makes an A-bus whose
/// output plays to that device; None makes a B-bus that appears as a
/// microphone (`media.class = Audio/Source`) for Discord/OBS/etc. Both
/// run EQ → deep bass → limiter, in that order so a boost cannot clip the output.
pub fn bus_args(bus_name: &str, label: &str, hw_target: Option<&str>) -> String {
    let playback_props = match hw_target {
        Some(target) => json!({
            "node.name": format!("{bus_name}.out"),
            "node.description": format!("{label} (out)"),
            "target.object": target,
            "node.dont-reconnect": true,
            "node.virtual": true,
            "state.restore-props": false,
        }),
        None => json!({
            "node.name": bus_name,
            "node.description": label,
            "media.class": "Audio/Source",
            "audio.position": [ "FL", "FR" ],
            "node.virtual": true,
            "state.restore-props": false,
        }),
    };
    let mut nodes = vec![
        json!({ "type": "lv2", "name": "eq",  "plugin": LV2_EQ }),
        json!({ "type": "lv2", "name": "lim", "plugin": LV2_LIMITER }),
    ];
    nodes.extend(bass_nodes());
    let mut links = vec![
        json!({ "output": "bassl:Out", "input": "lim:in_l" }),
        json!({ "output": "bassr:Out", "input": "lim:in_r" }),
    ];
    links.extend(bass_links());
    json!({
        "node.description": label,
        "media.name": label,
        "filter.graph": {
            "nodes": nodes,
            "links": links,
            "inputs":  [ "eq:in_l", "eq:in_r" ],
            "outputs": [ "lim:out_l", "lim:out_r" ],
        },
        "capture.props": {
            "node.name": format!("{bus_name}.in"),
            "node.description": format!("{label} (in)"),
            "media.class": "Stream/Input/Audio",
            "node.autoconnect": false,
            "node.dont-reconnect": true,
            "node.virtual": true,
            "state.restore-props": false,
        },
        "playback.props": playback_props,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn parse(args: &str) -> Value {
        serde_json::from_str(args).expect("module args must be valid JSON")
    }

    fn every_props_block(v: &Value) -> Vec<&Value> {
        ["capture.props", "playback.props"].iter().filter_map(|k| v.get(k)).collect()
    }

    fn all_args() -> Vec<(&'static str, String)> {
        vec![
            ("virtual strip", virtual_strip_args("lm.strip.1", "System", false)),
            ("virtual strip autoconnected", virtual_strip_args("lm.strip.1", "System", true)),
            ("hardware strip", hardware_strip_args("lm.strip.2", "Mic", "alsa_input.usb-foo", None)),
            ("A bus", bus_args("lm.bus.a1", "Speakers", Some("alsa_output.usb-foo"))),
            ("B bus", bus_args("lm.bus.b1", "Stream Mic", None)),
        ]
    }

    /// WirePlumber's restore-stream overwrites volume/mute on node appearance.
    /// Every node we create must opt out, or the mixer fights the session
    /// manager on every device change.
    #[test]
    fn every_node_opts_out_of_wireplumber_restore() {
        for (what, args) in all_args() {
            let v = parse(&args);
            let blocks = every_props_block(&v);
            assert_eq!(blocks.len(), 2, "{what}: expected capture + playback props");
            for props in blocks {
                assert_eq!(
                    props.get("state.restore-props"),
                    Some(&Value::Bool(false)),
                    "{what}: node {:?} would let WirePlumber restore our volume",
                    props.get("node.name")
                );
            }
        }
    }

    #[test]
    fn every_node_is_marked_virtual() {
        for (what, args) in all_args() {
            let v = parse(&args);
            for props in every_props_block(&v) {
                assert_eq!(props.get("node.virtual"), Some(&Value::Bool(true)), "{what}");
            }
        }
    }

    /// Node names are the identity the profile, routing matrix, and meter taps
    /// all key on — they must match the helpers in lm-protocol exactly.
    #[test]
    fn virtual_strip_names_sink_and_output() {
        let v = parse(&virtual_strip_args("lm.strip.3", "Music", false));
        assert_eq!(v["capture.props"]["node.name"], "lm.strip.3");
        assert_eq!(v["capture.props"]["media.class"], "Audio/Sink", "apps must be able to play into it");
        assert_eq!(v["playback.props"]["node.name"], "lm.strip.3.out");
        assert_eq!(v["playback.props"]["media.class"], "Stream/Output/Audio");
    }

    #[test]
    fn hardware_strip_captures_from_its_target() {
        let v = parse(&hardware_strip_args("lm.strip.1", "Mic", "alsa_input.usb-zoom", None));
        assert_eq!(v["capture.props"]["node.name"], "lm.strip.1.cap");
        assert_eq!(v["capture.props"]["target.object"], "alsa_input.usb-zoom");
        assert_eq!(v["capture.props"]["stream.capture.sink"], Value::Bool(false), "capture the source, not its monitor");
        assert_eq!(v["playback.props"]["node.name"], "lm.strip.1.out");
    }

    /// The routing matrix owns every link; letting the session manager
    /// autoconnect strip outputs would duplicate audio paths.
    #[test]
    fn strip_outputs_do_not_autoconnect() {
        for args in [
            virtual_strip_args("lm.strip.1", "System", false),
            hardware_strip_args("lm.strip.2", "Mic", "alsa_input.usb-foo", None),
        ] {
            let v = parse(&args);
            assert_eq!(v["playback.props"]["node.autoconnect"], Value::Bool(false));
        }
    }

    /// The isolation escape hatch used by the spike example.
    #[test]
    fn autoconnect_flag_opens_the_output() {
        let v = parse(&virtual_strip_args("lm.strip.1", "System", true));
        assert!(v["playback.props"].get("node.autoconnect").is_none());
    }

    #[test]
    fn a_bus_plays_to_hardware() {
        let v = parse(&bus_args("lm.bus.a1", "Speakers", Some("alsa_output.hdmi")));
        assert_eq!(v["capture.props"]["node.name"], "lm.bus.a1.in");
        assert_eq!(v["playback.props"]["node.name"], "lm.bus.a1.out");
        assert_eq!(v["playback.props"]["target.object"], "alsa_output.hdmi");
    }

    /// B buses are the virtual microphones Discord/OBS select; the node must
    /// carry the bus name itself, since that is what `tap_node` meters.
    #[test]
    fn b_bus_is_a_virtual_microphone() {
        let v = parse(&bus_args("lm.bus.b1", "Stream Mic", None));
        assert_eq!(v["playback.props"]["node.name"], "lm.bus.b1");
        assert_eq!(v["playback.props"]["media.class"], "Audio/Source");
        assert!(v["playback.props"].get("target.object").is_none());
    }

    #[test]
    fn strip_dsp_chain_is_gate_then_comp_then_deess_then_eq() {
        let v = parse(&virtual_strip_args("lm.strip.1", "System", false));
        let names: Vec<&str> = v["filter.graph"]["nodes"]
            .as_array()
            .expect("nodes array")
            .iter()
            .map(|n| n["name"].as_str().expect("node name"))
            .collect();
        assert_eq!(names, ["inl", "inr", "monol", "monor", "gate", "comp", "deess", "eq", "btl", "btr", "bassl", "bassr"]);
        // The Props keys the engine writes are "<node>:<port>"; these prefixes
        // are the contract between filterchain.rs and engine.rs.
        assert_eq!(v["filter.graph"]["inputs"][0], "inl:In");
        assert_eq!(v["filter.graph"]["outputs"][0], "bassl:Out");
    }

    #[test]
    fn bus_dsp_starts_at_eq_and_ends_at_limiter() {
        for target in [Some("alsa_output.hdmi"), None] {
            let v = parse(&bus_args("lm.bus.x", "Bus", target));
            let g = &v["filter.graph"];
            assert_eq!((&g["nodes"][0]["name"], &g["nodes"][1]["name"]), (&json!("eq"), &json!("lim")));
            assert_eq!(g["inputs"][0], "eq:in_l");
            assert_eq!(g["outputs"][0], "lim:out_l", "the limiter must have the last word");
        }
    }

    /// Each channel goes EQ → trim → bell → limiter, never around it.
    #[test]
    fn bass_sits_between_eq_and_limiter() {
        let v = parse(&bus_args("lm.bus.b1", "Bus", None));
        let links = links_of(&v);
        for (o, i) in [("eq:out_l", "btl:In 1"), ("btl:Out", "bassl:In"), ("bassl:Out", "lim:in_l"),
                       ("eq:out_r", "btr:In 1"), ("btr:Out", "bassr:In"), ("bassr:Out", "lim:in_r")] {
            assert!(links.iter().any(|(a, b)| a == o && b == i), "{o} -> {i}");
        }
        assert!(!links.iter().any(|(a, b)| a.starts_with("eq:") && b.starts_with("lim:")));
    }

    #[test]
    fn limiter_only_catches_peaks() {
        let p: std::collections::HashMap<_, _> = limiter_pairs(&Default::default()).into_iter().collect();
        assert_eq!(p["lim:alr"], 0.0, "level regulation ducks the mix");
        assert_eq!(p["lim:boost"], 0.0, "boost moves the ceiling off the threshold");
        assert!((p["lim:th"] - 0.891).abs() < 1e-3);
    }

    #[test]
    fn bass_headroom_trims_by_exactly_the_boost() {
        let get = |b| bass_pairs(&b).into_iter().collect::<std::collections::HashMap<_, _>>();
        let on = lm_protocol::BassParams { enabled: true, freq_hz: 36.0, gain_db: 6.0, headroom: true };
        let p = get(on);
        assert_eq!((p["bassl:Gain"], p["bassr:Gain"]), (6.0, 6.0), "biquad gain is in dB");
        assert!((p["btl:Gain 1"] - 0.501).abs() < 1e-3);
        assert_eq!(get(lm_protocol::BassParams { headroom: false, ..on })["btl:Gain 1"], 1.0);
        let off = get(lm_protocol::BassParams { enabled: false, ..on });
        assert_eq!((off["bassl:Gain"], off["btr:Gain 1"]), (0.0, 1.0), "off must be exactly flat");
    }

    #[test]
    fn module_args_reject_interior_nul() {
        // LoadedModule::load builds a CString; a NUL must surface as BadArgs
        // rather than a panic. (Labels come from user-editable profiles.)
        let err = CString::new("has\0nul").unwrap_err();
        let module_err: ModuleError = err.into();
        assert!(matches!(module_err, ModuleError::BadArgs(_)));
    }
    /// Each channel must reach both mixers, and each mixer one side of the
    /// gate, or mono could only ever be half a mix.
    #[test]
    fn mono_switch_feeds_both_channels_to_both_sides() {
        let v = parse(&hardware_strip_args("lm.strip.1", "Mic", "alsa_input.usb-foo", None));
        let links: Vec<(String, String)> = v["filter.graph"]["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["output"].as_str().unwrap().into(), l["input"].as_str().unwrap().into()))
            .collect();
        let has = |o: &str, i: &str| links.iter().any(|(a, b)| a == o && b == i);
        for (src, port) in [("inl:Out", "In 1"), ("inr:Out", "In 2")] {
            assert!(has(src, &format!("monol:{port}")), "{src} -> monol");
            assert!(has(src, &format!("monor:{port}")), "{src} -> monor");
        }
        assert!(has("monol:Out", "gate:in_l"));
        assert!(has("monor:Out", "gate:in_r"));
    }

    #[test]
    fn strips_start_in_stereo() {
        let v = parse(&virtual_strip_args("lm.strip.6", "System", false));
        let nodes = v["filter.graph"]["nodes"].as_array().unwrap();
        let ctl = |name: &str| nodes.iter().find(|n| n["name"] == name).unwrap()["control"].clone();
        assert_eq!(ctl("monol"), json!({ "Gain 1": 1.0, "Gain 2": 0.0 }));
        assert_eq!(ctl("monor"), json!({ "Gain 1": 0.0, "Gain 2": 1.0 }));
    }

    #[test]
    fn mono_gains_average_the_channels() {
        let g = mono_gains(true);
        assert!(g.iter().all(|(_, v)| *v == 0.5), "{g:?}");
        let stereo = mono_gains(false);
        assert_eq!(stereo, [("monol:Gain 1", 1.0), ("monol:Gain 2", 0.0), ("monor:Gain 1", 0.0), ("monor:Gain 2", 1.0)]);
    }

    fn links_of(v: &Value) -> Vec<(String, String)> {
        v["filter.graph"]["links"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["output"].as_str().unwrap().into(), l["input"].as_str().unwrap().into()))
            .collect()
    }

    /// RNNoise sits between the mono switch and the gate, so the gate and
    /// voice gate see the cleaned signal; without it the chain is unchanged.
    #[test]
    fn denoise_slots_in_before_the_gate_only_when_on() {
        let path = "/usr/lib/ladspa/librnnoise_ladspa.so";
        let v = parse(&hardware_strip_args("lm.strip.1", "Mic", "alsa_input.usb-foo", Some(path)));
        let nodes = v["filter.graph"]["nodes"].as_array().unwrap();
        let dn = nodes.iter().find(|n| n["name"] == "dn").expect("dn node");
        assert_eq!(dn["type"], "ladspa");
        assert_eq!(dn["plugin"], path);
        assert_eq!(dn["label"], "noise_suppressor_stereo");
        let links = links_of(&v);
        let has = |o: &str, i: &str| links.iter().any(|(a, b)| a == o && b == i);
        assert!(has("monol:Out", "dn:Input (L)") && has("monor:Out", "dn:Input (R)"));
        assert!(has("dn:Output (L)", "gate:in_l") && has("dn:Output (R)", "gate:in_r"));
        assert!(!has("monol:Out", "gate:in_l"), "dry path must not bypass the denoiser");
        // Every gate input has exactly one feeder either way.
        for args in [
            hardware_strip_args("lm.strip.1", "Mic", "alsa_input.usb-foo", None),
            hardware_strip_args("lm.strip.1", "Mic", "alsa_input.usb-foo", Some(path)),
        ] {
            let links = links_of(&parse(&args));
            for port in ["gate:in_l", "gate:in_r", "eq:in_l", "eq:in_r"] {
                assert_eq!(links.iter().filter(|(_, i)| i == port).count(), 1, "{port}");
            }
        }
        let off = parse(&hardware_strip_args("lm.strip.1", "Mic", "alsa_input.usb-foo", None));
        assert!(off["filter.graph"]["nodes"].as_array().unwrap().iter().all(|n| n["name"] != "dn"));
    }

    #[test]
    fn deess_keys_on_a_high_passed_sidechain() {
        let d = lm_protocol::DeessParams { enabled: true, threshold_db: -20.0, freq_hz: 7000.0, ratio: 8.0 };
        let p: std::collections::HashMap<_, _> = deess_pairs(&d).into_iter().collect();
        assert_eq!(p["deess:enabled"], 1.0);
        assert_eq!(p["deess:shpm"], 2.0, "sidechain HPF on, 24 dB/oct");
        assert_eq!(p["deess:shpf"], 7000.0);
        assert!((p["deess:al"] - 0.1).abs() < 1e-4, "threshold is linear for LSP");
        assert_eq!(p["deess:cr"], 8.0);
        assert!(p.keys().all(|k| k.starts_with("deess:")), "must never touch the main compressor");
    }

    #[test]
    fn denoise_amount_maps_to_dry_mix() {
        let full = lm_protocol::DenoiseParams { enabled: true, amount: 100.0, voice_gate: 0.0, grace_ms: 200.0 };
        let p: std::collections::HashMap<_, _> = denoise_pairs(&full).into_iter().collect();
        assert_eq!(p["dn:Dry Mix"], 0.0);
        assert_eq!(p["dn:VAD Threshold (%)"], 0.0, "default is pure noise removal, no voice gate");
        let half = lm_protocol::DenoiseParams { amount: 50.0, voice_gate: 120.0, ..full };
        let p: std::collections::HashMap<_, _> = denoise_pairs(&half).into_iter().collect();
        assert_eq!(p["dn:Dry Mix"], 0.5);
        assert_eq!(p["dn:VAD Threshold (%)"], 95.0, "clamped below the plugin's 99% ceiling");
    }
}
