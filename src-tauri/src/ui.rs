use super::*;
use crate::drum_role_ui::ui_drum_role_lanes;
use crate::motif_ui::ui_motif_lanes;
use crate::relationship_ui::ui_cross_track_relationships;

struct UiParameterPatternProjection {
    mode: &'static str,
    values: Vec<i64>,
    weights: Vec<u16>,
    minimum: i64,
    maximum: i64,
    cycles: u16,
    looped: bool,
    seed_offset: u64,
    phase: u16,
}

fn ui_parameter_pattern(
    parameter: Option<&IntegerParameterPattern>,
    fallback: i64,
) -> UiParameterPatternProjection {
    match parameter {
        None => UiParameterPatternProjection {
            mode: "constant",
            values: vec![fallback],
            weights: Vec::new(),
            minimum: fallback,
            maximum: fallback,
            cycles: 1,
            looped: false,
            seed_offset: 0,
            phase: 0,
        },
        Some(IntegerParameterPattern::Constant(value)) => UiParameterPatternProjection {
            mode: "constant",
            values: vec![*value],
            weights: Vec::new(),
            minimum: *value,
            maximum: *value,
            cycles: 1,
            looped: false,
            seed_offset: 0,
            phase: 0,
        },
        Some(IntegerParameterPattern::Sequence { values, looped }) => {
            let (minimum, maximum) = parameter.and_then(IntegerParameterPattern::bounds).unwrap();
            UiParameterPatternProjection {
                mode: "sequence",
                values: values.clone(),
                weights: Vec::new(),
                minimum,
                maximum,
                cycles: u16::try_from(values.len()).unwrap_or(u16::MAX),
                looped: *looped,
                seed_offset: 0,
                phase: 0,
            }
        }
        Some(IntegerParameterPattern::SeededRange {
            minimum,
            maximum,
            seed_offset,
        }) => UiParameterPatternProjection {
            mode: "seeded_range",
            values: Vec::new(),
            weights: Vec::new(),
            minimum: *minimum,
            maximum: *maximum,
            cycles: 1,
            looped: false,
            seed_offset: *seed_offset,
            phase: 0,
        },
        Some(IntegerParameterPattern::ShuffledBag {
            values,
            seed_offset,
        }) => {
            let (minimum, maximum) = parameter.and_then(IntegerParameterPattern::bounds).unwrap();
            UiParameterPatternProjection {
                mode: "shuffled_bag",
                values: values.clone(),
                weights: Vec::new(),
                minimum,
                maximum,
                cycles: u16::try_from(values.len()).unwrap_or(u16::MAX),
                looped: true,
                seed_offset: *seed_offset,
                phase: 0,
            }
        }
        Some(IntegerParameterPattern::WeightedChoice {
            values,
            weights,
            seed_offset,
        }) => {
            let (minimum, maximum) = parameter.and_then(IntegerParameterPattern::bounds).unwrap();
            UiParameterPatternProjection {
                mode: "weighted_choice",
                values: values.clone(),
                weights: weights.clone(),
                minimum,
                maximum,
                cycles: 1,
                looped: true,
                seed_offset: *seed_offset,
                phase: 0,
            }
        }
        Some(IntegerParameterPattern::LinearRamp {
            start,
            end,
            cycles,
            looped,
        }) => UiParameterPatternProjection {
            mode: "linear_ramp",
            values: Vec::new(),
            weights: Vec::new(),
            minimum: *start,
            maximum: *end,
            cycles: *cycles,
            looped: *looped,
            seed_offset: 0,
            phase: 0,
        },
        Some(IntegerParameterPattern::TriangleLfo {
            low,
            high,
            period,
            phase,
        }) => UiParameterPatternProjection {
            mode: "triangle_lfo",
            values: Vec::new(),
            weights: Vec::new(),
            minimum: *low,
            maximum: *high,
            cycles: *period,
            looped: true,
            seed_offset: 0,
            phase: *phase,
        },
    }
}
impl From<liminal_engine::TransformEvaluation> for UiTransformPreview {
    fn from(evaluation: liminal_engine::TransformEvaluation) -> Self {
        Self {
            notes: evaluation.notes.iter().map(UiNote::from).collect(),
            traces: evaluation.traces,
            explanations: evaluation
                .explanations
                .iter()
                .map(UiEventExplanation::from)
                .collect(),
            removed_explanations: evaluation
                .removed_explanations
                .iter()
                .map(UiEventExplanation::from)
                .collect(),
        }
    }
}
impl From<&liminal_engine::EventExplanation> for UiEventExplanation {
    fn from(explanation: &liminal_engine::EventExplanation) -> Self {
        Self {
            event_id: explanation.event_id.to_string(),
            source_event_id: explanation.source_event_id.to_string(),
            steps: explanation
                .steps
                .iter()
                .map(|step| UiEventTransformStep {
                    node_id: step.node_id,
                    kind: step.kind,
                    resolved_parameter: step.resolved_parameter,
                    resolved_secondary_parameter: step.resolved_secondary_parameter,
                    input_event_id: step.input_event_id.to_string(),
                    output_event_id: step.output_event_id.to_string(),
                    changes: step.changes.clone(),
                })
                .collect(),
        }
    }
}

