import type { ParameterMode } from '../pattern-graph/ParameterPatternEditor';

export type SceneEvolutionPolicy = 'preserve' | 'reset';

export type Time = { numerator: number; denominator: number };

export type Note = {
  id: string;
  start: Time;
  duration: Time;
  pitch: number;
  velocity: number;
  channel: number;
  timing_offset_micros: number;
};

export type ExpressionKind =
  | 'control_change'
  | 'pitch_bend'
  | 'channel_pressure'
  | 'poly_pressure'
  | 'program_change';

export type ExpressionEvent = {
  id: string;
  kind: ExpressionKind;
  start: Time;
  primary: number;
  secondary: number;
  channel: number;
  timing_offset_micros: number;
};

export type PortInfo = {
  id: string;
  name: string;
  direction: 'input' | 'output';
};

export type ManagedVirtualPortStatus = {
  id: string;
  name: string;
  state: 'ready' | 'initializing' | 'unsupported_platform' | 'runtime_missing' | 'service_unavailable'
    | 'transport_unavailable' | 'creation_failed' | 'connection_failed' | 'send_failed';
  client_endpoint_id: string | null;
  detail: string;
  runtime_download_url: string;
};

export type InputSnapshot = {
  connection: InputConnectionStatus | null;
  events: { timestamp_micros: number; bytes: number[] }[];
  dropped_messages: number;
  controller_mapping_learned: boolean;
};

export type RouteConnectionState = 'connected' | 'reconnecting';

export type InputConnectionStatus = {
  port_id: string;
  state: RouteConnectionState;
  disconnects: number;
  reconnect_attempts: number;
  recoveries: number;
  last_error: string | null;
};
export type RouteStatus = {
  destination: string;
  state: RouteConnectionState;
  disconnects: number;
  reconnect_attempts: number;
  recoveries: number;
  dropped_messages: number;
  last_error: string | null;
};

export type PanicReport = {
  routes_attempted: number;
  routes_reached: number;
  messages_sent: number;
  active_notes_remaining: number;
  failures: string[];
};
export type PlaybackReport = {
  messages_sent: number;
  failures: string[];
  recovery_failures: string[];
  active_notes_remaining: number;
  clock_messages_sent: number;
  timing_summary: { samples: number; p999_abs_micros: number; maximum_abs_micros: number };
  performance_events_replayed: number;
  external_starts: number;
  external_continues: number;
  external_stops: number;
  route_recoveries: number;
  panic_requests: number;
  panic_messages_sent: number;
  route_statuses: RouteStatus[];
};

export type MidiClockSnapshot = {
  connected: boolean;
  synchronized: boolean;
  running: boolean;
  tempo_bpm: number | null;
  jitter_micros: number | null;
  ticks_received: number;
  song_position_sixteenths: number;
  transport_generation: number;
  last_transport: 'start' | 'continue' | 'stop' | null;
  last_tick_age_millis: number | null;
  dropped_clock_messages: number;
  bridge_error: string | null;
};

export type RecordingReport = {
  notes_recorded: number;
  expressions_recorded: number;
};

export type ProjectPattern = { id: number; name: string; length: Time };
export type ProjectScene = { id: number; name: string; evolution_policy: SceneEvolutionPolicy };
export type PerformanceActionKind = 'scene_launch' | 'macro_movement' | 'track_mute';
export type PerformanceQuantizationKind =
  | 'immediate' | 'step' | 'beat' | 'bar' | 'bars' | 'common_pattern' | 'custom';
export type ProjectPerformanceEvent = {
  index: number;
  time: Time;
  action_kind: PerformanceActionKind;
  target_id: number;
  probability_milli: number | null;
  muted: boolean | null;
  quantization_kind: PerformanceQuantizationKind | null;
  quantization_bars: number | null;
  custom_quantization: Time | null;
  description: string;
};

export type ProjectTrack = {
  id: number;
  name: string;
  muted: boolean;
  destination: string;
  channel_override: number | null;
  tuning_description: string;
  tuning_pitch_count: number;
  tuning_output_mode: 'twelve_tet' | 'monophonic_pitch_bend' | 'channel_per_note' | 'mpe_lower' | 'mpe_upper';
  tuning_bend_range_semitones: number | null;
  tuning_channel_count: number;
  has_tuning_override: boolean;
  active_pattern: number;
  patterns: ProjectPattern[];
};

