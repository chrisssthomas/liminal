use liminal_time::MusicalTime;
use liminal_tuning::{TuningDefinition, TuningOutputMode};
use serde::{Deserialize, Serialize};

pub const PROJECT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct EventId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PatternId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SceneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProceduralLaneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct EvolutionLaneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct ControllerMappingId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct TransformNodeId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct ReusableGraphId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct HarmonyLaneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct HarmonyChordId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct MotifLaneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct MotifVariationId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct DrumRoleLaneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct CrossTrackRelationshipId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provenance {
    Authored,
    Recorded,
    Generated,
    Transformed,
    Frozen,
    Imported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteEvent {
    pub id: EventId,
    pub start: MusicalTime,
    pub duration: MusicalTime,
    pub pitch: u8,
    pub velocity: u8,
    pub release_velocity: Option<u8>,
    pub channel: u8,
    pub timing_offset_micros: i32,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlChangeEvent {
    pub id: EventId,
    pub start: MusicalTime,
    pub controller: u8,
    pub value: u8,
    pub channel: u8,
    pub timing_offset_micros: i32,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitchBendEvent {
    pub id: EventId,
    pub start: MusicalTime,
    pub value: u16,
    pub channel: u8,
    pub timing_offset_micros: i32,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelPressureEvent {
    pub id: EventId,
    pub start: MusicalTime,
    pub pressure: u8,
    pub channel: u8,
    pub timing_offset_micros: i32,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolyPressureEvent {
    pub id: EventId,
    pub start: MusicalTime,
    pub pitch: u8,
    pub pressure: u8,
    pub channel: u8,
    pub timing_offset_micros: i32,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramChangeEvent {
    pub id: EventId,
    pub start: MusicalTime,
    pub program: u8,
    pub channel: u8,
    pub timing_offset_micros: i32,
    pub provenance: Provenance,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Note(NoteEvent),
    ControlChange(ControlChangeEvent),
    PitchBend(PitchBendEvent),
    ChannelPressure(ChannelPressureEvent),
    PolyPressure(PolyPressureEvent),
    ProgramChange(ProgramChangeEvent),
}

impl Event {
    pub fn id(&self) -> EventId {
        match self {
            Self::Note(note) => note.id,
            Self::ControlChange(control) => control.id,
            Self::PitchBend(bend) => bend.id,
            Self::ChannelPressure(pressure) => pressure.id,
            Self::PolyPressure(pressure) => pressure.id,
            Self::ProgramChange(program) => program.id,
        }
    }
    pub fn start(&self) -> MusicalTime {
        match self {
            Self::Note(note) => note.start,
            Self::ControlChange(control) => control.start,
            Self::PitchBend(bend) => bend.start,
            Self::ChannelPressure(pressure) => pressure.start,
            Self::PolyPressure(pressure) => pressure.start,
            Self::ProgramChange(program) => program.start,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: PatternId,
    pub name: String,
    pub length: MusicalTime,
    pub seed: u64,
    pub events: Vec<Event>,
}

impl Pattern {
    pub fn canonicalize(&mut self) {
        self.events.sort_by_key(|event| (event.start(), event.id()));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntegerParameterPattern {
    Constant(i64),
    Sequence {
        values: Vec<i64>,
        looped: bool,
    },
    SeededRange {
        minimum: i64,
        maximum: i64,
        seed_offset: u64,
    },
    ShuffledBag {
        values: Vec<i64>,
        seed_offset: u64,
    },
    WeightedChoice {
        values: Vec<i64>,
        weights: Vec<u16>,
        seed_offset: u64,
    },
    LinearRamp {
        start: i64,
        end: i64,
        cycles: u16,
        looped: bool,
    },
    TriangleLfo {
        low: i64,
        high: i64,
        period: u16,
        phase: u16,
    },
}

impl IntegerParameterPattern {
    pub fn bounds(&self) -> Option<(i64, i64)> {
        match self {
            Self::Constant(value) => Some((*value, *value)),
            Self::Sequence { values, .. } => Some((*values.iter().min()?, *values.iter().max()?)),
            Self::SeededRange {
                minimum, maximum, ..
            } => Some((*minimum, *maximum)),
            Self::ShuffledBag { values, .. } | Self::WeightedChoice { values, .. } => {
                Some((*values.iter().min()?, *values.iter().max()?))
            }
            Self::LinearRamp { start, end, .. } => Some(((*start).min(*end), (*start).max(*end))),
            Self::TriangleLfo { low, high, .. } => Some((*low, *high)),
        }
    }

    pub fn structurally_valid(&self) -> bool {
        match self {
            Self::Constant(_) => true,
            Self::Sequence { values, .. } => !values.is_empty() && values.len() <= 256,
            Self::SeededRange {
                minimum, maximum, ..
            } => minimum <= maximum,
            Self::ShuffledBag { values, .. } => {
                (2..=256).contains(&values.len())
                    && values
                        .iter()
                        .enumerate()
                        .all(|(index, value)| !values[..index].contains(value))
            }
            Self::WeightedChoice {
                values, weights, ..
            } => {
                (2..=256).contains(&values.len())
                    && values.len() == weights.len()
                    && weights.iter().all(|weight| *weight > 0)
            }
            Self::LinearRamp { cycles, .. } => *cycles > 0,
            Self::TriangleLfo {
                low,
                high,
                period,
                phase,
            } => low <= high && *period >= 2 && *phase < *period,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternTransformKind {
    Transpose {
        semitones: i8,
    },
    Rotate {
        offset: MusicalTime,
    },
    Reverse,
    MirrorTime,
    Stretch {
        factor_milli: u16,
    },
    Compress {
        factor_milli: u16,
    },
    Repeat {
        times: u8,
    },
    Stutter {
        slices: u8,
        index: u8,
    },
    Mask {
        steps: u8,
        step_mask: u32,
    },
    Fragment {
        parts: u8,
        index: u8,
    },
    Crop {
        parts: u8,
        index: u8,
    },
    PolymetricRemap {
        source_steps: u8,
        target_steps: u8,
    },
    EventRedistribute,
    InterlockingComplement {
        steps: u8,
        step_mask: u32,
    },
    EuclideanRedistribute {
        pulses: u8,
        steps: u8,
    },
    EuclideanAccent {
        pulses: u8,
        steps: u8,
    },
    TupletSubdivision {
        notes: u8,
        in_space_of: u8,
    },
    PhraseBoundaryFill {
        steps: u8,
        count: u8,
    },
    AccentMap {
        steps: u8,
        step_mask: u32,
    },
    GhostDerive {
        probability_milli: u16,
        velocity_milli: u16,
        seed_offset: u64,
    },
    TieAdjacent {
        maximum_gap_milli: u16,
    },
    ReleaseShape {
        amount_milli: u16,
    },
    VelocityArticulation {
        threshold: u8,
        gate_milli: u16,
    },
    Ratchet {
        count: u8,
        gate_milli: u16,
    },
    Swing {
        steps: u8,
        amount_milli: u16,
    },
    DensityFill {
        steps: u8,
        probability_milli: u16,
        seed_offset: u64,
    },
    DurationGate {
        amount_milli: u16,
    },
    TimingNudge {
        offset_micros: i32,
    },
    Flam {
        delay_micros: u32,
        velocity_milli: u16,
    },
    VelocityScale {
        amount_milli: u16,
    },
    VelocityCurve {
        midpoint: u8,
    },
    RepetitionVelocity {
        amount_milli: u16,
    },
    SeededThin {
        probability_milli: u16,
        seed_offset: u64,
    },
    PhraseDensity {
        probability_milli: u16,
        phrase_cycles: u16,
        seed_offset: u64,
    },
    InvertPitch {
        axis: u8,
    },
    OctaveDisplace {
        octaves: i8,
    },
    PedalTone {
        pitch: u8,
    },
    PitchClassMask {
        root: u8,
        pitch_class_mask: u16,
    },
    ScaleQuantize {
        root: u8,
        pitch_class_mask: u16,
    },
    RegisterFold {
        low: u8,
        high: u8,
    },
    LimitLeap {
        maximum_semitones: u8,
    },
    IntervalRemap {
        source_semitones: u8,
        target_semitones: u8,
    },
    Legato {
        overlap_milli: u16,
    },
    ApplyReusable {
        graph_id: ReusableGraphId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TransformCondition {
    #[default]
    Always,
    Every {
        period: u16,
        offset: u16,
    },
    SeededProbability {
        probability_milli: u16,
        seed_offset: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TransformInput {
    #[default]
    Previous,
    Source,
    Node(TransformNodeId),
    Merge(Vec<TransformNodeId>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformNode {
    pub id: TransformNodeId,
    pub enabled: bool,
    #[serde(default)]
    pub input: TransformInput,
    #[serde(default)]
    pub condition: TransformCondition,
    #[serde(default)]
    pub parameter: Option<IntegerParameterPattern>,
    #[serde(default)]
    pub secondary_parameter: Option<IntegerParameterPattern>,
    pub kind: PatternTransformKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternTransformGraph {
    pub track_id: TrackId,
    pub pattern_id: PatternId,
    pub nodes: Vec<TransformNode>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReusableTransformGraph {
    pub id: ReusableGraphId,
    pub name: String,
    pub nodes: Vec<TransformNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiRoute {
    pub destination: String,
    pub channel_override: Option<u8>,
    pub latency_micros: i32,
    #[serde(default)]
    pub tuning_output: TuningOutputMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub muted: bool,
    #[serde(default)]
    pub tuning_override: Option<TuningDefinition>,
    pub route: MidiRoute,
    pub active_pattern: PatternId,
    pub patterns: Vec<Pattern>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MidiControlSource {
    ControlChange { channel: Option<u8>, controller: u8 },
    Note { channel: Option<u8>, note: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerTarget {
    ProceduralProbability {
        lane_id: ProceduralLaneId,
    },
    SceneLaunch {
        scene_id: SceneId,
        quantization: LaunchQuantization,
    },
    TrackMute {
        track_id: TrackId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerMappingMode {
    Absolute { minimum: u16, maximum: u16 },
    Trigger { threshold: u8 },
    Toggle { threshold: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControllerMapping {
    pub id: ControllerMappingId,
    pub name: String,
    pub source: MidiControlSource,
    pub target: ControllerTarget,
    pub mode: ControllerMappingMode,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSlot {
    pub track_id: TrackId,
    pub pattern_id: PatternId,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvolutionStatePolicy {
    #[default]
    Preserve,
    Reset,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub id: SceneId,
    pub name: String,
    pub slots: Vec<SceneSlot>,
    #[serde(default)]
    pub evolution_policy: EvolutionStatePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchQuantization {
    Immediate,
    Step,
    Beat,
    Bar,
    Bars(u8),
    CommonPatternBoundary,
    Custom(MusicalTime),
}

impl LaunchQuantization {
    pub fn is_valid(self) -> bool {
        match self {
            Self::Bars(bars) => bars > 0,
            Self::Custom(interval) => interval > MusicalTime::ZERO,
            Self::Immediate | Self::Step | Self::Beat | Self::Bar | Self::CommonPatternBoundary => {
                true
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceAction {
    SceneLaunch {
        scene_id: SceneId,
        quantization: LaunchQuantization,
    },
    MacroMovement {
        lane_id: ProceduralLaneId,
        probability_milli: u16,
    },
    TrackMute {
        track_id: TrackId,
        muted: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceEvent {
    pub time: MusicalTime,
    pub action: PerformanceAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceMacroState {
    pub lane_id: ProceduralLaneId,
    pub probability_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceOrigin {
    #[serde(default)]
    pub root_seed: Option<u64>,
    pub active_scene: Option<SceneId>,
    pub patterns: Vec<SceneSlot>,
    pub macros: Vec<PerformanceMacroState>,
    #[serde(default)]
    pub mutes: Vec<PerformanceTrackMuteState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerformanceTrackMuteState {
    pub track_id: TrackId,
    pub muted: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MidiClockSlaveSettings {
    pub enabled: bool,
    pub input_port: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkSettings {
    pub enabled: bool,
    pub start_stop_sync: bool,
    pub quantum: u8,
}

impl Default for LinkSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            start_stop_sync: true,
            quantum: 4,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TensionWeights {
    pub density: u16,
    pub syncopation: u16,
    pub average_velocity: u16,
    pub register: u16,
    pub dissonance: u16,
    pub chromatic_alteration: u16,
    pub interval_size: u16,
    pub event_rate_acceleration: u16,
    pub phrase_instability: u16,
    pub controller_intensity: u16,
}

impl Default for TensionWeights {
    fn default() -> Self {
        Self {
            density: 180,
            syncopation: 120,
            average_velocity: 100,
            register: 80,
            dissonance: 150,
            chromatic_alteration: 100,
            interval_size: 90,
            event_rate_acceleration: 70,
            phrase_instability: 60,
            controller_intensity: 50,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TensionSettings {
    pub enabled: bool,
    pub harmony_root: u8,
    pub harmony_pitch_class_mask: u16,
    pub density_reference: u16,
    pub phrase_cycles: u16,
    pub weights: TensionWeights,
}

impl Default for TensionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            harmony_root: 0,
            harmony_pitch_class_mask: 0b1010_1011_0101,
            density_reference: 16,
            phrase_cycles: 4,
            weights: TensionWeights::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyChord {
    pub id: HarmonyChordId,
    pub symbol: String,
    pub root_pitch_class: u8,
    pub pitch_class_mask: u16,
    pub bass_pitch_class: Option<u8>,
    pub tension_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyTransition {
    pub from: HarmonyChordId,
    pub to: HarmonyChordId,
    pub weight: u16,
    pub minimum_tension_milli: u16,
    pub maximum_tension_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceLeadingSettings {
    pub voice_count: u8,
    pub lowest_note: u8,
    pub highest_note: u8,
    pub minimum_spacing: u8,
    pub maximum_spacing: u8,
    pub maximum_voice_leap: u8,
    pub movement_weight: u16,
    pub leap_penalty: u16,
    pub common_tone_reward: u16,
    pub parallel_motion_penalty: u16,
    pub root_doubling_reward: u16,
    pub bass_movement_weight: u16,
    pub pinned_voices: Vec<Option<u8>>,
}

impl Default for VoiceLeadingSettings {
    fn default() -> Self {
        Self {
            voice_count: 4,
            lowest_note: 48,
            highest_note: 84,
            minimum_spacing: 3,
            maximum_spacing: 12,
            maximum_voice_leap: 7,
            movement_weight: 100,
            leap_penalty: 250,
            common_tone_reward: 150,
            parallel_motion_penalty: 100,
            root_doubling_reward: 50,
            bass_movement_weight: 150,
            pinned_voices: vec![None; 4],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HarmonyTensionFeedback {
    #[default]
    Disabled,
    Track {
        source_track_id: TrackId,
        influence_milli: u16,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarmonyLane {
    pub id: HarmonyLaneId,
    pub name: String,
    pub track_id: TrackId,
    pub pattern_id: PatternId,
    pub initial_chord: HarmonyChordId,
    pub chords: Vec<HarmonyChord>,
    pub transitions: Vec<HarmonyTransition>,
    pub steps_per_cycle: u8,
    pub tension_curve: Vec<u16>,
    #[serde(default)]
    pub tension_feedback: HarmonyTensionFeedback,
    pub recent_history_capacity: u8,
    pub recent_history_penalty: u16,
    pub seed_offset: u64,
    pub velocity: u8,
    pub channel: u8,
    pub gate_milli: u16,
    /// Constrains generated chord tones to the project harmony root and scale mask.
    /// This defaults on so older projects gain safe, in-key playback after upgrading.
    #[serde(default = "harmony_key_lock_default")]
    pub lock_to_project_key: bool,
    pub voice_leading: VoiceLeadingSettings,
    pub enabled: bool,
}

fn harmony_key_lock_default() -> bool {
    true
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotifVariationKind {
    ExactRepeat,
    Transpose { semitones: i8 },
    RhythmicDisplacement { offset: MusicalTime },
    IntervalScale { numerator: u8, denominator: u8 },
    ContourRemap { span_semitones: u8 },
    Fragment { start_attack: u8, attack_count: u8 },
    Completion { attack_count: u8 },
    Answer { transpose: i8, invert_contour: bool },
    OrnamentInsertion { every_attacks: u8, interval: i8 },
    CadenceAdjustment { target_pitch_class: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotifVariation {
    pub id: MotifVariationId,
    pub name: String,
    pub weight: u16,
    pub kind: MotifVariationKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotifLane {
    pub id: MotifLaneId,
    pub name: String,
    pub track_id: TrackId,
    pub pattern_id: PatternId,
    pub anchor_pitch: u8,
    pub intervals: Vec<i8>,
    pub rhythm: Vec<MusicalTime>,
    pub durations: Vec<MusicalTime>,
    pub accents: Vec<u8>,
    pub scale_root: u8,
    pub scale_pitch_class_mask: u16,
    pub lowest_note: u8,
    pub highest_note: u8,
    pub maximum_leap: u8,
    pub variations: Vec<MotifVariation>,
    pub minimum_identity_milli: u16,
    pub recent_history_capacity: u8,
    pub recent_history_penalty: u16,
    pub seed_offset: u64,
    pub channel: u8,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrumRoleProfile {
    Anchor,
    Backbeat,
    Subdivision,
    Ghost,
    Ornament,
    Fill,
    CounterRhythm,
    Texture,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricalAccent {
    pub position: MusicalTime,
    pub strength_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumRoleLane {
    pub id: DrumRoleLaneId,
    pub name: String,
    pub track_id: TrackId,
    pub pattern_id: PatternId,
    pub role: DrumRoleProfile,
    pub pitch: u8,
    pub channel: u8,
    pub allowed_subdivisions: Vec<u16>,
    pub metrical_accents: Vec<MetricalAccent>,
    pub allow_tuplets: bool,
    pub minimum_onsets: u16,
    pub maximum_onsets: u16,
    pub desired_density_milli: u16,
    pub syncopation_milli: u16,
    pub regularity_milli: u16,
    pub burstiness_milli: u16,
    pub rest_preference_milli: u16,
    pub phrase_cycles: u16,
    pub minimum_velocity: u8,
    pub maximum_velocity: u8,
    pub duration: MusicalTime,
    pub ratchet_maximum: u8,
    pub seed_offset: u64,
    pub enabled: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossTrackRelationshipKind {
    AlignAttacks {
        source_pitches: Vec<u8>,
        maximum_distance: MusicalTime,
        probability_milli: u16,
    },
    FillGaps {
        source_pitches: Vec<u8>,
        clearance: MusicalTime,
    },
    AvoidAttacks {
        source_pitches: Vec<u8>,
        clearance: MusicalTime,
    },
    Answer {
        source_pitches: Vec<u8>,
        delay: MusicalTime,
        transpose: i8,
        probability_milli: u16,
        maximum_answers: u16,
        channel: u8,
    },
    DensityControl {
        controller: u8,
        minimum: u8,
        maximum: u8,
        reference_attacks: u16,
        sample_step: MusicalTime,
        channel: u8,
    },
    NearMissGhosts {
        source_pitches: Vec<u8>,
        offset: MusicalTime,
        pitch: u8,
        velocity: u8,
        duration: MusicalTime,
        probability_milli: u16,
        channel: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossTrackRelationship {
    pub id: CrossTrackRelationshipId,
    pub name: String,
    pub source_track_ids: Vec<TrackId>,
    pub target_track_id: TrackId,
    pub kind: CrossTrackRelationshipKind,
    pub seed_offset: u64,
    pub enabled: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProceduralGenerator {
    Euclidean {
        pulses: u16,
        steps: u16,
        rotation: i16,
        pitch: u8,
        velocity: u8,
        channel: u8,
        gate_milli: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProceduralTransform {
    SeededProbability {
        probability_milli: u16,
        seed_offset: u64,
    },
    RatchetAccumulator {
        base: u8,
        increment: u8,
        every_cycles: u16,
        maximum: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProceduralLane {
    pub id: ProceduralLaneId,
    pub name: String,
    pub track_id: TrackId,
    pub pattern_id: PatternId,
    pub generator: ProceduralGenerator,
    pub transforms: Vec<ProceduralTransform>,
    pub enabled: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum EvolutionTarget {
    PulseCount,
    ProbabilityMilli,
    RatchetCount,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvolutionOperator {
    Accumulate {
        amount: i32,
        every_cycles: u16,
    },
    SeededRandomWalk {
        maximum_step: u16,
        inertia_milli: u16,
        home: i32,
        home_pull_milli: u16,
        seed_offset: u64,
    },
    SparseRecovery {
        threshold: i32,
        consecutive_cycles: u16,
        recovery_value: i32,
        recovery_cycles: u16,
    },
    WeightedUrn {
        values: Vec<i32>,
        weights: Vec<u16>,
        fatigue_milli: u16,
        recovery_milli: u16,
        seed_offset: u64,
    },
    ApproachTarget {
        target: i32,
        amount: u16,
        every_cycles: u16,
    },
    RetreatFromTarget {
        target: i32,
        amount: u16,
        every_cycles: u16,
    },
    Oscillate {
        lower: i32,
        upper: i32,
        amount: u16,
        every_cycles: u16,
    },
    RiseThenReset {
        amount: u16,
        every_cycles: u16,
        reset_at: i32,
        reset_to: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvolutionLane {
    pub id: EvolutionLaneId,
    pub name: String,
    pub procedural_lane_id: ProceduralLaneId,
    pub target: EvolutionTarget,
    pub initial_value: i32,
    pub minimum: i32,
    pub maximum: i32,
    pub history_capacity: u16,
    #[serde(default)]
    pub phase_offset_cycles: u64,
    pub operators: Vec<EvolutionOperator>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub name: String,
    pub root_seed: u64,
    pub tempo_bpm: f64,
    pub loop_start: MusicalTime,
    pub loop_end: MusicalTime,
    #[serde(default)]
    pub tuning: TuningDefinition,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub active_scene: Option<SceneId>,
    #[serde(default)]
    pub performance: Vec<PerformanceEvent>,
    #[serde(default)]
    pub performance_origin: Option<PerformanceOrigin>,
    #[serde(default)]
    pub performance_replay_enabled: bool,
    #[serde(default)]
    pub procedural_lanes: Vec<ProceduralLane>,
    #[serde(default)]
    pub evolution_lanes: Vec<EvolutionLane>,
    #[serde(default)]
    pub harmony_lanes: Vec<HarmonyLane>,
    #[serde(default)]
    pub motif_lanes: Vec<MotifLane>,
    #[serde(default)]
    pub drum_role_lanes: Vec<DrumRoleLane>,
    #[serde(default)]
    pub cross_track_relationships: Vec<CrossTrackRelationship>,
    #[serde(default)]
    pub controller_mappings: Vec<ControllerMapping>,
    #[serde(default)]
    pub pattern_transforms: Vec<PatternTransformGraph>,
    #[serde(default)]
    pub reusable_transform_graphs: Vec<ReusableTransformGraph>,
    #[serde(default)]
    pub send_midi_clock: bool,
    #[serde(default)]
    pub midi_clock_destination: Option<String>,
    #[serde(default)]
    pub midi_clock_slave: MidiClockSlaveSettings,
    #[serde(default)]
    pub link: LinkSettings,
    #[serde(default)]
    pub tension: TensionSettings,
}