impl From<&NoteEvent> for UiNote {
    fn from(note: &NoteEvent) -> Self {
        Self {
            id: note.id.0.to_string(),
            start: UiTime {
                numerator: note.start.numerator(),
                denominator: note.start.denominator(),
            },
            duration: UiTime {
                numerator: note.duration.numerator(),
                denominator: note.duration.denominator(),
            },
            pitch: note.pitch,
            velocity: note.velocity,
            channel: note.channel,
            timing_offset_micros: note.timing_offset_micros,
        }
    }
}

fn tuning_output_name(mode: &liminal_tuning::TuningOutputMode) -> &'static str {
    match mode {
        liminal_tuning::TuningOutputMode::TwelveTet => "twelve_tet",
        liminal_tuning::TuningOutputMode::MonophonicPitchBend { .. } => "monophonic_pitch_bend",
        liminal_tuning::TuningOutputMode::ChannelPerNote { .. } => "channel_per_note",
        liminal_tuning::TuningOutputMode::MpeLower { .. } => "mpe_lower",
        liminal_tuning::TuningOutputMode::MpeUpper { .. } => "mpe_upper",
    }
}

pub(super) fn ui_tuning_pitch(
    input_note: u8,
    resolution: Option<liminal_tuning::ResolvedPitch>,
) -> UiTuningPitch {
    match resolution {
        Some(pitch) => UiTuningPitch {
            input_note,
            mapped: true,
            scale_degree: Some(pitch.scale_degree),
            target_frequency_microhertz: Some(pitch.target_frequency_microhertz),
            midi_note: Some(pitch.midi_note),
            pitch_bend: Some(pitch.pitch_bend),
            error_microcents: Some(pitch.error_microcents),
        },
        None => UiTuningPitch {
            input_note,
            mapped: false,
            scale_degree: None,
            target_frequency_microhertz: None,
            midi_note: None,
            pitch_bend: None,
            error_microcents: None,
        },
    }
}
pub(super) fn ui_project(project: &Project) -> UiProject {
    UiProject {
        name: project.name.clone(),
        tempo_bpm: project.tempo_bpm,
        root_seed: project.root_seed.to_string(),
        tuning_description: project.tuning.scale.description.clone(),
        tuning_pitch_count: project.tuning.scale.pitches.len(),
        tuning_keyboard_map_size: project.tuning.keyboard_mapping.map_size,
        tracks: project
            .tracks
            .iter()
            .map(|track| {
                let tuning = track.tuning_override.as_ref().unwrap_or(&project.tuning);
                UiTrack {
                    id: track.id.0,
                    name: track.name.clone(),
                    muted: track.muted,
                    destination: track.route.destination.clone(),
                    channel_override: track.route.channel_override,
                    tuning_description: tuning.scale.description.clone(),
                    tuning_pitch_count: tuning.scale.pitches.len(),
                    tuning_output_mode: tuning_output_name(&track.route.tuning_output),
                    tuning_bend_range_semitones: track.route.tuning_output.bend_range_semitones(),
                    tuning_channel_count: track
                        .route
                        .tuning_output
                        .channels(track.route.channel_override.unwrap_or(0))
                        .len(),
                    has_tuning_override: track.tuning_override.is_some(),
                    active_pattern: track.active_pattern.0,
                    patterns: track
                        .patterns
                        .iter()
                        .map(|pattern| UiPattern {
                            id: pattern.id.0,
                            name: pattern.name.clone(),
                            length: UiTime {
                                numerator: pattern.length.numerator(),
                                denominator: pattern.length.denominator(),
                            },
                        })
                        .collect(),
                }
            })
            .collect(),
        scenes: project
            .scenes
            .iter()
            .map(|scene| UiScene {
                id: scene.id.0,
                name: scene.name.clone(),
                evolution_policy: match scene.evolution_policy {
                    EvolutionStatePolicy::Preserve => "preserve",
                    EvolutionStatePolicy::Reset => "reset",
                },
            })
            .collect(),
        active_scene: project.active_scene.map(|scene| scene.0),
        send_midi_clock: project.send_midi_clock,
        midi_clock_destination: project.midi_clock_destination.clone(),
        midi_clock_slave_enabled: project.midi_clock_slave.enabled,
        midi_clock_input: project.midi_clock_slave.input_port.clone(),
        link_enabled: project.link.enabled,
        link_start_stop_sync: project.link.start_stop_sync,
        link_quantum: project.link.quantum,
        performance_replay_enabled: project.performance_replay_enabled,
        performance_events: project
            .performance
            .iter()
            .enumerate()
            .map(|(index, event)| {
                let (
                    action_kind,
                    target_id,
                    probability_milli,
                    muted,
                    quantization_kind,
                    quantization_bars,
                    custom_quantization,
                    description,
                ) = match event.action {
                    PerformanceAction::SceneLaunch {
                        scene_id,
                        quantization,
                    } => {
                        let (kind, bars, custom) = match quantization {
                            LaunchQuantization::Immediate => ("immediate", None, None),
                            LaunchQuantization::Step => ("step", None, None),
                            LaunchQuantization::Beat => ("beat", None, None),
                            LaunchQuantization::Bar => ("bar", None, None),
                            LaunchQuantization::Bars(value) => ("bars", Some(value), None),
                            LaunchQuantization::CommonPatternBoundary => {
                                ("common_pattern", None, None)
                            }
                            LaunchQuantization::Custom(value) => (
                                "custom",
                                None,
                                Some(UiTime {
                                    numerator: value.numerator(),
                                    denominator: value.denominator(),
                                }),
                            ),
                        };
                        (
                            "scene_launch",
                            scene_id.0,
                            None,
                            None,
                            Some(kind),
                            bars,
                            custom,
                            format!("Scene {} / {:?}", scene_id.0, quantization),
                        )
                    }
                    PerformanceAction::MacroMovement {
                        lane_id,
                        probability_milli,
                    } => (
                        "macro_movement",
                        lane_id.0,
                        Some(probability_milli),
                        None,
                        None,
                        None,
                        None,
                        format!(
                            "Lane {} probability {:.1}%",
                            lane_id.0,
                            f64::from(probability_milli) / 10.0
                        ),
                    ),
                    PerformanceAction::TrackMute { track_id, muted } => (
                        "track_mute",
                        track_id.0,
                        None,
                        Some(muted),
                        None,
                        None,
                        None,
                        format!(
                            "Track {} {}",
                            track_id.0,
                            if muted { "mute" } else { "unmute" }
                        ),
                    ),
                };
                UiPerformanceEvent {
                    index,
                    time: UiTime {
                        numerator: event.time.numerator(),
                        denominator: event.time.denominator(),
                    },
                    action_kind,
                    target_id,
                    probability_milli,
                    muted,
                    quantization_kind,
                    quantization_bars,
                    custom_quantization,
                    description,
                }
            })
            .collect(),
        procedural_lanes: project
            .procedural_lanes
            .iter()
            .map(|lane| {
                let ProceduralGenerator::Euclidean {
                    pulses,
                    steps,
                    rotation,
                    pitch,
                    velocity,
                    ..
                } = lane.generator;
                let mut probability_milli = 1_000;
                let mut ratchet_base = 1;
                let mut ratchet_increment = 0;
                let mut ratchet_every_cycles = 1;
                let mut ratchet_maximum = 1;
                for transform in &lane.transforms {
                    match *transform {
                        ProceduralTransform::SeededProbability {
                            probability_milli: value,
                            ..
                        } => probability_milli = value,
                        ProceduralTransform::RatchetAccumulator {
                            base,
                            increment,
                            every_cycles,
                            maximum,
                        } => {
                            ratchet_base = base;
                            ratchet_increment = increment;
                            ratchet_every_cycles = every_cycles;
                            ratchet_maximum = maximum;
                        }
                    }
                }
                UiProceduralLane {
                    id: lane.id.0,
                    name: lane.name.clone(),
                    track_id: lane.track_id.0,
                    pattern_id: lane.pattern_id.0,
                    pulses,
                    steps,
                    rotation,
                    pitch,
                    velocity,
                    probability_milli,
                    ratchet_base,
                    ratchet_increment,
                    ratchet_every_cycles,
                    ratchet_maximum,
                    enabled: lane.enabled,
                }
            })
            .collect(),
        evolution_lanes: project
            .evolution_lanes
            .iter()
            .map(|lane| {
                let mut mode = "density_recovery";
                let mut increment = 1;
                let mut every_cycles = 1;
                let mut high_threshold = lane.maximum;
                let mut high_cycles = 1;
                let mut sparse_pulses = lane.minimum;
                let mut sparse_cycles = 1;
                let mut urn_values = Vec::new();
                let mut urn_weights = Vec::new();
                let mut urn_fatigue_milli = 0;
                let mut urn_recovery_milli = 0;
                let mut urn_seed_offset = String::from("0");
                let mut trajectory_target = lane.initial_value;
                let mut trajectory_amount = 1;
                let mut trajectory_lower = lane.minimum;
                let mut trajectory_upper = lane.maximum;
                let mut trajectory_reset_at = lane.maximum;
                let mut trajectory_reset_to = lane.minimum;
                for operator in &lane.operators {
                    match operator {
                        EvolutionOperator::Accumulate {
                            amount,
                            every_cycles: cycles,
                        } => {
                            increment = *amount;
                            every_cycles = *cycles;
                        }
                        EvolutionOperator::SparseRecovery {
                            threshold,
                            consecutive_cycles,
                            recovery_value,
                            recovery_cycles,
                        } => {
                            high_threshold = *threshold;
                            high_cycles = *consecutive_cycles;
                            sparse_pulses = *recovery_value;
                            sparse_cycles = *recovery_cycles;
                        }
                        EvolutionOperator::SeededRandomWalk { .. } => mode = "random_walk",
                        EvolutionOperator::WeightedUrn {
                            values,
                            weights,
                            fatigue_milli,
                            recovery_milli,
                            seed_offset,
                        } => {
                            mode = "weighted_urn";
                            urn_values = values.clone();
                            urn_weights = weights.clone();
                            urn_fatigue_milli = *fatigue_milli;
                            urn_recovery_milli = *recovery_milli;
                            urn_seed_offset = seed_offset.to_string();
                        }
                        EvolutionOperator::ApproachTarget {
                            target,
                            amount,
                            every_cycles: cycles,
                        } => {
                            mode = "approach_target";
                            trajectory_target = *target;
                            trajectory_amount = *amount;
                            every_cycles = *cycles;
                        }
                        EvolutionOperator::RetreatFromTarget {
                            target,
                            amount,
                            every_cycles: cycles,
                        } => {
                            mode = "retreat_from_target";
                            trajectory_target = *target;
                            trajectory_amount = *amount;
                            every_cycles = *cycles;
                        }
                        EvolutionOperator::Oscillate {
                            lower,
                            upper,
                            amount,
                            every_cycles: cycles,
                        } => {
                            mode = "oscillate";
                            trajectory_lower = *lower;
                            trajectory_upper = *upper;
                            trajectory_amount = *amount;
                            every_cycles = *cycles;
                        }
                        EvolutionOperator::RiseThenReset {
                            amount,
                            every_cycles: cycles,
                            reset_at,
                            reset_to,
                        } => {
                            mode = "rise_then_reset";
                            trajectory_amount = *amount;
                            every_cycles = *cycles;
                            trajectory_reset_at = *reset_at;
                            trajectory_reset_to = *reset_to;
                        }
                    }
                }
                UiEvolutionLane {
                    id: lane.id.0,
                    name: lane.name.clone(),
                    procedural_lane_id: lane.procedural_lane_id.0,
                    target: match lane.target {
                        EvolutionTarget::PulseCount => "pulse_count",
                        EvolutionTarget::ProbabilityMilli => "probability_milli",
                        EvolutionTarget::RatchetCount => "ratchet_count",
                    },
                    initial_value: lane.initial_value,
                    minimum: lane.minimum,
                    maximum: lane.maximum,
                    history_capacity: lane.history_capacity,
                    mode,
                    urn_values,
                    urn_weights,
                    urn_fatigue_milli,
                    urn_recovery_milli,
                    urn_seed_offset,
                    trajectory_target,
                    trajectory_amount,
                    trajectory_lower,
                    trajectory_upper,
                    trajectory_reset_at,
                    trajectory_reset_to,
                    increment,
                    every_cycles,
                    high_threshold,
                    high_cycles,
                    sparse_pulses,
                    sparse_cycles,
                    phase_offset_cycles: lane.phase_offset_cycles,
                    enabled: lane.enabled,
                }
            })
            .collect(),
        harmony_lanes: project
            .harmony_lanes
            .iter()
            .map(|lane| UiHarmonyLane {
                id: lane.id.0,
                name: lane.name.clone(),
                track_id: lane.track_id.0,
                pattern_id: lane.pattern_id.0,
                initial_chord: lane.initial_chord.0,
                chords: lane
                    .chords
                    .iter()
                    .map(|chord| UiHarmonyChord {
                        id: chord.id.0,
                        symbol: chord.symbol.clone(),
                        root_pitch_class: chord.root_pitch_class,
                        pitch_class_mask: chord.pitch_class_mask,
                        bass_pitch_class: chord.bass_pitch_class,
                        tension_milli: chord.tension_milli,
                    })
                    .collect(),
                transitions: lane
                    .transitions
                    .iter()
                    .map(|transition| UiHarmonyTransition {
                        from: transition.from.0,
                        to: transition.to.0,
                        weight: transition.weight,
                        minimum_tension_milli: transition.minimum_tension_milli,
                        maximum_tension_milli: transition.maximum_tension_milli,
                    })
                    .collect(),
                steps_per_cycle: lane.steps_per_cycle,
                tension_curve: lane.tension_curve.clone(),
                feedback_source_track_id: match lane.tension_feedback {
                    liminal_core::HarmonyTensionFeedback::Disabled => None,
                    liminal_core::HarmonyTensionFeedback::Track {
                        source_track_id, ..
                    } => Some(source_track_id.0),
                },
                feedback_influence_milli: match lane.tension_feedback {
                    liminal_core::HarmonyTensionFeedback::Disabled => 500,
                    liminal_core::HarmonyTensionFeedback::Track {
                        influence_milli, ..
                    } => influence_milli,
                },
                recent_history_capacity: lane.recent_history_capacity,
                recent_history_penalty: lane.recent_history_penalty,
                seed_offset: lane.seed_offset.to_string(),
                velocity: lane.velocity,
                channel: lane.channel,
                gate_milli: lane.gate_milli,
                lock_to_project_key: lane.lock_to_project_key,
                voice_leading: UiVoiceLeading {
                    voice_count: lane.voice_leading.voice_count,
                    lowest_note: lane.voice_leading.lowest_note,
                    highest_note: lane.voice_leading.highest_note,
                    minimum_spacing: lane.voice_leading.minimum_spacing,
                    maximum_spacing: lane.voice_leading.maximum_spacing,
                    maximum_voice_leap: lane.voice_leading.maximum_voice_leap,
                    movement_weight: lane.voice_leading.movement_weight,
                    leap_penalty: lane.voice_leading.leap_penalty,
                    common_tone_reward: lane.voice_leading.common_tone_reward,
                    parallel_motion_penalty: lane.voice_leading.parallel_motion_penalty,
                    root_doubling_reward: lane.voice_leading.root_doubling_reward,
                    bass_movement_weight: lane.voice_leading.bass_movement_weight,
                    pinned_voices: lane.voice_leading.pinned_voices.clone(),
                },
                enabled: lane.enabled,
            })
            .collect(),
        motif_lanes: ui_motif_lanes(project),
        drum_role_lanes: ui_drum_role_lanes(project),
        cross_track_relationships: ui_cross_track_relationships(project),
        controller_mappings: project
            .controller_mappings
            .iter()
            .map(|mapping| {
                let (source_kind, source_channel, source_number) = match mapping.source {
                    MidiControlSource::ControlChange {
                        channel,
                        controller,
                    } => ("cc", channel, controller),
                    MidiControlSource::Note { channel, note } => ("note", channel, note),
                };
                let (target_kind, target_id, quantization) = match mapping.target {
                    ControllerTarget::ProceduralProbability { lane_id } => {
                        ("probability", lane_id.0, "")
                    }
                    ControllerTarget::SceneLaunch {
                        scene_id,
                        quantization,
                    } => (
                        "scene",
                        scene_id.0,
                        match quantization {
                            LaunchQuantization::Immediate => "immediate",
                            LaunchQuantization::Step => "step",
                            LaunchQuantization::Beat => "beat",
                            LaunchQuantization::Bar => "bar",
                            LaunchQuantization::Bars(2) => "2_bars",
                            LaunchQuantization::Bars(4) => "4_bars",
                            LaunchQuantization::Bars(_) | LaunchQuantization::Custom(_) => "custom",
                            LaunchQuantization::CommonPatternBoundary => "common_pattern",
                        },
                    ),
                    ControllerTarget::TrackMute { track_id } => ("track_mute", track_id.0, ""),
                };
                let (mode, minimum, maximum) = match mapping.mode {
                    ControllerMappingMode::Absolute { minimum, maximum } => {
                        ("absolute", minimum, maximum)
                    }
                    ControllerMappingMode::Trigger { threshold } => {
                        ("trigger", u16::from(threshold), u16::from(threshold))
                    }
                    ControllerMappingMode::Toggle { threshold } => {
                        ("toggle", u16::from(threshold), u16::from(threshold))
                    }
                };
                UiControllerMapping {
                    id: mapping.id.0,
                    name: mapping.name.clone(),
                    source_kind,
                    source_channel,
                    source_number,
                    target_kind,
                    target_id,
                    mode,
                    minimum,
                    maximum,
                    quantization,
                    enabled: mapping.enabled,
                }
            })
            .collect(),
        pattern_transforms: project
            .pattern_transforms
            .iter()
            .map(|graph| UiPatternTransformGraph {
                track_id: graph.track_id.0,
                pattern_id: graph.pattern_id.0,
                nodes: graph
                    .nodes
                    .iter()
                    .map(|node| {
                        let (kind, amount, secondary, denominator, seed_offset) = match node.kind {
                            PatternTransformKind::Transpose { semitones } => {
                                ("transpose", i64::from(semitones), 0, 1, 0)
                            }
                            PatternTransformKind::Rotate { offset } => {
                                ("rotate", offset.numerator(), 0, offset.denominator(), 0)
                            }
                            PatternTransformKind::Reverse => ("reverse", 0, 0, 1, 0),
                            PatternTransformKind::MirrorTime => ("mirror_time", 0, 0, 1, 0),
                            PatternTransformKind::Stretch { factor_milli } => {
                                ("stretch", i64::from(factor_milli), 0, 1, 0)
                            }
                            PatternTransformKind::Compress { factor_milli } => {
                                ("compress", i64::from(factor_milli), 0, 1, 0)
                            }
                            PatternTransformKind::Repeat { times } => {
                                ("repeat", i64::from(times), 0, 1, 0)
                            }
                            PatternTransformKind::Stutter { slices, index } => {
                                ("stutter", i64::from(slices), i64::from(index), 1, 0)
                            }
                            PatternTransformKind::Mask { steps, step_mask } => {
                                ("mask", i64::from(steps), i64::from(step_mask), 1, 0)
                            }
                            PatternTransformKind::Fragment { parts, index } => {
                                ("fragment", i64::from(parts), i64::from(index), 1, 0)
                            }
                            PatternTransformKind::Crop { parts, index } => {
                                ("crop", i64::from(parts), i64::from(index), 1, 0)
                            }
                            PatternTransformKind::PolymetricRemap {
                                source_steps,
                                target_steps,
                            } => (
                                "polymetric_remap",
                                i64::from(source_steps),
                                i64::from(target_steps),
                                1,
                                0,
                            ),
                            PatternTransformKind::EventRedistribute => {
                                ("event_redistribute", 0, 0, 1, 0)
                            }
                            PatternTransformKind::InterlockingComplement { steps, step_mask } => (
                                "interlocking_complement",
                                i64::from(steps),
                                i64::from(step_mask),
                                1,
                                0,
                            ),
                            PatternTransformKind::EuclideanRedistribute { pulses, steps } => (
                                "euclidean_redistribute",
                                i64::from(pulses),
                                i64::from(steps),
                                1,
                                0,
                            ),
                            PatternTransformKind::EuclideanAccent { pulses, steps } => (
                                "euclidean_accent",
                                i64::from(pulses),
                                i64::from(steps),
                                1,
                                0,
                            ),
                            PatternTransformKind::TupletSubdivision { notes, in_space_of } => (
                                "tuplet_subdivision",
                                i64::from(notes),
                                i64::from(in_space_of),
                                1,
                                0,
                            ),
                            PatternTransformKind::PhraseBoundaryFill { steps, count } => (
                                "phrase_boundary_fill",
                                i64::from(steps),
                                i64::from(count),
                                1,
                                0,
                            ),
                            PatternTransformKind::AccentMap { steps, step_mask } => {
                                ("accent_map", i64::from(steps), i64::from(step_mask), 1, 0)
                            }
                            PatternTransformKind::GhostDerive {
                                probability_milli,
                                velocity_milli,
                                seed_offset,
                            } => (
                                "ghost_derive",
                                i64::from(probability_milli),
                                i64::from(velocity_milli),
                                1,
                                seed_offset,
                            ),
                            PatternTransformKind::TieAdjacent { maximum_gap_milli } => {
                                ("tie_adjacent", i64::from(maximum_gap_milli), 0, 1, 0)
                            }
                            PatternTransformKind::ReleaseShape { amount_milli } => {
                                ("release_shape", i64::from(amount_milli), 0, 1, 0)
                            }
                            PatternTransformKind::VelocityArticulation {
                                threshold,
                                gate_milli,
                            } => (
                                "velocity_articulation",
                                i64::from(threshold),
                                i64::from(gate_milli),
                                1,
                                0,
                            ),
                            PatternTransformKind::Ratchet { count, gate_milli } => {
                                ("ratchet", i64::from(count), i64::from(gate_milli), 1, 0)
                            }
                            PatternTransformKind::Swing {
                                steps,
                                amount_milli,
                            } => ("swing", i64::from(steps), i64::from(amount_milli), 1, 0),
                            PatternTransformKind::DensityFill {
                                steps,
                                probability_milli,
                                seed_offset,
                            } => (
                                "density_fill",
                                i64::from(steps),
                                i64::from(probability_milli),
                                1,
                                seed_offset,
                            ),
                            PatternTransformKind::DurationGate { amount_milli } => {
                                ("duration_gate", i64::from(amount_milli), 0, 1, 0)
                            }
                            PatternTransformKind::TimingNudge { offset_micros } => {
                                ("timing_nudge", i64::from(offset_micros), 0, 1, 0)
                            }
                            PatternTransformKind::Flam {
                                delay_micros,
                                velocity_milli,
                            } => (
                                "flam",
                                i64::from(delay_micros),
                                i64::from(velocity_milli),
                                1,
                                0,
                            ),
                            PatternTransformKind::VelocityScale { amount_milli } => {
                                ("velocity_scale", i64::from(amount_milli), 0, 1, 0)
                            }
                            PatternTransformKind::VelocityCurve { midpoint } => {
                                ("velocity_curve", i64::from(midpoint), 0, 1, 0)
                            }
                            PatternTransformKind::RepetitionVelocity { amount_milli } => {
                                ("repetition_velocity", i64::from(amount_milli), 0, 1, 0)
                            }
                            PatternTransformKind::SeededThin {
                                probability_milli,
                                seed_offset,
                            } => (
                                "seeded_thin",
                                i64::from(probability_milli),
                                0,
                                1,
                                seed_offset,
                            ),
                            PatternTransformKind::PhraseDensity {
                                probability_milli,
                                phrase_cycles,
                                seed_offset,
                            } => (
                                "phrase_density",
                                i64::from(probability_milli),
                                i64::from(phrase_cycles),
                                1,
                                seed_offset,
                            ),
                            PatternTransformKind::InvertPitch { axis } => {
                                ("invert_pitch", i64::from(axis), 0, 1, 0)
                            }
                            PatternTransformKind::OctaveDisplace { octaves } => {
                                ("octave_displace", i64::from(octaves), 0, 1, 0)
                            }
                            PatternTransformKind::PedalTone { pitch } => {
                                ("pedal_tone", i64::from(pitch), 0, 1, 0)
                            }
                            PatternTransformKind::PitchClassMask {
                                root,
                                pitch_class_mask,
                            } => (
                                "pitch_class_mask",
                                i64::from(root),
                                i64::from(pitch_class_mask),
                                1,
                                0,
                            ),
                            PatternTransformKind::ScaleQuantize {
                                root,
                                pitch_class_mask,
                            } => (
                                "scale_quantize",
                                i64::from(root),
                                i64::from(pitch_class_mask),
                                1,
                                0,
                            ),
                            PatternTransformKind::RegisterFold { low, high } => {
                                ("register_fold", i64::from(low), i64::from(high), 1, 0)
                            }
                            PatternTransformKind::LimitLeap { maximum_semitones } => {
                                ("limit_leap", i64::from(maximum_semitones), 0, 1, 0)
                            }
                            PatternTransformKind::IntervalRemap {
                                source_semitones,
                                target_semitones,
                            } => (
                                "interval_remap",
                                i64::from(source_semitones),
                                i64::from(target_semitones),
                                1,
                                0,
                            ),
                            PatternTransformKind::Legato { overlap_milli } => {
                                ("legato", i64::from(overlap_milli), 0, 1, 0)
                            }
                            PatternTransformKind::ApplyReusable { graph_id } => (
                                "apply_reusable",
                                i64::try_from(graph_id.0).unwrap_or(i64::MAX),
                                0,
                                1,
                                0,
                            ),
                        };
                        let (condition_kind, condition_amount, condition_offset) =
                            match node.condition {
                                TransformCondition::Always => ("always", 1, 0),
                                TransformCondition::Every { period, offset } => {
                                    ("every", period, offset)
                                }
                                TransformCondition::SeededProbability {
                                    probability_milli, ..
                                } => ("probability", probability_milli, 0),
                            };
                        let primary_parameter =
                            ui_parameter_pattern(node.parameter.as_ref(), amount);
                        let secondary_parameter =
                            ui_parameter_pattern(node.secondary_parameter.as_ref(), secondary);
                        let (input_mode, input_node_ids) = match &node.input {
                            TransformInput::Previous => ("previous", Vec::new()),
                            TransformInput::Source => ("source", Vec::new()),
                            TransformInput::Node(input) => ("node", vec![input.0]),
                            TransformInput::Merge(inputs) => {
                                ("merge", inputs.iter().map(|input| input.0).collect())
                            }
                        };
                        UiPatternTransform {
                            id: node.id.0,
                            kind,
                            enabled: node.enabled,
                            input_mode,
                            input_node_ids,
                            amount,
                            secondary,
                            denominator,
                            seed_offset,
                            condition_kind,
                            condition_amount,
                            condition_offset,
                            parameter_mode: primary_parameter.mode,
                            parameter_values: primary_parameter.values,
                            parameter_weights: primary_parameter.weights,
                            parameter_minimum: primary_parameter.minimum,
                            parameter_maximum: primary_parameter.maximum,
                            parameter_cycles: primary_parameter.cycles,
                            parameter_looped: primary_parameter.looped,
                            parameter_seed_offset: primary_parameter.seed_offset,
                            parameter_phase: primary_parameter.phase,
                            secondary_parameter_mode: secondary_parameter.mode,
                            secondary_parameter_values: secondary_parameter.values,
                            secondary_parameter_weights: secondary_parameter.weights,
                            secondary_parameter_minimum: secondary_parameter.minimum,
                            secondary_parameter_maximum: secondary_parameter.maximum,
                            secondary_parameter_cycles: secondary_parameter.cycles,
                            secondary_parameter_looped: secondary_parameter.looped,
                            secondary_parameter_seed_offset: secondary_parameter.seed_offset,
                            secondary_parameter_phase: secondary_parameter.phase,
                        }
                    })
                    .collect(),
            })
            .collect(),
        reusable_transform_graphs: project
            .reusable_transform_graphs
            .iter()
            .map(|graph| UiReusableTransformGraph {
                id: graph.id.0,
                name: graph.name.clone(),
                node_count: graph.nodes.len(),
            })
            .collect(),
        tension: UiTensionSettings {
            enabled: project.tension.enabled,
            harmony_root: project.tension.harmony_root,
            harmony_pitch_class_mask: project.tension.harmony_pitch_class_mask,
            density_reference: project.tension.density_reference,
            phrase_cycles: project.tension.phrase_cycles,
            density_weight: project.tension.weights.density,
            syncopation_weight: project.tension.weights.syncopation,
            average_velocity_weight: project.tension.weights.average_velocity,
            register_weight: project.tension.weights.register,
            dissonance_weight: project.tension.weights.dissonance,
            chromatic_alteration_weight: project.tension.weights.chromatic_alteration,
            interval_size_weight: project.tension.weights.interval_size,
            event_rate_acceleration_weight: project.tension.weights.event_rate_acceleration,
            phrase_instability_weight: project.tension.weights.phrase_instability,
            controller_intensity_weight: project.tension.weights.controller_intensity,
        },
    }
}