export type ProceduralLane = {
  id: number;
  name: string;
  track_id: number;
  pattern_id: number;
  pulses: number;
  steps: number;
  rotation: number;
  pitch: number;
  velocity: number;
  probability_milli: number;
  ratchet_base: number;
  ratchet_increment: number;
  ratchet_every_cycles: number;
  ratchet_maximum: number;
  enabled: boolean;
};

export type EvolutionLane = {
  id: number;
  name: string;
  procedural_lane_id: number;
  target: 'pulse_count' | 'probability_milli' | 'ratchet_count';
  initial_value: number;
  minimum: number;
  maximum: number;
  history_capacity: number;
  mode: 'density_recovery' | 'weighted_urn' | 'random_walk' | 'approach_target'
    | 'retreat_from_target' | 'oscillate' | 'rise_then_reset';
  urn_values: number[];
  urn_weights: number[];
  urn_fatigue_milli: number;
  urn_recovery_milli: number;
  urn_seed_offset: string;
  trajectory_target: number;
  trajectory_amount: number;
  trajectory_lower: number;
  trajectory_upper: number;
  trajectory_reset_at: number;
  trajectory_reset_to: number;
  increment: number;
  every_cycles: number;
  high_threshold: number;
  high_cycles: number;
  sparse_pulses: number;
  sparse_cycles: number;
  phase_offset_cycles: number;
  enabled: boolean;
};

export type EvolutionState = {
  evolution_lane_id: number;
  cycle_index: number;
  value: number;
  previous_step: number;
  consecutive_high_cycles: number;
  recovery_remaining: number;
  recent_values: number[];
  urn_effective_weights: number[];
};

export type PatternTransformKind =
  | 'transpose' | 'rotate' | 'reverse' | 'mirror_time' | 'stretch' | 'compress'
  | 'repeat' | 'stutter' | 'mask' | 'fragment' | 'crop' | 'polymetric_remap'
  | 'event_redistribute' | 'interlocking_complement' | 'euclidean_redistribute' | 'euclidean_accent'
  | 'tuplet_subdivision' | 'phrase_boundary_fill' | 'accent_map' | 'ghost_derive' | 'tie_adjacent'
  | 'release_shape' | 'velocity_articulation' | 'ratchet' | 'swing' | 'density_fill'
  | 'duration_gate' | 'timing_nudge'
  | 'flam' | 'velocity_scale' | 'velocity_curve' | 'repetition_velocity' | 'seeded_thin' | 'phrase_density'
  | 'invert_pitch' | 'octave_displace' | 'pedal_tone' | 'pitch_class_mask'
  | 'scale_quantize' | 'register_fold' | 'limit_leap' | 'interval_remap' | 'legato'
  | 'apply_reusable';

export type PatternTransform = {
  id: number;
  kind: PatternTransformKind;
  enabled: boolean;
  input_mode: 'previous' | 'source' | 'node' | 'merge';
  input_node_ids: number[];
  amount: number;
  secondary: number;
  denominator: number;
  seed_offset: number;
  condition_kind: 'always' | 'every' | 'probability';
  condition_amount: number;
  condition_offset: number;
  parameter_mode: ParameterMode;
  parameter_values: number[];
  parameter_weights: number[];
  parameter_minimum: number;
  parameter_maximum: number;
  parameter_cycles: number;
  parameter_looped: boolean;
  parameter_seed_offset: number;
  parameter_phase: number;
  secondary_parameter_mode: ParameterMode;
  secondary_parameter_values: number[];
  secondary_parameter_weights: number[];
  secondary_parameter_minimum: number;
  secondary_parameter_maximum: number;
  secondary_parameter_cycles: number;
  secondary_parameter_looped: boolean;
  secondary_parameter_seed_offset: number;
  secondary_parameter_phase: number;
};

export type PulseScriptCompilation = {
  node_count: number;
  definition_count: number;
  instruction_count: number;
  node_kinds: string[];
};

export type TransformTrace = {
  node_id: number;
  kind: PatternTransformKind;
  enabled: boolean;
  condition_matched: boolean;
  before_count: number;
  after_count: number;
  changed_events: number;
  resolved_parameter: number | null;
  resolved_secondary_parameter: number | null;
};

