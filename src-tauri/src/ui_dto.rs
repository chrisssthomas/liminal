use serde::Serialize;

#[derive(Serialize)]
pub(super) struct UiTime {
    pub(super) numerator: i64,
    pub(super) denominator: u32,
}

#[derive(Serialize)]
pub(super) struct UiNote {
    pub(super) id: String,
    pub(super) start: UiTime,
    pub(super) duration: UiTime,
    pub(super) pitch: u8,
    pub(super) velocity: u8,
    pub(super) channel: u8,
    pub(super) timing_offset_micros: i32,
}

#[derive(Serialize)]
pub(super) struct UiExpressionEvent {
    pub(super) id: String,
    pub(super) kind: &'static str,
    pub(super) start: UiTime,
    pub(super) primary: u16,
    pub(super) secondary: u8,
    pub(super) channel: u8,
    pub(super) timing_offset_micros: i32,
}

#[derive(Serialize)]
pub(super) struct UiPattern {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) length: UiTime,
}

#[derive(Serialize)]
pub(super) struct UiTrack {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) muted: bool,
    pub(super) destination: String,
    pub(super) channel_override: Option<u8>,
    pub(super) tuning_description: String,
    pub(super) tuning_pitch_count: usize,
    pub(super) tuning_output_mode: &'static str,
    pub(super) tuning_bend_range_semitones: Option<u8>,
    pub(super) tuning_channel_count: usize,
    pub(super) has_tuning_override: bool,
    pub(super) active_pattern: u64,
    pub(super) patterns: Vec<UiPattern>,
}

#[derive(Serialize)]
pub(super) struct UiScene {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) evolution_policy: &'static str,
}

#[derive(Serialize)]
pub(super) struct UiPerformanceEvent {
    pub(super) index: usize,
    pub(super) time: UiTime,
    pub(super) action_kind: &'static str,
    pub(super) target_id: u64,
    pub(super) probability_milli: Option<u16>,
    pub(super) muted: Option<bool>,
    pub(super) quantization_kind: Option<&'static str>,
    pub(super) quantization_bars: Option<u8>,
    pub(super) custom_quantization: Option<UiTime>,
    pub(super) description: String,
}

#[derive(Serialize)]
pub(super) struct UiProceduralLane {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) track_id: u64,
    pub(super) pattern_id: u64,
    pub(super) pulses: u16,
    pub(super) steps: u16,
    pub(super) rotation: i16,
    pub(super) pitch: u8,
    pub(super) velocity: u8,
    pub(super) probability_milli: u16,
    pub(super) ratchet_base: u8,
    pub(super) ratchet_increment: u8,
    pub(super) ratchet_every_cycles: u16,
    pub(super) ratchet_maximum: u8,
    pub(super) enabled: bool,
}

#[derive(Serialize)]
pub(super) struct UiEvolutionLane {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) procedural_lane_id: u64,
    pub(super) target: &'static str,
    pub(super) initial_value: i32,
    pub(super) minimum: i32,
    pub(super) maximum: i32,
    pub(super) history_capacity: u16,
    pub(super) mode: &'static str,
    pub(super) urn_values: Vec<i32>,
    pub(super) urn_weights: Vec<u16>,
    pub(super) urn_fatigue_milli: u16,
    pub(super) urn_recovery_milli: u16,
    pub(super) urn_seed_offset: String,
    pub(super) trajectory_target: i32,
    pub(super) trajectory_amount: u16,
    pub(super) trajectory_lower: i32,
    pub(super) trajectory_upper: i32,
    pub(super) trajectory_reset_at: i32,
    pub(super) trajectory_reset_to: i32,
    pub(super) increment: i32,
    pub(super) every_cycles: u16,
    pub(super) high_threshold: i32,
    pub(super) high_cycles: u16,
    pub(super) sparse_pulses: i32,
    pub(super) sparse_cycles: u16,
    pub(super) phase_offset_cycles: u64,
    pub(super) enabled: bool,
}

