//! Shared types between the audio engine, the Tauri shell, and (via serde)
//! the frontend. Serialization is camelCase to match the TypeScript mirror in
//! `src/lib/types.ts` — keep the two in sync.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BusId {
    A1,
    A2,
    A3,
    A4,
    A5,
    B1,
    B2,
    B3,
}

impl BusId {
    /// VoiceMeeter Potato layout: five hardware outputs, three virtual mics.
    pub const ALL: [BusId; 8] =
        [BusId::A1, BusId::A2, BusId::A3, BusId::A4, BusId::A5, BusId::B1, BusId::B2, BusId::B3];

    /// A buses feed a hardware sink; B buses are virtual sources (mics).
    pub fn is_hardware(&self) -> bool {
        matches!(self, BusId::A1 | BusId::A2 | BusId::A3 | BusId::A4 | BusId::A5)
    }

    /// Lowercase node-name fragment: `lm.bus.a1`.
    pub fn node_base(&self) -> String {
        format!("lm.bus.{}", format!("{self:?}").to_lowercase())
    }
}

pub type StripId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StripKind {
    /// Appears as an Audio/Sink other apps can play into.
    Virtual,
    /// Captures from a hardware (or any existing) source node.
    Hardware,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateParams {
    pub enabled: bool,
    pub threshold_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
}

impl Default for GateParams {
    fn default() -> Self {
        Self { enabled: false, threshold_db: -40.0, attack_ms: 20.0, release_ms: 100.0, hold_ms: 50.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompParams {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

impl Default for CompParams {
    fn default() -> Self {
        Self { enabled: false, threshold_db: -18.0, ratio: 4.0, attack_ms: 20.0, release_ms: 100.0, makeup_db: 0.0 }
    }
}

/// AI noise removal (RNNoise, via the `noise-suppression-for-voice` LADSPA
/// plugin). Hardware strips only: switching it on or off reloads the strip's
/// module, which would knock apps off a virtual strip's sink.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DenoiseParams {
    pub enabled: bool,
    /// 0..=100 %: how much of the denoised signal replaces the dry one.
    pub amount: f32,
    /// 0..=95 %: voice probability below which the output is silenced.
    /// 0 is pure noise removal; higher values also gate out non-speech.
    pub voice_gate: f32,
    /// How long the voice gate stays open after speech stops.
    pub grace_ms: f32,
}

impl Default for DenoiseParams {
    fn default() -> Self {
        Self { enabled: false, amount: 100.0, voice_gate: 0.0, grace_ms: 200.0 }
    }
}

/// De-esser: a wideband compressor keyed on a high-passed sidechain, so it
/// ducks the voice only while sibilance ("s", "sh") is loud.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeessParams {
    pub enabled: bool,
    pub threshold_db: f32,
    /// Sidechain high-pass corner: sibilance above this triggers it.
    pub freq_hz: f32,
    pub ratio: f32,
}

impl Default for DeessParams {
    fn default() -> Self {
        Self { enabled: false, threshold_db: -30.0, freq_hz: 6000.0, ratio: 6.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqBandKind {
    LowShelf,
    Peak,
    HighShelf,
}

impl EqBandKind {
    /// LSP para_equalizer `ft_N` filter-type value.
    pub fn lsp_filter_type(&self) -> f32 {
        match self {
            EqBandKind::Peak => 1.0,      // Bell
            EqBandKind::HighShelf => 3.0, // Hi-shelf
            EqBandKind::LowShelf => 5.0,  // Lo-shelf
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqBand {
    pub kind: EqBandKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqParams {
    pub enabled: bool,
    pub bands: Vec<EqBand>,
}

impl EqParams {
    /// Bands 4..8 are reserved for the voice-color pad (voice-tuned corners),
    /// independent of the four user-facing EQ-panel bands.
    pub fn color_defaults() -> [EqBand; 4] {
        [
            EqBand { kind: EqBandKind::LowShelf, freq_hz: 300.0, gain_db: 0.0, q: 0.7 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 400.0, gain_db: 0.0, q: 0.8 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 3000.0, gain_db: 0.0, q: 0.8 },
            EqBand { kind: EqBandKind::HighShelf, freq_hz: 3500.0, gain_db: 0.0, q: 0.7 },
        ]
    }
}

impl Default for EqParams {
    fn default() -> Self {
        let mut bands = vec![
            EqBand { kind: EqBandKind::LowShelf, freq_hz: 100.0, gain_db: 0.0, q: 0.7 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 400.0, gain_db: 0.0, q: 1.0 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 2500.0, gain_db: 0.0, q: 1.0 },
            EqBand { kind: EqBandKind::HighShelf, freq_hz: 8000.0, gain_db: 0.0, q: 0.7 },
        ];
        bands.extend(Self::color_defaults());
        Self { enabled: false, bands }
    }
}

/// Deep-bass boost: a narrow bell well below 80 Hz, after the EQ. Plain
/// linear filtering, so it adds no distortion and ducks nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BassParams {
    pub enabled: bool,
    /// Center of the boost, 25..=55 Hz.
    pub freq_hz: f32,
    /// 0..=12 dB.
    pub gain_db: f32,
    /// Turn the whole signal down by the boost, so the boosted lows peak no
    /// higher than before and never push a limiter into ducking the mix.
    pub headroom: bool,
}

impl Default for BassParams {
    fn default() -> Self {
        Self { enabled: false, freq_hz: 36.0, gain_db: 6.0, headroom: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimiterParams {
    pub enabled: bool,
    pub threshold_db: f32,
    pub release_ms: f32,
}

impl Default for LimiterParams {
    fn default() -> Self {
        Self { enabled: true, threshold_db: -1.0, release_ms: 50.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripState {
    pub id: StripId,
    pub kind: StripKind,
    pub label: String,
    /// Stable PipeWire identity (`node.name`) of the hardware source, for Hardware strips.
    pub hw_key: Option<String>,
    pub online: bool,
    pub gain_db: f32,
    pub mute: bool,
    pub solo: bool,
    /// Downmix the input to mono (L+R)/2 on both sides, before the DSP.
    /// `default` so profiles written before it existed still load.
    #[serde(default)]
    pub mono: bool,
    pub routes: BTreeMap<BusId, bool>,
    pub gate: GateParams,
    pub comp: CompParams,
    /// `default` so profiles written before the EQ existed still load.
    #[serde(default)]
    pub eq: EqParams,
    #[serde(default)]
    pub bass: BassParams,
    /// `default` so profiles written before it existed still load.
    #[serde(default)]
    pub denoise: DenoiseParams,
    #[serde(default)]
    pub deess: DeessParams,
    /// Plugin rack (VST3/LV2/CLAP… hosted by Carla) inserted after the
    /// strip's own DSP, before the routing matrix.
    #[serde(default)]
    pub fx: bool,
}

impl StripState {
    /// Base node name; virtual strips' sink node carries this name directly.
    pub fn node_base(&self) -> String {
        format!("lm.strip.{}", self.id)
    }

    /// Node that carries Props (volume/mute/filter params): the capture side.
    pub fn control_node(&self) -> String {
        match self.kind {
            StripKind::Virtual => self.node_base(),
            StripKind::Hardware => format!("{}.cap", self.node_base()),
        }
    }

    /// Node whose output ports feed the routing matrix.
    pub fn out_node(&self) -> String {
        format!("{}.out", self.node_base())
    }

    /// The strip's plugin rack: an external JACK client of this name.
    pub fn fx_node(&self) -> String {
        format!("lm.fx.s{}", self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BusState {
    pub id: BusId,
    pub label: String,
    /// `node.name` of the hardware sink this bus feeds. Always None for B
    /// buses (virtual sources); None on an A bus means "no device assigned".
    pub target_hw_key: Option<String>,
    pub online: bool,
    pub gain_db: f32,
    pub mute: bool,
    pub limiter: LimiterParams,
    /// `default` so profiles written before it existed still load.
    #[serde(default)]
    pub eq: EqParams,
    #[serde(default)]
    pub bass: BassParams,
    /// Plugin rack inserted on the bus input, before its EQ and limiter.
    #[serde(default)]
    pub fx: bool,
}

impl BusState {
    pub fn node_base(&self) -> String {
        self.id.node_base()
    }

    /// Mix-input node (also carries Props for gain/mute/EQ/limiter).
    pub fn in_node(&self) -> String {
        format!("{}.in", self.node_base())
    }

    /// The bus's plugin rack: an external JACK client of this name.
    pub fn fx_node(&self) -> String {
        format!("lm.fx.{}", format!("{:?}", self.id).to_lowercase())
    }

    /// Node whose output ports carry the post-limiter signal (meter tap point).
    pub fn tap_node(&self) -> String {
        if self.id.is_hardware() {
            format!("{}.out", self.node_base())
        } else {
            self.node_base()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub node_name: String,
    pub description: String,
    pub media_class: String,
    pub serial: u64,
    pub channels: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub strips: Vec<StripState>,
    pub buses: Vec<BusState>,
    pub devices: Vec<DeviceInfo>,
    pub profile_name: String,
    /// True while linuxmeeter's System strip is the system default output.
    pub take_default_output: bool,
    /// The RNNoise plugin was found, so hardware strips can use DENOISE.
    #[serde(default)]
    pub denoise_available: bool,
    /// Whether Carla (the plugin host behind FX) is installed.
    #[serde(default)]
    pub fx_available: bool,
    /// Plugin racks that are switched on, by `fx_node()` name.
    #[serde(default)]
    pub fx_status: BTreeMap<String, FxStatus>,
}

/// Where a switched-on plugin rack is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxStatus {
    /// Carla is starting, or its ports are not there yet: audio bypasses it.
    Starting,
    /// Audio flows through the rack.
    Running,
    /// Carla could not be started (not installed, or it quit).
    Failed,
}

/// One batched meter update, ~30/s. Channel layout: [peakL, peakR, rmsL, rmsR]
/// in dBFS; entries follow `AppState.strips` / `AppState.buses` order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterFrame {
    pub seq: u32,
    pub strips: Vec<[f32; 4]>,
    pub buses: Vec<[f32; 4]>,
}

/// A strip or a bus, as sent by the frontend: `{"strip": 3}` or `{"bus": "A1"}`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Target {
    Strip { strip: StripId },
    Bus { bus: BusId },
}

/// Commands into the engine thread.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EngineCommand {
    SetGain { target: Target, db: f32 },
    SetMute { target: Target, mute: bool },
    SetSolo { strip: StripId, solo: bool },
    SetMono { strip: StripId, mono: bool },
    SetRoute { strip: StripId, bus: BusId, on: bool },
    SetGateParams { strip: StripId, params: GateParams },
    SetCompParams { strip: StripId, params: CompParams },
    /// Turning it on or off reloads the (hardware) strip's module.
    SetDenoiseParams { strip: StripId, params: DenoiseParams },
    SetDeessParams { strip: StripId, params: DeessParams },
    SetEqParams { target: Target, params: EqParams },
    SetBassParams { target: Target, params: BassParams },
    SetLimiterParams { bus: BusId, params: LimiterParams },
    /// Point a hardware strip at a different capture device (module reload).
    SetStripDevice { strip: StripId, hw_key: String },
    /// Point an A-bus at a different output device (module reload).
    SetBusTarget { bus: BusId, hw_key: String },
    /// Make the System strip the system-wide default output (VoiceMeeter
    /// style: all desktop audio flows through the mixer), or restore the
    /// previous hardware default.
    SetDefaultOutput { on: bool },
    /// Start/stop the 30 Hz meter drain. Every frame costs a script evaluation
    /// in the webview, so a mixer sitting in the tray stops paying for meters
    /// nobody can see. Audio is unaffected either way.
    SetMetersEnabled { on: bool },
    /// Switch the plugin rack on a strip or bus on (start Carla and route
    /// through it) or off (save the rack and close Carla).
    SetFx { target: Target, on: bool },
    /// Show the plugin rack's window, switching the rack on if it is off.
    ShowFx { target: Target },
    /// Reply with the mixer as it is right now. `State` events lag behind it:
    /// gain and DSP changes do not send one. No reply until the graph is built.
    #[serde(skip)]
    Snapshot(std::sync::mpsc::Sender<AppState>),
    /// Become this mixer, without interrupting anything that stays the same.
    /// With different strips or buses it only takes effect after a restart.
    Restore { strips: Vec<StripState>, buses: Vec<BusState>, take_default_output: bool },
    Shutdown,
}

/// Events out of the engine thread.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EngineEvent {
    /// Full snapshot; sent on startup and after any state-affecting change.
    State(AppState),
    Meters(MeterFrame),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(id: StripId, kind: StripKind) -> StripState {
        StripState {
            id,
            kind,
            label: "Test".into(),
            hw_key: None,
            online: true,
            gain_db: 0.0,
            mute: false,
            solo: false,
            mono: false,
            routes: BusId::ALL.iter().map(|b| (*b, false)).collect(),
            gate: GateParams::default(),
            comp: CompParams::default(),
            eq: EqParams::default(),
            bass: Default::default(),
            denoise: Default::default(),
            deess: Default::default(),
            fx: false,
        }
    }

    fn bus(id: BusId, target: Option<&str>) -> BusState {
        BusState {
            id,
            label: "Test".into(),
            target_hw_key: target.map(String::from),
            online: true,
            gain_db: 0.0,
            mute: false,
            limiter: LimiterParams::default(),
            eq: EqParams::default(),
            bass: Default::default(),
            fx: false,
        }
    }

    // ---- node naming: the identity profiles, routes, and taps all key on ----

    #[test]
    fn virtual_strip_controls_its_sink_node_directly() {
        let s = strip(3, StripKind::Virtual);
        assert_eq!(s.node_base(), "lm.strip.3");
        assert_eq!(s.control_node(), "lm.strip.3", "the sink node carries Props");
        assert_eq!(s.out_node(), "lm.strip.3.out");
    }

    /// A hardware strip's Props live on the capture side, not the base name —
    /// writing to the wrong node makes every fader and DSP knob a no-op.
    #[test]
    fn hardware_strip_controls_its_capture_node() {
        let s = strip(1, StripKind::Hardware);
        assert_eq!(s.control_node(), "lm.strip.1.cap");
        assert_eq!(s.out_node(), "lm.strip.1.out");
    }

    #[test]
    fn bus_node_names_are_lowercase() {
        assert_eq!(BusId::A1.node_base(), "lm.bus.a1");
        assert_eq!(BusId::B2.node_base(), "lm.bus.b2");
    }

    /// A buses meter after their output node; B buses ARE the source node the
    /// world sees, so that is where the post-limiter signal is tapped.
    #[test]
    fn bus_tap_point_depends_on_bus_kind() {
        assert_eq!(bus(BusId::A1, Some("alsa_output.hdmi")).tap_node(), "lm.bus.a1.out");
        assert_eq!(bus(BusId::B1, None).tap_node(), "lm.bus.b1");
        assert_eq!(bus(BusId::A1, Some("x")).in_node(), "lm.bus.a1.in");
    }

    /// Carla registers under exactly this JACK client name, and the routes
    /// look the rack up by it.
    #[test]
    fn fx_rack_names_are_per_strip_and_bus() {
        assert_eq!(strip(3, StripKind::Hardware).fx_node(), "lm.fx.s3");
        assert_eq!(bus(BusId::B2, None).fx_node(), "lm.fx.b2");
    }

    /// Profiles written before FX existed still load, with the rack off.
    #[test]
    fn fx_defaults_off_in_old_profiles() {
        let mut v = serde_json::to_value(strip(1, StripKind::Virtual)).unwrap();
        v.as_object_mut().unwrap().remove("fx");
        let s: StripState = serde_json::from_value(v).unwrap();
        assert!(!s.fx);
    }

    #[test]
    fn strip_node_names_are_unique_per_strip() {
        let a = strip(1, StripKind::Virtual);
        let b = strip(2, StripKind::Virtual);
        assert_ne!(a.out_node(), b.out_node());
        assert_ne!(a.control_node(), b.control_node());
    }

    // ---- IPC contract with src/lib/types.ts --------------------------------

    /// `Target` is untagged: the frontend sends `{"strip": 3}` / `{"bus": "A1"}`.
    /// If this drifts, every command silently fails to deserialize.
    #[test]
    fn target_serializes_untagged() {
        assert_eq!(serde_json::to_string(&Target::Strip { strip: 3 }).unwrap(), r#"{"strip":3}"#);
        assert_eq!(serde_json::to_string(&Target::Bus { bus: BusId::A1 }).unwrap(), r#"{"bus":"A1"}"#);

        assert_eq!(
            serde_json::from_str::<Target>(r#"{"strip":7}"#).unwrap(),
            Target::Strip { strip: 7 }
        );
        assert_eq!(
            serde_json::from_str::<Target>(r#"{"bus":"B2"}"#).unwrap(),
            Target::Bus { bus: BusId::B2 }
        );
    }

    /// The TypeScript mirror expects camelCase. These are the exact keys
    /// `src/lib/types.ts` reads.
    #[test]
    fn app_state_uses_camel_case_keys() {
        let json = serde_json::to_value(AppState {
            strips: vec![strip(1, StripKind::Hardware)],
            buses: vec![bus(BusId::A1, Some("alsa_output.hdmi"))],
            devices: vec![DeviceInfo {
                node_name: "alsa_output.hdmi".into(),
                description: "HDMI".into(),
                media_class: "Audio/Sink".into(),
                serial: 42,
                channels: 2,
            }],
            profile_name: "Default".into(),
            take_default_output: true,
            denoise_available: true,
            fx_available: true,
            fx_status: [("lm.fx.s1".to_string(), FxStatus::Running)].into(),
        })
        .expect("serialize");

        assert!(json.get("profileName").is_some());
        assert!(json.get("takeDefaultOutput").is_some());
        assert!(json.get("denoiseAvailable").is_some());
        assert!(json.get("profile_name").is_none(), "snake_case would break the frontend");
        assert_eq!(json["fxAvailable"], true);
        assert_eq!(json["fxStatus"]["lm.fx.s1"], "running");

        let s = &json["strips"][0];
        for key in ["hwKey", "gainDb", "kind", "mono", "routes", "gate", "comp", "eq", "bass", "denoise", "deess", "fx"] {
            assert!(s.get(key).is_some(), "strip is missing {key}");
        }
        assert!(json["buses"][0].get("targetHwKey").is_some());
        assert!(json["buses"][0].get("eq").is_some());
        assert!(json["buses"][0].get("bass").is_some());
        assert!(json["devices"][0].get("nodeName").is_some());
        assert!(json["devices"][0].get("mediaClass").is_some());
    }

    /// StripKind is snake_case on the wire: types.ts declares "virtual" | "hardware".
    #[test]
    fn strip_kind_is_lowercase_on_the_wire() {
        assert_eq!(serde_json::to_value(StripKind::Virtual).unwrap(), "virtual");
        assert_eq!(serde_json::to_value(StripKind::Hardware).unwrap(), "hardware");
    }

    #[test]
    fn eq_band_kind_matches_the_typescript_union() {
        assert_eq!(serde_json::to_value(EqBandKind::LowShelf).unwrap(), "low_shelf");
        assert_eq!(serde_json::to_value(EqBandKind::Peak).unwrap(), "peak");
        assert_eq!(serde_json::to_value(EqBandKind::HighShelf).unwrap(), "high_shelf");
    }

    #[test]
    fn enhancement_params_use_camel_case_keys() {
        let dn = serde_json::to_value(DenoiseParams::default()).unwrap();
        for key in ["enabled", "amount", "voiceGate", "graceMs"] {
            assert!(dn.get(key).is_some(), "denoise is missing {key}");
        }
        let de = serde_json::to_value(DeessParams::default()).unwrap();
        for key in ["enabled", "thresholdDb", "freqHz", "ratio"] {
            assert!(de.get(key).is_some(), "deess is missing {key}");
        }
    }

    /// Profiles and backups from before DEEP BASS load with it off.
    #[test]
    fn bass_defaults_off_in_old_profiles() {
        for mut v in [
            serde_json::to_value(strip(1, StripKind::Virtual)).unwrap(),
            serde_json::to_value(bus(BusId::A1, None)).unwrap(),
        ] {
            let b = v.as_object_mut().unwrap().remove("bass").expect("bass is serialized");
            for key in ["enabled", "freqHz", "gainDb", "headroom"] {
                assert!(b.get(key).is_some(), "bass is missing {key}");
            }
            if v.get("targetHwKey").is_some() {
                assert!(!serde_json::from_value::<BusState>(v).unwrap().bass.enabled);
            } else {
                assert!(!serde_json::from_value::<StripState>(v).unwrap().bass.enabled);
            }
        }
    }

    /// Profiles saved before DENOISE / DE-ESS existed load with both off.
    #[test]
    fn old_strips_load_with_enhancements_off() {
        let mut v = serde_json::to_value(strip(1, StripKind::Hardware)).unwrap();
        v.as_object_mut().unwrap().remove("denoise");
        v.as_object_mut().unwrap().remove("deess");
        let s: StripState = serde_json::from_value(v).unwrap();
        assert_eq!(s.denoise, DenoiseParams::default());
        assert!(!s.denoise.enabled && !s.deess.enabled);
    }

    #[test]
    fn dsp_params_use_camel_case_keys() {
        let gate = serde_json::to_value(GateParams::default()).unwrap();
        for key in ["enabled", "thresholdDb", "attackMs", "releaseMs", "holdMs"] {
            assert!(gate.get(key).is_some(), "gate is missing {key}");
        }
        let comp = serde_json::to_value(CompParams::default()).unwrap();
        for key in ["thresholdDb", "ratio", "attackMs", "releaseMs", "makeupDb"] {
            assert!(comp.get(key).is_some(), "comp is missing {key}");
        }
        let lim = serde_json::to_value(LimiterParams::default()).unwrap();
        for key in ["enabled", "thresholdDb", "releaseMs"] {
            assert!(lim.get(key).is_some(), "limiter is missing {key}");
        }
    }

    #[test]
    fn meter_frame_round_trips() {
        let f = MeterFrame { seq: 9, strips: vec![[-6.0, -6.5, -9.0, -9.2]], buses: vec![[0.0; 4]] };
        let back: MeterFrame = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(back, f);
    }

    /// Commands are externally tagged; this is what src-tauri forwards.
    #[test]
    fn engine_commands_round_trip() {
        let cmds = vec![
            EngineCommand::SetGain { target: Target::Strip { strip: 1 }, db: -6.0 },
            EngineCommand::SetRoute { strip: 1, bus: BusId::B1, on: true },
            EngineCommand::SetEqParams { target: Target::Bus { bus: BusId::B1 }, params: EqParams::default() },
            EngineCommand::SetDefaultOutput { on: true },
            EngineCommand::SetMetersEnabled { on: false },
            EngineCommand::SetFx { target: Target::Strip { strip: 1 }, on: true },
            EngineCommand::ShowFx { target: Target::Bus { bus: BusId::A1 } },
            EngineCommand::Shutdown,
        ];
        for cmd in cmds {
            let text = serde_json::to_string(&cmd).expect("serialize");
            serde_json::from_str::<EngineCommand>(&text).expect("deserialize");
        }
    }

    // ---- DSP defaults -----------------------------------------------------

    /// Four user-facing EQ bands plus four reserved for the color pad. The pad
    /// drives indices 4..7 by number, so the count is load-bearing.
    #[test]
    fn eq_defaults_to_eight_bands_split_four_and_four() {
        let eq = EqParams::default();
        assert_eq!(eq.bands.len(), 8);
        assert_eq!(&eq.bands[4..], &EqParams::color_defaults()[..]);
        assert!(!eq.enabled);
    }

    #[test]
    fn eq_panel_bands_span_the_spectrum() {
        let eq = EqParams::default();
        assert_eq!(eq.bands[0].kind, EqBandKind::LowShelf);
        assert_eq!(eq.bands[3].kind, EqBandKind::HighShelf);
        let freqs: Vec<f32> = eq.bands[..4].iter().map(|b| b.freq_hz).collect();
        assert!(freqs.windows(2).all(|w| w[0] < w[1]), "bands must ascend: {freqs:?}");
    }

    /// These are LSP para_equalizer `ft_N` port values; a wrong number silently
    /// selects the wrong filter shape.
    #[test]
    fn lsp_filter_types_are_the_documented_values() {
        assert_eq!(EqBandKind::Peak.lsp_filter_type(), 1.0);
        assert_eq!(EqBandKind::HighShelf.lsp_filter_type(), 3.0);
        assert_eq!(EqBandKind::LowShelf.lsp_filter_type(), 5.0);
    }

    /// The limiter is the last thing before hardware and the virtual mic, so it
    /// defaults to on with headroom.
    #[test]
    fn limiter_defaults_to_enabled_with_headroom() {
        let l = LimiterParams::default();
        assert!(l.enabled);
        assert!(l.threshold_db < 0.0);
    }

    #[test]
    fn gate_and_comp_default_to_bypassed() {
        assert!(!GateParams::default().enabled);
        assert!(!CompParams::default().enabled);
    }

    #[test]
    fn bus_ids_cover_five_hardware_and_three_virtual() {
        assert_eq!(BusId::ALL.len(), 8);
        assert_eq!(BusId::ALL.iter().filter(|b| b.is_hardware()).count(), 5);
        assert_eq!(BusId::ALL.iter().filter(|b| !b.is_hardware()).count(), 3);
        assert_eq!(BusId::A5.node_base(), "lm.bus.a5");
        assert_eq!(BusId::B3.node_base(), "lm.bus.b3");
    }

    /// An A bus with no device yet still taps its `.out` node, never the
    /// virtual-source name.
    #[test]
    fn unassigned_a_bus_still_taps_out_node() {
        assert_eq!(bus(BusId::A4, None).tap_node(), "lm.bus.a4.out");
    }
}