export type EventTransformStep = {
  node_id: number;
  kind: PatternTransformKind;
  resolved_parameter: number | null;
  resolved_secondary_parameter: number | null;
  input_event_id: string;
  output_event_id: string;
  changes: string[];
};

export type EventExplanation = {
  event_id: string;
  source_event_id: string;
  steps: EventTransformStep[];
};

export type TransformPreview = {
  notes: Note[];
  traces: TransformTrace[];
  explanations: EventExplanation[];
  removed_explanations: EventExplanation[];
};

export type ReusableTransformGraph = { id: number; name: string; node_count: number };
export type PatternTransformGraph = { track_id: number; pattern_id: number; nodes: PatternTransform[] };

export type ControllerMapping = {
  id: number;
  name: string;
  source_kind: 'cc' | 'note';
  source_channel: number | null;
  source_number: number;
  target_kind: 'probability' | 'scene' | 'track_mute';
  target_id: number;
  mode: 'absolute' | 'trigger' | 'toggle';
  minimum: number;
  maximum: number;
  quantization: string;
  enabled: boolean;
};

export type ControllerRuntimeStatus = {
  learn_armed: boolean;
  messages_seen: number;
  actions_applied: number;
  tap_dropped: number;
  last_action: string | null;
  last_error: string | null;
};

export type TensionSettings = {
  enabled: boolean;
  harmony_root: number;
  harmony_pitch_class_mask: number;
  density_reference: number;
  phrase_cycles: number;
  density_weight: number;
  syncopation_weight: number;
  average_velocity_weight: number;
  register_weight: number;
  dissonance_weight: number;
  chromatic_alteration_weight: number;
  interval_size_weight: number;
  event_rate_acceleration_weight: number;
  phrase_instability_weight: number;
  controller_intensity_weight: number;
};

export type TensionFeature =
  | 'density' | 'syncopation' | 'average_velocity' | 'register' | 'dissonance'
  | 'chromatic_alteration' | 'interval_size' | 'event_rate_acceleration'
  | 'phrase_instability' | 'controller_intensity';

export type TensionFeatureReport = {
  feature: TensionFeature;
  value_milli: number;
  weight_milli: number;
  contribution_milli: number;
  sample_count: number;
  detail: string;
};

export type TensionReport = {
  track_id: number;
  cycle: number;
  enabled: boolean;
  score_milli: number;
  total_weight: number;
  harmony_root: number;
  harmony_pitch_class_mask: number;
  features: TensionFeatureReport[];
};
export type HarmonyChord = {
  id: number;
  symbol: string;
  root_pitch_class: number;
  pitch_class_mask: number;
  bass_pitch_class: number | null;
  tension_milli: number;
};

export type HarmonyTransition = {
  from: number;
  to: number;
  weight: number;
  minimum_tension_milli: number;
  maximum_tension_milli: number;
};

export type VoiceLeadingSettings = {
  voice_count: number;
  lowest_note: number;
  highest_note: number;
  minimum_spacing: number;
  maximum_spacing: number;
  maximum_voice_leap: number;
  movement_weight: number;
  leap_penalty: number;
  common_tone_reward: number;
  parallel_motion_penalty: number;
  root_doubling_reward: number;
  bass_movement_weight: number;
  pinned_voices: (number | null)[];
};

export type HarmonyLane = {
  id: number;
  name: string;
  track_id: number;
  pattern_id: number;
  initial_chord: number;
  chords: HarmonyChord[];
  transitions: HarmonyTransition[];
  steps_per_cycle: number;
  tension_curve: number[];
  feedback_source_track_id: number | null;
  feedback_influence_milli: number;
  recent_history_capacity: number;
  recent_history_penalty: number;
  seed_offset: string;
  velocity: number;
  channel: number;
  gate_milli: number;
  lock_to_project_key: boolean;
  voice_leading: VoiceLeadingSettings;
  enabled: boolean;
};

export type HarmonyLaneRequest = Omit<HarmonyLane, 'id'> & {
  lane_id: number | null;
};

export type HarmonyCandidateDiagnostic = {
  chord_id: number;
  symbol: string;
  base_weight: number;
  effective_weight: number;
  tension_distance_milli: number;
  common_pitch_classes: number;
  recent_occurrences: number;
  voice_leading_cost: number;
  pitches: number[];
};