#[derive(Serialize)]
pub(super) struct UiControllerMapping {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) source_kind: &'static str,
    pub(super) source_channel: Option<u8>,
    pub(super) source_number: u8,
    pub(super) target_kind: &'static str,
    pub(super) target_id: u64,
    pub(super) mode: &'static str,
    pub(super) minimum: u16,
    pub(super) maximum: u16,
    pub(super) quantization: &'static str,
    pub(super) enabled: bool,
}

#[derive(Serialize)]
pub(super) struct UiEvolutionState {
    pub(super) evolution_lane_id: u64,
    pub(super) cycle_index: u64,
    pub(super) value: i32,
    pub(super) previous_step: i32,
    pub(super) consecutive_high_cycles: u16,
    pub(super) recovery_remaining: u16,
    pub(super) recent_values: Vec<i32>,
    pub(super) urn_effective_weights: Vec<u64>,
}
#[derive(Serialize)]
pub(super) struct UiPatternTransform {
    pub(super) id: u64,
    pub(super) kind: &'static str,
    pub(super) enabled: bool,
    pub(super) input_mode: &'static str,
    pub(super) input_node_ids: Vec<u64>,
    pub(super) amount: i64,
    pub(super) secondary: i64,
    pub(super) denominator: u32,
    pub(super) seed_offset: u64,
    pub(super) condition_kind: &'static str,
    pub(super) condition_amount: u16,
    pub(super) condition_offset: u16,
    pub(super) parameter_mode: &'static str,
    pub(super) parameter_values: Vec<i64>,
    pub(super) parameter_weights: Vec<u16>,
    pub(super) parameter_minimum: i64,
    pub(super) parameter_maximum: i64,
    pub(super) parameter_cycles: u16,
    pub(super) parameter_looped: bool,
    pub(super) parameter_seed_offset: u64,
    pub(super) parameter_phase: u16,
    pub(super) secondary_parameter_mode: &'static str,
    pub(super) secondary_parameter_values: Vec<i64>,
    pub(super) secondary_parameter_weights: Vec<u16>,
    pub(super) secondary_parameter_minimum: i64,
    pub(super) secondary_parameter_maximum: i64,
    pub(super) secondary_parameter_cycles: u16,
    pub(super) secondary_parameter_looped: bool,
    pub(super) secondary_parameter_seed_offset: u64,
    pub(super) secondary_parameter_phase: u16,
}

#[derive(Serialize)]
pub(super) struct UiReusableTransformGraph {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) node_count: usize,
}

#[derive(Serialize)]
pub(super) struct UiPatternTransformGraph {
    pub(super) track_id: u64,
    pub(super) pattern_id: u64,
    pub(super) nodes: Vec<UiPatternTransform>,
}

#[derive(Serialize)]
pub(super) struct UiEventTransformStep {
    pub(super) node_id: u64,
    pub(super) kind: &'static str,
    pub(super) resolved_parameter: Option<i64>,
    pub(super) resolved_secondary_parameter: Option<i64>,
    pub(super) input_event_id: String,
    pub(super) output_event_id: String,
    pub(super) changes: Vec<&'static str>,
}

#[derive(Serialize)]
pub(super) struct UiEventExplanation {
    pub(super) event_id: String,
    pub(super) source_event_id: String,
    pub(super) steps: Vec<UiEventTransformStep>,
}

#[derive(Serialize)]
pub(super) struct UiTransformPreview {
    pub(super) notes: Vec<UiNote>,
    pub(super) traces: Vec<liminal_engine::TransformTrace>,
    pub(super) explanations: Vec<UiEventExplanation>,
    pub(super) removed_explanations: Vec<UiEventExplanation>,
}