export type HarmonyStep = {
  step: number;
  global_step: number;
  desired_tension_milli: number;
  selected_chord_id: number;
  selected_symbol: string;
  pitches: number[];
  candidates: HarmonyCandidateDiagnostic[];
};

export type HarmonyCycle = {
  lane_id: number;
  cycle: number;
  steps: HarmonyStep[];
};

export type MotifVariationKind =
  | 'exact_repeat' | 'transpose' | 'rhythmic_displacement' | 'interval_scale'
  | 'contour_remap' | 'fragment' | 'completion' | 'answer'
  | 'ornament_insertion' | 'cadence_adjustment';

export type MotifVariation = {
  id: number;
  name: string;
  weight: number;
  kind: MotifVariationKind;
  semitones: number | null;
  offset: Time | null;
  numerator: number | null;
  denominator: number | null;
  span_semitones: number | null;
  start_attack: number | null;
  attack_count: number | null;
  transpose: number | null;
  invert_contour: boolean | null;
  every_attacks: number | null;
  interval: number | null;
  target_pitch_class: number | null;
};

export type MotifVariationRequestKind =
  | { kind: 'exact_repeat' }
  | { kind: 'transpose'; semitones: number }
  | { kind: 'rhythmic_displacement'; offset: Time }
  | { kind: 'interval_scale'; numerator: number; denominator: number }
  | { kind: 'contour_remap'; spanSemitones: number }
  | { kind: 'fragment'; startAttack: number; attackCount: number }
  | { kind: 'completion'; attackCount: number }
  | { kind: 'answer'; transpose: number; invertContour: boolean }
  | { kind: 'ornament_insertion'; everyAttacks: number; interval: number }
  | { kind: 'cadence_adjustment'; targetPitchClass: number };

export type MotifVariationRequest = {
  id: number;
  name: string;
  weight: number;
  variation: MotifVariationRequestKind;
};

export type MotifLane = {
  id: number;
  name: string;
  track_id: number;
  pattern_id: number;
  anchor_pitch: number;
  intervals: number[];
  rhythm: Time[];
  durations: Time[];
  accents: number[];
  scale_root: number;
  scale_pitch_class_mask: number;
  lowest_note: number;
  highest_note: number;
  maximum_leap: number;
  variations: MotifVariation[];
  minimum_identity_milli: number;
  recent_history_capacity: number;
  recent_history_penalty: number;
  seed_offset: string;
  channel: number;
  enabled: boolean;
};

export type MotifLaneRequest = Omit<MotifLane, 'id' | 'variations'> & {
  lane_id: number | null;
  variations: MotifVariationRequest[];
};

export type MotifAttack = {
  attack: number;
  source_attack: number | null;
  start: Time;
  duration: Time;
  pitch: number;
  velocity: number;
  ornamental: boolean;
};

export type MotifCandidateDiagnostic = {
  variation_id: number;
  name: string;
  kind: MotifVariationKind;
  base_weight: number;
  effective_weight: number;
  identity_milli: number;
  recent_occurrences: number;
  attack_count: number;
  pitches: number[];
};

export type MotifCycle = {
  lane_id: number;
  cycle: number;
  selected_variation_id: number;
  selected_name: string;
  identity_milli: number;
  attacks: MotifAttack[];
  candidates: MotifCandidateDiagnostic[];
};
export type DrumRoleProfile =
  | 'anchor' | 'backbeat' | 'subdivision' | 'ghost'
  | 'ornament' | 'fill' | 'counter_rhythm' | 'texture';

export type MetricalAccent = {
  position: Time;
  strength_milli: number;
};

export type DrumRoleLane = {
  id: number;
  name: string;
  track_id: number;
  pattern_id: number;
  role: DrumRoleProfile;
  pitch: number;
  channel: number;
  allowed_subdivisions: number[];
  metrical_accents: MetricalAccent[];
  allow_tuplets: boolean;
  minimum_onsets: number;
  maximum_onsets: number;
  desired_density_milli: number;
  syncopation_milli: number;
  regularity_milli: number;
  burstiness_milli: number;
  rest_preference_milli: number;
  phrase_cycles: number;
  minimum_velocity: number;
  maximum_velocity: number;
  duration: Time;
  ratchet_maximum: number;
  seed_offset: string;
  enabled: boolean;
};

export type DrumRoleLaneRequest = Omit<DrumRoleLane, 'id'> & {
  lane_id: number | null;
};

export type DrumCandidateDiagnostic = {
  position: Time;
  phase_milli: number;
  metrical_strength_milli: number;
  syncopation_fit_milli: number;
  role_fit_milli: number;
  spacing_fit_milli: number;
  burst_fit_milli: number;
  seeded_detail_milli: number;
  total_score: number;
  selected: boolean;
};

export type DrumHit = {
  onset: number;
  start: Time;
  duration: Time;
  pitch: number;
  velocity: number;
  channel: number;
  ratchet_count: number;
};

export type DrumRoleCycle = {
  lane_id: number;
  cycle: number;
  role: DrumRoleProfile;
  phrase_position: number;
  requested_onsets: number;
  actual_onsets: number;
  actual_density_milli: number;
  confidence_milli: number;
  hits: DrumHit[];
  candidates: DrumCandidateDiagnostic[];
};
export type CrossTrackRule =
  | { kind: 'align_attacks'; source_pitches: number[]; maximum_distance: Time; probability_milli: number }
  | { kind: 'fill_gaps'; source_pitches: number[]; clearance: Time }
  | { kind: 'avoid_attacks'; source_pitches: number[]; clearance: Time }
  | { kind: 'answer'; source_pitches: number[]; delay: Time; transpose: number; probability_milli: number; maximum_answers: number; channel: number }
  | { kind: 'density_control'; controller: number; minimum: number; maximum: number; reference_attacks: number; sample_step: Time; channel: number }
  | { kind: 'near_miss_ghosts'; source_pitches: number[]; offset: Time; pitch: number; velocity: number; duration: Time; probability_milli: number; channel: number };

export type CrossTrackRelationship = {
  id: number;
  name: string;
  source_track_ids: number[];
  target_track_id: number;
  rule: CrossTrackRule;
  seed_offset: string;
  enabled: boolean;
};

export type CrossTrackRelationshipRequest = Omit<CrossTrackRelationship, 'id'> & {
  relationship_id: number | null;
};

export type RelationshipDecision = {
  action: string;
  source_event: string | null;
  target_event: string | null;
  original_time: Time | null;
  resolved_time: Time | null;
  detail: string;
};

export type RelationshipDiagnostic = {
  relationship_id: number;
  name: string;
  kind: string;
  source_track_ids: number[];
  target_track_id: number;
  source_attacks: number;
  target_attacks_before: number;
  target_attacks_after: number;
  aligned: number;
  removed: number;
  generated: number;
  decisions: RelationshipDecision[];
};
export type ProjectSummary = {
  name: string;
  tempo_bpm: number;
  root_seed: string;
  tuning_description: string;
  tuning_pitch_count: number;
  tuning_keyboard_map_size: number;
  tracks: ProjectTrack[];
  scenes: ProjectScene[];
  active_scene: number | null;
  send_midi_clock: boolean;
  midi_clock_destination: string | null;
  midi_clock_slave_enabled: boolean;
  midi_clock_input: string | null;
  link_enabled: boolean;
  link_start_stop_sync: boolean;
  link_quantum: number;
  performance_replay_enabled: boolean;
  performance_events: ProjectPerformanceEvent[];
  procedural_lanes: ProceduralLane[];
  evolution_lanes: EvolutionLane[];
  harmony_lanes: HarmonyLane[];
  motif_lanes: MotifLane[];
  drum_role_lanes: DrumRoleLane[];
  cross_track_relationships: CrossTrackRelationship[];
  controller_mappings: ControllerMapping[];
  pattern_transforms: PatternTransformGraph[];
  reusable_transform_graphs: ReusableTransformGraph[];
  tension: TensionSettings;
};

export type MidiImportResult = {
  project: ProjectSummary;
  source_format: 'type_0' | 'type_1';
  source_ppqn: number;
  imported_tracks: number;
  imported_events: number;
  ignored_events: number;
  unmatched_note_offs: number;
  closed_dangling_notes: number;
  ignored_tempo_changes: number;
};

export type LinkStatus = {
  enabled: boolean;
  start_stop_sync: boolean;
  peers: number;
  tempo_bpm: number;
  beat: number;
  phase: number;
  quantum: number;
  is_playing: boolean;
  clock_micros: number;
  transport_change_micros: number;
};

export type HistoryStatus = { can_undo: boolean; can_redo: boolean };