#[derive(Serialize)]
pub(super) struct UiTuningPitch {
    pub(super) input_note: u8,
    pub(super) mapped: bool,
    pub(super) scale_degree: Option<i32>,
    pub(super) target_frequency_microhertz: Option<u64>,
    pub(super) midi_note: Option<u8>,
    pub(super) pitch_bend: Option<u16>,
    pub(super) error_microcents: Option<i64>,
}
#[derive(Serialize)]
pub(super) struct UiTensionSettings {
    pub(super) enabled: bool,
    pub(super) harmony_root: u8,
    pub(super) harmony_pitch_class_mask: u16,
    pub(super) density_reference: u16,
    pub(super) phrase_cycles: u16,
    pub(super) density_weight: u16,
    pub(super) syncopation_weight: u16,
    pub(super) average_velocity_weight: u16,
    pub(super) register_weight: u16,
    pub(super) dissonance_weight: u16,
    pub(super) chromatic_alteration_weight: u16,
    pub(super) interval_size_weight: u16,
    pub(super) event_rate_acceleration_weight: u16,
    pub(super) phrase_instability_weight: u16,
    pub(super) controller_intensity_weight: u16,
}
#[derive(Serialize)]
pub(super) struct UiHarmonyChord {
    pub(super) id: u64,
    pub(super) symbol: String,
    pub(super) root_pitch_class: u8,
    pub(super) pitch_class_mask: u16,
    pub(super) bass_pitch_class: Option<u8>,
    pub(super) tension_milli: u16,
}

#[derive(Serialize)]
pub(super) struct UiHarmonyTransition {
    pub(super) from: u64,
    pub(super) to: u64,
    pub(super) weight: u16,
    pub(super) minimum_tension_milli: u16,
    pub(super) maximum_tension_milli: u16,
}

#[derive(Serialize)]
pub(super) struct UiVoiceLeading {
    pub(super) voice_count: u8,
    pub(super) lowest_note: u8,
    pub(super) highest_note: u8,
    pub(super) minimum_spacing: u8,
    pub(super) maximum_spacing: u8,
    pub(super) maximum_voice_leap: u8,
    pub(super) movement_weight: u16,
    pub(super) leap_penalty: u16,
    pub(super) common_tone_reward: u16,
    pub(super) parallel_motion_penalty: u16,
    pub(super) root_doubling_reward: u16,
    pub(super) bass_movement_weight: u16,
    pub(super) pinned_voices: Vec<Option<u8>>,
}

#[derive(Serialize)]
pub(super) struct UiHarmonyLane {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) track_id: u64,
    pub(super) pattern_id: u64,
    pub(super) initial_chord: u64,
    pub(super) chords: Vec<UiHarmonyChord>,
    pub(super) transitions: Vec<UiHarmonyTransition>,
    pub(super) steps_per_cycle: u8,
    pub(super) tension_curve: Vec<u16>,
    pub(super) feedback_source_track_id: Option<u64>,
    pub(super) feedback_influence_milli: u16,
    pub(super) recent_history_capacity: u8,
    pub(super) recent_history_penalty: u16,
    pub(super) seed_offset: String,
    pub(super) velocity: u8,
    pub(super) channel: u8,
    pub(super) gate_milli: u16,
    pub(super) lock_to_project_key: bool,
    pub(super) voice_leading: UiVoiceLeading,
    pub(super) enabled: bool,
}

#[derive(Serialize)]
pub(super) struct UiMotifVariation {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) weight: u16,
    pub(super) kind: &'static str,
    pub(super) semitones: Option<i8>,
    pub(super) offset: Option<UiTime>,
    pub(super) numerator: Option<u8>,
    pub(super) denominator: Option<u8>,
    pub(super) span_semitones: Option<u8>,
    pub(super) start_attack: Option<u8>,
    pub(super) attack_count: Option<u8>,
    pub(super) transpose: Option<i8>,
    pub(super) invert_contour: Option<bool>,
    pub(super) every_attacks: Option<u8>,
    pub(super) interval: Option<i8>,
    pub(super) target_pitch_class: Option<u8>,
}

#[derive(Serialize)]
pub(super) struct UiMotifLane {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) track_id: u64,
    pub(super) pattern_id: u64,
    pub(super) anchor_pitch: u8,
    pub(super) intervals: Vec<i8>,
    pub(super) rhythm: Vec<UiTime>,
    pub(super) durations: Vec<UiTime>,
    pub(super) accents: Vec<u8>,
    pub(super) scale_root: u8,
    pub(super) scale_pitch_class_mask: u16,
    pub(super) lowest_note: u8,
    pub(super) highest_note: u8,
    pub(super) maximum_leap: u8,
    pub(super) variations: Vec<UiMotifVariation>,
    pub(super) minimum_identity_milli: u16,
    pub(super) recent_history_capacity: u8,
    pub(super) recent_history_penalty: u16,
    pub(super) seed_offset: String,
    pub(super) channel: u8,
    pub(super) enabled: bool,
}
#[derive(Serialize)]
pub(super) struct UiMetricalAccent {
    pub(super) position: UiTime,
    pub(super) strength_milli: u16,
}

#[derive(Serialize)]
pub(super) struct UiDrumRoleLane {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) track_id: u64,
    pub(super) pattern_id: u64,
    pub(super) role: &'static str,
    pub(super) pitch: u8,
    pub(super) channel: u8,
    pub(super) allowed_subdivisions: Vec<u16>,
    pub(super) metrical_accents: Vec<UiMetricalAccent>,
    pub(super) allow_tuplets: bool,
    pub(super) minimum_onsets: u16,
    pub(super) maximum_onsets: u16,
    pub(super) desired_density_milli: u16,
    pub(super) syncopation_milli: u16,
    pub(super) regularity_milli: u16,
    pub(super) burstiness_milli: u16,
    pub(super) rest_preference_milli: u16,
    pub(super) phrase_cycles: u16,
    pub(super) minimum_velocity: u8,
    pub(super) maximum_velocity: u8,
    pub(super) duration: UiTime,
    pub(super) ratchet_maximum: u8,
    pub(super) seed_offset: String,
    pub(super) enabled: bool,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum UiCrossTrackRule {
    AlignAttacks {
        source_pitches: Vec<u8>,
        maximum_distance: UiTime,
        probability_milli: u16,
    },
    FillGaps {
        source_pitches: Vec<u8>,
        clearance: UiTime,
    },
    AvoidAttacks {
        source_pitches: Vec<u8>,
        clearance: UiTime,
    },
    Answer {
        source_pitches: Vec<u8>,
        delay: UiTime,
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
        sample_step: UiTime,
        channel: u8,
    },
    NearMissGhosts {
        source_pitches: Vec<u8>,
        offset: UiTime,
        pitch: u8,
        velocity: u8,
        duration: UiTime,
        probability_milli: u16,
        channel: u8,
    },
}

#[derive(Serialize)]
pub(super) struct UiCrossTrackRelationship {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) source_track_ids: Vec<u64>,
    pub(super) target_track_id: u64,
    pub(super) rule: UiCrossTrackRule,
    pub(super) seed_offset: String,
    pub(super) enabled: bool,
}
#[derive(Serialize)]
pub(super) struct UiProject {
    pub(super) name: String,
    pub(super) tempo_bpm: f64,
    pub(super) root_seed: String,
    pub(super) tuning_description: String,
    pub(super) tuning_pitch_count: usize,
    pub(super) tuning_keyboard_map_size: u16,
    pub(super) tracks: Vec<UiTrack>,
    pub(super) scenes: Vec<UiScene>,
    pub(super) active_scene: Option<u64>,
    pub(super) send_midi_clock: bool,
    pub(super) midi_clock_destination: Option<String>,
    pub(super) midi_clock_slave_enabled: bool,
    pub(super) midi_clock_input: Option<String>,
    pub(super) link_enabled: bool,
    pub(super) link_start_stop_sync: bool,
    pub(super) link_quantum: u8,
    pub(super) performance_replay_enabled: bool,
    pub(super) performance_events: Vec<UiPerformanceEvent>,
    pub(super) procedural_lanes: Vec<UiProceduralLane>,
    pub(super) evolution_lanes: Vec<UiEvolutionLane>,
    pub(super) harmony_lanes: Vec<UiHarmonyLane>,
    pub(super) motif_lanes: Vec<UiMotifLane>,
    pub(super) drum_role_lanes: Vec<UiDrumRoleLane>,
    pub(super) cross_track_relationships: Vec<UiCrossTrackRelationship>,
    pub(super) controller_mappings: Vec<UiControllerMapping>,
    pub(super) pattern_transforms: Vec<UiPatternTransformGraph>,
    pub(super) reusable_transform_graphs: Vec<UiReusableTransformGraph>,
    pub(super) tension: UiTensionSettings,
}
