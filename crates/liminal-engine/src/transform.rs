use std::collections::{BTreeMap, BTreeSet};

mod catalog;
#[cfg(test)]
mod dynamics_tests;
mod musical;
#[cfg(test)]
mod rhythm_tests;
#[cfg(test)]
mod structural_tests;

use catalog::derived_event_id as derived_transform_event_id;
use liminal_core::{
    Event, EventId, IntegerParameterPattern, NoteEvent, Pattern, PatternTransformGraph,
    PatternTransformKind, Provenance, ReusableTransformGraph, TransformCondition, TransformInput,
    TransformNodeId, derive_seed,
};
use liminal_time::{MusicalTime, TimeError};
use serde::Serialize;

use crate::{EngineError, time_math::scale_time};

fn wrap_pattern_time(
    time: MusicalTime,
    pattern_length: MusicalTime,
) -> Result<MusicalTime, TimeError> {
    let scaled_numerator = i128::from(time.numerator()) * i128::from(pattern_length.denominator());
    let scaled_denominator =
        i128::from(time.denominator()) * i128::from(pattern_length.numerator());
    let cycles = scaled_numerator.div_euclid(scaled_denominator);
    let wrapped = time.checked_sub(
        pattern_length.checked_mul_i64(i64::try_from(cycles).map_err(|_| TimeError::Overflow)?)?,
    )?;
    debug_assert!(wrapped >= MusicalTime::ZERO && wrapped < pattern_length);
    Ok(wrapped)
}

fn transform_condition_matches(
    project_seed: u64,
    graph: &PatternTransformGraph,
    node: &liminal_core::TransformNode,
    cycle: i64,
) -> bool {
    match node.condition {
        TransformCondition::Always => true,
        TransformCondition::Every { period, offset } => {
            cycle.rem_euclid(i64::from(period)) == i64::from(offset)
        }
        TransformCondition::SeededProbability {
            probability_milli,
            seed_offset,
        } => {
            derive_seed(
                project_seed,
                &[
                    b"transform-condition",
                    &graph.track_id.0.to_le_bytes(),
                    &graph.pattern_id.0.to_le_bytes(),
                    &node.id.0.to_le_bytes(),
                    &cycle.to_le_bytes(),
                    &seed_offset.to_le_bytes(),
                ],
            ) % 1_000
                < u64::from(probability_milli)
        }
    }
}

fn parameter_evaluation_cycle(
    pattern: &IntegerParameterPattern,
    condition: &TransformCondition,
    cycle: i64,
) -> i64 {
    if matches!(pattern, IntegerParameterPattern::ShuffledBag { .. })
        && let TransformCondition::Every { period, offset } = condition
        && *period > 0
    {
        return cycle
            .saturating_sub(i64::from(*offset))
            .div_euclid(i64::from(*period))
            .max(0);
    }
    cycle
}

fn evaluate_integer_parameter(
    pattern: &IntegerParameterPattern,
    seed_domain: &[u8],
    project_seed: u64,
    graph: &PatternTransformGraph,
    node_id: u64,
    cycle: i64,
) -> Result<i64, EngineError> {
    let cycle = cycle.max(0);
    match pattern {
        IntegerParameterPattern::Constant(value) => Ok(*value),
        IntegerParameterPattern::Sequence { values, looped } => {
            let cycle_index =
                usize::try_from(cycle).map_err(|_| EngineError::TransformParameterOutOfRange)?;
            let index = if *looped {
                cycle_index % values.len()
            } else {
                cycle_index.min(values.len() - 1)
            };
            Ok(values[index])
        }
        IntegerParameterPattern::SeededRange {
            minimum,
            maximum,
            seed_offset,
        } => {
            let width = u64::try_from(i128::from(*maximum) - i128::from(*minimum) + 1)
                .map_err(|_| EngineError::TransformParameterOutOfRange)?;
            let decision = derive_seed(
                project_seed,
                &[
                    seed_domain,
                    &graph.track_id.0.to_le_bytes(),
                    &graph.pattern_id.0.to_le_bytes(),
                    &node_id.to_le_bytes(),
                    &cycle.to_le_bytes(),
                    &seed_offset.to_le_bytes(),
                ],
            ) % width;
            i64::try_from(i128::from(*minimum) + i128::from(decision))
                .map_err(|_| EngineError::TransformParameterOutOfRange)
        }
        IntegerParameterPattern::ShuffledBag {
            values,
            seed_offset,
        } => {
            if values.len() < 2 {
                return Err(EngineError::TransformParameterOutOfRange);
            }
            let cycle_index =
                usize::try_from(cycle).map_err(|_| EngineError::TransformParameterOutOfRange)?;
            let bag_position = cycle_index % values.len();
            let bag_epoch = u64::try_from(cycle_index / values.len())
                .map_err(|_| EngineError::TransformParameterOutOfRange)?;
            let anchor_index = usize::try_from(
                derive_seed(
                    project_seed,
                    &[
                        seed_domain,
                        b"shuffled-bag-anchor",
                        &graph.track_id.0.to_le_bytes(),
                        &graph.pattern_id.0.to_le_bytes(),
                        &node_id.to_le_bytes(),
                        &seed_offset.to_le_bytes(),
                    ],
                ) % u64::try_from(values.len())
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?,
            )
            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
            let mut bag = Vec::with_capacity(values.len());
            bag.push(values[anchor_index]);
            bag.extend(
                values
                    .iter()
                    .enumerate()
                    .filter_map(|(index, value)| (index != anchor_index).then_some(*value)),
            );
            for index in (2..bag.len()).rev() {
                let choice = 1 + usize::try_from(
                    derive_seed(
                        project_seed,
                        &[
                            seed_domain,
                            b"shuffled-bag-order",
                            &graph.track_id.0.to_le_bytes(),
                            &graph.pattern_id.0.to_le_bytes(),
                            &node_id.to_le_bytes(),
                            &seed_offset.to_le_bytes(),
                            &bag_epoch.to_le_bytes(),
                            &u64::try_from(index)
                                .map_err(|_| EngineError::TransformParameterOutOfRange)?
                                .to_le_bytes(),
                        ],
                    ) % u64::try_from(index)
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?,
                )
                .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                bag.swap(index, choice);
            }
            Ok(bag[bag_position])
        }
        IntegerParameterPattern::WeightedChoice {
            values,
            weights,
            seed_offset,
        } => {
            if values.len() < 2 || values.len() != weights.len() {
                return Err(EngineError::TransformParameterOutOfRange);
            }
            let total = weights
                .iter()
                .try_fold(0_u64, |sum, weight| sum.checked_add(u64::from(*weight)))
                .ok_or(EngineError::TransformParameterOutOfRange)?;
            if total == 0 {
                return Err(EngineError::TransformParameterOutOfRange);
            }
            let mut ticket = derive_seed(
                project_seed,
                &[
                    seed_domain,
                    b"weighted-choice",
                    &graph.track_id.0.to_le_bytes(),
                    &graph.pattern_id.0.to_le_bytes(),
                    &node_id.to_le_bytes(),
                    &cycle.to_le_bytes(),
                    &seed_offset.to_le_bytes(),
                ],
            ) % total;
            for (value, weight) in values.iter().zip(weights) {
                if ticket < u64::from(*weight) {
                    return Ok(*value);
                }
                ticket = ticket.saturating_sub(u64::from(*weight));
            }
            Err(EngineError::TransformParameterOutOfRange)
        }
        IntegerParameterPattern::LinearRamp {
            start,
            end,
            cycles,
            looped,
        } => {
            let length = i64::from(*cycles);
            let position = if *looped {
                cycle.rem_euclid(length + 1)
            } else {
                cycle.min(length)
            };
            let value = i128::from(*start)
                + (i128::from(*end) - i128::from(*start)) * i128::from(position)
                    / i128::from(length);
            i64::try_from(value).map_err(|_| EngineError::TransformParameterOutOfRange)
        }
        IntegerParameterPattern::TriangleLfo {
            low,
            high,
            period,
            phase,
        } => {
            let period = i64::from(*period);
            let position = (cycle + i64::from(*phase)).rem_euclid(period);
            let rising_length = period / 2;
            let (numerator, denominator) = if position <= rising_length {
                (position, rising_length)
            } else {
                (period - position, period - rising_length)
            };
            let value = i128::from(*low)
                + (i128::from(*high) - i128::from(*low)) * i128::from(numerator)
                    / i128::from(denominator);
            i64::try_from(value).map_err(|_| EngineError::TransformParameterOutOfRange)
        }
    }
}

fn transform_kind_name(kind: &PatternTransformKind) -> &'static str {
    match kind {
        PatternTransformKind::Transpose { .. } => "transpose",
        PatternTransformKind::Rotate { .. } => "rotate",
        PatternTransformKind::Reverse => "reverse",
        PatternTransformKind::MirrorTime => "mirror_time",
        PatternTransformKind::Stretch { .. } => "stretch",
        PatternTransformKind::Compress { .. } => "compress",
        PatternTransformKind::Repeat { .. } => "repeat",
        PatternTransformKind::Stutter { .. } => "stutter",
        PatternTransformKind::Mask { .. } => "mask",
        PatternTransformKind::Fragment { .. } => "fragment",
        PatternTransformKind::Crop { .. } => "crop",
        PatternTransformKind::PolymetricRemap { .. } => "polymetric_remap",
        PatternTransformKind::EventRedistribute => "event_redistribute",
        PatternTransformKind::InterlockingComplement { .. } => "interlocking_complement",
        PatternTransformKind::EuclideanRedistribute { .. } => "euclidean_redistribute",
        PatternTransformKind::EuclideanAccent { .. } => "euclidean_accent",
        PatternTransformKind::TupletSubdivision { .. } => "tuplet_subdivision",
        PatternTransformKind::PhraseBoundaryFill { .. } => "phrase_boundary_fill",
        PatternTransformKind::AccentMap { .. } => "accent_map",
        PatternTransformKind::GhostDerive { .. } => "ghost_derive",
        PatternTransformKind::TieAdjacent { .. } => "tie_adjacent",
        PatternTransformKind::ReleaseShape { .. } => "release_shape",
        PatternTransformKind::VelocityArticulation { .. } => "velocity_articulation",
        PatternTransformKind::Ratchet { .. } => "ratchet",
        PatternTransformKind::Swing { .. } => "swing",
        PatternTransformKind::DensityFill { .. } => "density_fill",
        PatternTransformKind::DurationGate { .. } => "duration_gate",
        PatternTransformKind::TimingNudge { .. } => "timing_nudge",
        PatternTransformKind::Flam { .. } => "flam",
        PatternTransformKind::VelocityScale { .. } => "velocity_scale",
        PatternTransformKind::VelocityCurve { .. } => "velocity_curve",
        PatternTransformKind::RepetitionVelocity { .. } => "repetition_velocity",
        PatternTransformKind::SeededThin { .. } => "seeded_thin",
        PatternTransformKind::PhraseDensity { .. } => "phrase_density",
        PatternTransformKind::InvertPitch { .. } => "invert_pitch",
        PatternTransformKind::OctaveDisplace { .. } => "octave_displace",
        PatternTransformKind::PedalTone { .. } => "pedal_tone",
        PatternTransformKind::PitchClassMask { .. } => "pitch_class_mask",
        PatternTransformKind::ScaleQuantize { .. } => "scale_quantize",
        PatternTransformKind::RegisterFold { .. } => "register_fold",
        PatternTransformKind::LimitLeap { .. } => "limit_leap",
        PatternTransformKind::IntervalRemap { .. } => "interval_remap",
        PatternTransformKind::Legato { .. } => "legato",
        PatternTransformKind::ApplyReusable { .. } => "apply_reusable",
    }
}

fn quantize_pitch_to_mask(pitch: u8, root: u8, mask: u16) -> u8 {
    let allowed = |candidate: u8| {
        let relative = (i16::from(candidate % 12) - i16::from(root)).rem_euclid(12);
        mask & (1_u16 << u32::try_from(relative).unwrap_or(0)) != 0
    };
    for distance in 0..=127_u8 {
        if let Some(candidate) = pitch.checked_sub(distance)
            && allowed(candidate)
        {
            return candidate;
        }
        if distance > 0
            && let Some(candidate) = pitch.checked_add(distance)
            && candidate <= 127
            && allowed(candidate)
        {
            return candidate;
        }
    }
    pitch
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TransformTrace {
    pub node_id: u64,
    pub kind: &'static str,
    pub enabled: bool,
    pub condition_matched: bool,
    pub before_count: usize,
    pub after_count: usize,
    pub changed_events: usize,
    pub resolved_parameter: Option<i64>,
    pub resolved_secondary_parameter: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventTransformStep {
    pub node_id: u64,
    pub kind: &'static str,
    pub resolved_parameter: Option<i64>,
    pub resolved_secondary_parameter: Option<i64>,
    pub input_event_id: u64,
    pub output_event_id: u64,
    pub changes: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventExplanation {
    pub event_id: u64,
    pub source_event_id: u64,
    pub steps: Vec<EventTransformStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WorkingExplanation {
    source_event_id: u64,
    steps: Vec<EventTransformStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TransformEvaluation {
    pub notes: Vec<NoteEvent>,
    pub traces: Vec<TransformTrace>,
    pub explanations: Vec<EventExplanation>,
    pub removed_explanations: Vec<EventExplanation>,
}

fn event_changes(before: &NoteEvent, after: &NoteEvent) -> Vec<&'static str> {
    let mut changes = Vec::new();
    if before.id != after.id {
        changes.push("identity");
    }
    if before.start != after.start {
        changes.push("start");
    }
    if before.duration != after.duration {
        changes.push("duration");
    }
    if before.pitch != after.pitch {
        changes.push("pitch");
    }
    if before.velocity != after.velocity {
        changes.push("velocity");
    }
    if before.release_velocity != after.release_velocity {
        changes.push("release_velocity");
    }
    if before.channel != after.channel {
        changes.push("channel");
    }
    if before.timing_offset_micros != after.timing_offset_micros {
        changes.push("timing");
    }
    changes
}

fn derived_copy_limit(kind: &PatternTransformKind, resolved_parameter: Option<i64>) -> u8 {
    match kind {
        PatternTransformKind::Repeat { times } => resolved_parameter
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(*times),
        PatternTransformKind::Stutter { slices, .. } => resolved_parameter
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(*slices),
        PatternTransformKind::Ratchet { count, .. } => resolved_parameter
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(*count),
        PatternTransformKind::DensityFill { .. } => 33,
        PatternTransformKind::EuclideanRedistribute { pulses, .. } => resolved_parameter
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(*pulses),
        PatternTransformKind::TupletSubdivision { notes, .. } => resolved_parameter
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(*notes),
        PatternTransformKind::PhraseBoundaryFill { .. } => 65,
        PatternTransformKind::GhostDerive { .. } => 2,
        PatternTransformKind::Flam { .. } => 2,
        _ => 0,
    }
}

fn compose_reusable_explanation(
    node_id: u64,
    explanation: &EventExplanation,
    previous: &BTreeMap<EventId, WorkingExplanation>,
) -> WorkingExplanation {
    let nested_source_id = EventId(explanation.source_event_id);
    let mut working = previous
        .get(&nested_source_id)
        .cloned()
        .unwrap_or(WorkingExplanation {
            source_event_id: explanation.source_event_id,
            steps: Vec::new(),
        });
    working.steps.push(EventTransformStep {
        node_id,
        kind: "apply_reusable",
        resolved_parameter: None,
        resolved_secondary_parameter: None,
        input_event_id: explanation.source_event_id,
        output_event_id: explanation.source_event_id,
        changes: vec!["subgraph"],
    });
    working.steps.extend(explanation.steps.iter().cloned());
    working
}
pub fn evaluate_pattern_transforms(
    project_seed: u64,
    pattern: &Pattern,
    graph: Option<&PatternTransformGraph>,
    cycle: i64,
) -> Result<TransformEvaluation, EngineError> {
    evaluate_pattern_transforms_with_library(project_seed, pattern, graph, &[], cycle)
}

pub fn evaluate_pattern_transforms_with_library(
    project_seed: u64,
    pattern: &Pattern,
    graph: Option<&PatternTransformGraph>,
    reusable_graphs: &[ReusableTransformGraph],
    cycle: i64,
) -> Result<TransformEvaluation, EngineError> {
    evaluate_pattern_transforms_internal(project_seed, pattern, graph, reusable_graphs, cycle, 0)
}

fn evaluate_pattern_transforms_internal(
    project_seed: u64,
    pattern: &Pattern,
    graph: Option<&PatternTransformGraph>,
    reusable_graphs: &[ReusableTransformGraph],
    cycle: i64,
    depth: u8,
) -> Result<TransformEvaluation, EngineError> {
    let mut notes: Vec<_> = pattern
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Note(note) => Some(note.clone()),
            Event::ControlChange(_)
            | Event::PitchBend(_)
            | Event::ChannelPressure(_)
            | Event::PolyPressure(_)
            | Event::ProgramChange(_) => None,
        })
        .collect();
    let Some(graph) = graph else {
        let explanations = notes
            .iter()
            .map(|note| EventExplanation {
                event_id: note.id.0,
                source_event_id: note.id.0,
                steps: Vec::new(),
            })
            .collect();
        return Ok(TransformEvaluation {
            notes,
            traces: Vec::new(),
            explanations,
            removed_explanations: Vec::new(),
        });
    };
    let mut traces = Vec::with_capacity(graph.nodes.len());
    let mut removed_explanations = Vec::new();
    let mut explanations: BTreeMap<EventId, WorkingExplanation> = notes
        .iter()
        .map(|note| {
            (
                note.id,
                WorkingExplanation {
                    source_event_id: note.id.0,
                    steps: Vec::new(),
                },
            )
        })
        .collect();
    let source_notes = notes.clone();
    let source_explanations = explanations.clone();
    let mut node_outputs: BTreeMap<
        TransformNodeId,
        (Vec<NoteEvent>, BTreeMap<EventId, WorkingExplanation>),
    > = BTreeMap::new();

    for node in &graph.nodes {
        match &node.input {
            TransformInput::Previous => {}
            TransformInput::Source => {
                notes.clone_from(&source_notes);
                explanations.clone_from(&source_explanations);
            }
            TransformInput::Node(input) => {
                let (input_notes, input_explanations) = node_outputs
                    .get(input)
                    .ok_or(EngineError::InvalidTransformInput)?;
                notes.clone_from(input_notes);
                explanations.clone_from(input_explanations);
            }
            TransformInput::Merge(inputs) => {
                let mut merged_notes = Vec::new();
                let mut merged_explanations = BTreeMap::new();
                let mut used_ids = BTreeSet::new();
                for (branch_index, input) in inputs.iter().enumerate() {
                    let (branch_notes, branch_explanations) = node_outputs
                        .get(input)
                        .ok_or(EngineError::InvalidTransformInput)?;
                    for branch_note in branch_notes {
                        let mut merged_note = branch_note.clone();
                        let input_event_id = merged_note.id.0;
                        let identity_changed = !used_ids.insert(merged_note.id);
                        if identity_changed {
                            merged_note.id = derived_transform_event_id(
                                project_seed,
                                graph,
                                node.id.0,
                                input_event_id,
                                cycle,
                                u8::try_from(branch_index + 1)
                                    .map_err(|_| EngineError::InvalidTransformInput)?,
                            );
                            used_ids.insert(merged_note.id);
                        }
                        let mut explanation = branch_explanations
                            .get(&branch_note.id)
                            .cloned()
                            .unwrap_or(WorkingExplanation {
                                source_event_id: branch_note.id.0,
                                steps: Vec::new(),
                            });
                        explanation.steps.push(EventTransformStep {
                            node_id: node.id.0,
                            kind: "merge",
                            resolved_parameter: None,
                            resolved_secondary_parameter: None,
                            input_event_id,
                            output_event_id: merged_note.id.0,
                            changes: if identity_changed {
                                vec!["branch", "identity"]
                            } else {
                                vec!["branch"]
                            },
                        });
                        merged_explanations.insert(merged_note.id, explanation);
                        merged_notes.push(merged_note);
                    }
                }
                merged_notes.sort_by_key(|note| (note.start, note.id));
                notes = merged_notes;
                explanations = merged_explanations;
            }
        }
        let before = notes.clone();
        let condition_matched =
            node.enabled && transform_condition_matches(project_seed, graph, node, cycle);
        let resolved_parameter = node
            .parameter
            .as_ref()
            .map(|parameter| {
                evaluate_integer_parameter(
                    parameter,
                    b"transform-parameter-range",
                    project_seed,
                    graph,
                    node.id.0,
                    parameter_evaluation_cycle(parameter, &node.condition, cycle),
                )
            })
            .transpose()?;
        let resolved_secondary_parameter = node
            .secondary_parameter
            .as_ref()
            .map(|parameter| {
                evaluate_integer_parameter(
                    parameter,
                    b"transform-secondary-parameter-range",
                    project_seed,
                    graph,
                    node.id.0,
                    parameter_evaluation_cycle(parameter, &node.condition, cycle),
                )
            })
            .transpose()?;
        let mut lineage_already_updated = false;
        if condition_matched {
            match node.kind {
                PatternTransformKind::Transpose { semitones } => {
                    let semitones =
                        i8::try_from(resolved_parameter.unwrap_or(i64::from(semitones)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    for note in &mut notes {
                        let pitch = i16::from(note.pitch) + i16::from(semitones);
                        note.pitch = u8::try_from(pitch)
                            .map_err(|_| EngineError::TransformPitchOutOfRange)?;
                    }
                }
                PatternTransformKind::Rotate { offset } => {
                    let offset = MusicalTime::new(
                        resolved_parameter.unwrap_or(offset.numerator()),
                        offset.denominator(),
                    )?;
                    for note in &mut notes {
                        note.start =
                            wrap_pattern_time(note.start.checked_add(offset)?, pattern.length)?;
                    }
                }
                PatternTransformKind::Reverse => {
                    for note in &mut notes {
                        note.start = if note.start == MusicalTime::ZERO {
                            MusicalTime::ZERO
                        } else {
                            pattern.length.checked_sub(note.start)?
                        };
                    }
                }
                PatternTransformKind::MirrorTime => {
                    for note in &mut notes {
                        let event_end = note.start.checked_add(note.duration)?;
                        note.start = wrap_pattern_time(
                            pattern.length.checked_sub(event_end)?,
                            pattern.length,
                        )?;
                    }
                }
                PatternTransformKind::Stretch { factor_milli } => {
                    let factor_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(factor_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::stretch(&mut notes, pattern.length, factor_milli)?;
                }
                PatternTransformKind::Compress { factor_milli } => {
                    let factor_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(factor_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::compress(&mut notes, pattern.length, factor_milli)?;
                }
                PatternTransformKind::Repeat { times } => {
                    let times = u8::try_from(resolved_parameter.unwrap_or(i64::from(times)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let mut repeated = Vec::with_capacity(notes.len() * usize::from(times));
                    let segment = scale_time(pattern.length, 1, u32::from(times))?;
                    for note in &notes {
                        let scaled_start = scale_time(note.start, 1, u32::from(times))?;
                        let scaled_duration = scale_time(note.duration, 1, u32::from(times))?;
                        for copy in 0..times {
                            let mut repeated_note = note.clone();
                            repeated_note.start = scaled_start
                                .checked_add(segment.checked_mul_i64(i64::from(copy))?)?;
                            repeated_note.duration = scaled_duration;
                            if copy > 0 {
                                repeated_note.id = derived_transform_event_id(
                                    project_seed,
                                    graph,
                                    node.id.0,
                                    note.id.0,
                                    cycle,
                                    copy,
                                );
                            }
                            repeated.push(repeated_note);
                        }
                    }
                    notes = repeated;
                }
                PatternTransformKind::Stutter { slices, index } => {
                    let slices = u8::try_from(resolved_parameter.unwrap_or(i64::from(slices)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let index =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(index)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::stutter(
                        &notes,
                        pattern.length,
                        musical::DerivationScope {
                            project_seed,
                            graph,
                            node_id: node.id.0,
                            cycle,
                        },
                        slices,
                        index,
                    )?;
                }
                PatternTransformKind::Mask { steps, step_mask } => {
                    let steps = u8::try_from(resolved_parameter.unwrap_or(i64::from(steps)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let step_mask =
                        u32::try_from(resolved_secondary_parameter.unwrap_or(i64::from(step_mask)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::mask(&mut notes, pattern.length, steps, step_mask)?;
                }
                PatternTransformKind::Fragment { parts, index } => {
                    let parts = u8::try_from(resolved_parameter.unwrap_or(i64::from(parts)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let index =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(index)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    if parts == 0 || index >= parts {
                        return Err(EngineError::TransformParameterOutOfRange);
                    }
                    let segment = scale_time(pattern.length, 1, u32::from(parts))?;
                    let fragment_start = segment.checked_mul_i64(i64::from(index))?;
                    let fragment_end = fragment_start.checked_add(segment)?;
                    notes.retain(|note| note.start >= fragment_start && note.start < fragment_end);
                    for note in &mut notes {
                        note.start = note.start.checked_sub(fragment_start)?;
                    }
                }
                PatternTransformKind::Crop { parts, index } => {
                    let parts = u8::try_from(resolved_parameter.unwrap_or(i64::from(parts)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let index =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(index)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::crop(&mut notes, pattern.length, parts, index)?;
                }
                PatternTransformKind::PolymetricRemap {
                    source_steps,
                    target_steps,
                } => {
                    let source_steps =
                        u8::try_from(resolved_parameter.unwrap_or(i64::from(source_steps)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let target_steps = u8::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(target_steps)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::polymetric_remap(
                        &mut notes,
                        pattern.length,
                        source_steps,
                        target_steps,
                    )?;
                }
                PatternTransformKind::EventRedistribute => {
                    catalog::event_redistribute(&mut notes, pattern.length)?;
                }
                PatternTransformKind::InterlockingComplement { steps, step_mask } => {
                    let steps = u8::try_from(resolved_parameter.unwrap_or(i64::from(steps)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let step_mask =
                        u32::try_from(resolved_secondary_parameter.unwrap_or(i64::from(step_mask)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::interlocking_complement(&mut notes, pattern.length, steps, step_mask)?;
                }
                PatternTransformKind::EuclideanRedistribute { pulses, steps } => {
                    let pulses = u8::try_from(resolved_parameter.unwrap_or(i64::from(pulses)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let steps =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(steps)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::euclidean_redistribute(
                        &notes,
                        pattern.length,
                        musical::DerivationScope {
                            project_seed,
                            graph,
                            node_id: node.id.0,
                            cycle,
                        },
                        pulses,
                        steps,
                    )?;
                }
                PatternTransformKind::EuclideanAccent { pulses, steps } => {
                    let pulses = u8::try_from(resolved_parameter.unwrap_or(i64::from(pulses)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let steps =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(steps)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::euclidean_accent(&mut notes, pattern.length, pulses, steps)?;
                }
                PatternTransformKind::TupletSubdivision {
                    notes: count,
                    in_space_of,
                } => {
                    let count = u8::try_from(resolved_parameter.unwrap_or(i64::from(count)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let in_space_of = u8::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(in_space_of)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::tuplet_subdivision(
                        &notes,
                        musical::DerivationScope {
                            project_seed,
                            graph,
                            node_id: node.id.0,
                            cycle,
                        },
                        count,
                        in_space_of,
                    )?;
                }
                PatternTransformKind::PhraseBoundaryFill { steps, count } => {
                    let steps = u8::try_from(resolved_parameter.unwrap_or(i64::from(steps)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let count =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(count)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::phrase_boundary_fill(
                        &notes,
                        pattern.length,
                        musical::DerivationScope {
                            project_seed,
                            graph,
                            node_id: node.id.0,
                            cycle,
                        },
                        steps,
                        count,
                    )?;
                }
                PatternTransformKind::AccentMap { steps, step_mask } => {
                    let steps = u8::try_from(resolved_parameter.unwrap_or(i64::from(steps)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let step_mask =
                        u32::try_from(resolved_secondary_parameter.unwrap_or(i64::from(step_mask)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::accent_map(&mut notes, pattern.length, steps, step_mask)?;
                }
                PatternTransformKind::GhostDerive {
                    probability_milli,
                    velocity_milli,
                    seed_offset,
                } => {
                    let probability_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(probability_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let velocity_milli = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(velocity_milli)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::ghost_derive(
                        &notes,
                        musical::DerivationScope {
                            project_seed,
                            graph,
                            node_id: node.id.0,
                            cycle,
                        },
                        probability_milli,
                        velocity_milli,
                        seed_offset,
                    )?;
                }
                PatternTransformKind::TieAdjacent { maximum_gap_milli } => {
                    let maximum_gap_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(maximum_gap_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::tie_adjacent(&notes, pattern.length, maximum_gap_milli)?;
                }
                PatternTransformKind::ReleaseShape { amount_milli } => {
                    let amount_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(amount_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::release_shape(&mut notes, amount_milli)?;
                }
                PatternTransformKind::VelocityArticulation {
                    threshold,
                    gate_milli,
                } => {
                    let threshold =
                        u8::try_from(resolved_parameter.unwrap_or(i64::from(threshold)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let gate_milli = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(gate_milli)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::velocity_articulation(&mut notes, threshold, gate_milli)?;
                }
                PatternTransformKind::Ratchet { count, gate_milli } => {
                    let count = u8::try_from(resolved_parameter.unwrap_or(i64::from(count)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let gate_milli = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(gate_milli)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    if count == 0 || gate_milli == 0 || gate_milli > 1_000 {
                        return Err(EngineError::TransformParameterOutOfRange);
                    }
                    let mut ratcheted = Vec::with_capacity(notes.len() * usize::from(count));
                    for note in &notes {
                        let subdivision = scale_time(note.duration, 1, u32::from(count))?;
                        let gated = scale_time(subdivision, u32::from(gate_milli), 1_000)?;
                        for copy in 0..count {
                            let mut ratchet = note.clone();
                            ratchet.start = note
                                .start
                                .checked_add(subdivision.checked_mul_i64(i64::from(copy))?)?;
                            ratchet.duration = gated;
                            if copy > 0 {
                                ratchet.id = derived_transform_event_id(
                                    project_seed,
                                    graph,
                                    node.id.0,
                                    note.id.0,
                                    cycle,
                                    copy,
                                );
                            }
                            ratcheted.push(ratchet);
                        }
                    }
                    notes = ratcheted;
                }
                PatternTransformKind::Swing {
                    steps,
                    amount_milli,
                } => {
                    let steps = u8::try_from(resolved_parameter.unwrap_or(i64::from(steps)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let amount_milli = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(amount_milli)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::swing(&mut notes, pattern.length, steps, amount_milli)?;
                }
                PatternTransformKind::DensityFill {
                    steps,
                    probability_milli,
                    seed_offset,
                } => {
                    let steps = u8::try_from(resolved_parameter.unwrap_or(i64::from(steps)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let probability_milli = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(probability_milli)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = musical::density_fill(
                        &notes,
                        pattern.length,
                        musical::DerivationScope {
                            project_seed,
                            graph,
                            node_id: node.id.0,
                            cycle,
                        },
                        steps,
                        probability_milli,
                        seed_offset,
                    )?;
                }
                PatternTransformKind::DurationGate { amount_milli } => {
                    let amount_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(amount_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    for note in &mut notes {
                        note.duration = scale_time(note.duration, u32::from(amount_milli), 1_000)?;
                    }
                }
                PatternTransformKind::TimingNudge { offset_micros } => {
                    let offset_micros =
                        i32::try_from(resolved_parameter.unwrap_or(i64::from(offset_micros)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    for note in &mut notes {
                        note.timing_offset_micros = note
                            .timing_offset_micros
                            .checked_add(offset_micros)
                            .ok_or(EngineError::TransformTimingOutOfRange)?;
                    }
                }
                PatternTransformKind::Flam {
                    delay_micros,
                    velocity_milli,
                } => {
                    let delay_micros =
                        u32::try_from(resolved_parameter.unwrap_or(i64::from(delay_micros)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let velocity_milli = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(velocity_milli)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes = catalog::flam(
                        &notes,
                        project_seed,
                        graph,
                        node.id.0,
                        cycle,
                        delay_micros,
                        velocity_milli,
                    )?;
                }
                PatternTransformKind::VelocityScale { amount_milli } => {
                    let amount_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(amount_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    for note in &mut notes {
                        let scaled =
                            (u32::from(note.velocity) * u32::from(amount_milli) + 500) / 1_000;
                        note.velocity = u8::try_from(scaled.min(127)).unwrap_or(127);
                    }
                }
                PatternTransformKind::VelocityCurve { midpoint } => {
                    let midpoint = u8::try_from(resolved_parameter.unwrap_or(i64::from(midpoint)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::velocity_curve(&mut notes, midpoint)?;
                }
                PatternTransformKind::RepetitionVelocity { amount_milli } => {
                    let amount_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(amount_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::repetition_velocity(&mut notes, amount_milli)?;
                }
                PatternTransformKind::SeededThin {
                    probability_milli,
                    seed_offset,
                } => {
                    let probability_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(probability_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    notes.retain(|note| {
                        derive_seed(
                            project_seed,
                            &[
                                b"pattern-transform-thin",
                                &graph.track_id.0.to_le_bytes(),
                                &graph.pattern_id.0.to_le_bytes(),
                                &node.id.0.to_le_bytes(),
                                &cycle.to_le_bytes(),
                                &note.id.0.to_le_bytes(),
                                &seed_offset.to_le_bytes(),
                            ],
                        ) % 1_000
                            < u64::from(probability_milli)
                    });
                }
                PatternTransformKind::PhraseDensity {
                    probability_milli,
                    phrase_cycles,
                    seed_offset,
                } => {
                    let probability_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(probability_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let phrase_cycles = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(phrase_cycles)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    if probability_milli > 1_000 || phrase_cycles == 0 {
                        return Err(EngineError::TransformParameterOutOfRange);
                    }
                    let phrase_index = cycle.div_euclid(i64::from(phrase_cycles));
                    notes.retain(|note| {
                        derive_seed(
                            project_seed,
                            &[
                                b"pattern-transform-phrase-density",
                                &graph.track_id.0.to_le_bytes(),
                                &graph.pattern_id.0.to_le_bytes(),
                                &node.id.0.to_le_bytes(),
                                &phrase_index.to_le_bytes(),
                                &note.id.0.to_le_bytes(),
                                &seed_offset.to_le_bytes(),
                            ],
                        ) % 1_000
                            < u64::from(probability_milli)
                    });
                }
                PatternTransformKind::InvertPitch { axis } => {
                    let axis = u8::try_from(resolved_parameter.unwrap_or(i64::from(axis)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    for note in &mut notes {
                        let pitch = i16::from(axis) * 2 - i16::from(note.pitch);
                        note.pitch = u8::try_from(pitch)
                            .map_err(|_| EngineError::TransformPitchOutOfRange)?;
                    }
                }
                PatternTransformKind::OctaveDisplace { octaves } => {
                    let octaves = i8::try_from(resolved_parameter.unwrap_or(i64::from(octaves)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::octave_displace(&mut notes, octaves)?;
                }
                PatternTransformKind::PedalTone { pitch } => {
                    let pitch = u8::try_from(resolved_parameter.unwrap_or(i64::from(pitch)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::pedal_tone(&mut notes, pitch)?;
                }
                PatternTransformKind::PitchClassMask {
                    root,
                    pitch_class_mask,
                } => {
                    let root = u8::try_from(resolved_parameter.unwrap_or(i64::from(root)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let pitch_class_mask = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(pitch_class_mask)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    catalog::pitch_class_mask(&mut notes, root, pitch_class_mask)?;
                }
                PatternTransformKind::ScaleQuantize {
                    root,
                    pitch_class_mask,
                } => {
                    let root = u8::try_from(resolved_parameter.unwrap_or(i64::from(root)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let pitch_class_mask = u16::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(pitch_class_mask)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    if root > 11 || pitch_class_mask == 0 || pitch_class_mask & !0x0fff != 0 {
                        return Err(EngineError::TransformParameterOutOfRange);
                    }
                    for note in &mut notes {
                        note.pitch = quantize_pitch_to_mask(note.pitch, root, pitch_class_mask);
                    }
                }
                PatternTransformKind::ApplyReusable { graph_id } => {
                    if depth >= 8 {
                        return Err(EngineError::ReusableTransformDepthExceeded);
                    }
                    let reusable = reusable_graphs
                        .iter()
                        .find(|reusable| reusable.id == graph_id)
                        .ok_or(EngineError::MissingReusableGraph)?;
                    let nested_pattern = Pattern {
                        id: pattern.id,
                        name: pattern.name.clone(),
                        length: pattern.length,
                        seed: pattern.seed,
                        events: notes.iter().cloned().map(Event::Note).collect(),
                    };
                    let nested_graph = PatternTransformGraph {
                        track_id: graph.track_id,
                        pattern_id: graph.pattern_id,
                        nodes: reusable.nodes.clone(),
                    };
                    let nested = evaluate_pattern_transforms_internal(
                        project_seed,
                        &nested_pattern,
                        Some(&nested_graph),
                        reusable_graphs,
                        cycle,
                        depth + 1,
                    )?;
                    let previous_explanations = explanations.clone();
                    let mut composed = BTreeMap::new();
                    for explanation in &nested.explanations {
                        let working = compose_reusable_explanation(
                            node.id.0,
                            explanation,
                            &previous_explanations,
                        );
                        composed.insert(EventId(explanation.event_id), working);
                    }
                    for explanation in &nested.removed_explanations {
                        let working = compose_reusable_explanation(
                            node.id.0,
                            explanation,
                            &previous_explanations,
                        );
                        removed_explanations.push(EventExplanation {
                            event_id: explanation.event_id,
                            source_event_id: working.source_event_id,
                            steps: working.steps,
                        });
                    }
                    notes = nested.notes;
                    explanations = composed;
                    lineage_already_updated = true;
                }
                PatternTransformKind::RegisterFold { low, high } => {
                    let low = u8::try_from(resolved_parameter.unwrap_or(i64::from(low)))
                        .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let high =
                        u8::try_from(resolved_secondary_parameter.unwrap_or(i64::from(high)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    if low > high {
                        return Err(EngineError::TransformParameterOutOfRange);
                    }
                    for note in &mut notes {
                        let mut pitch = i16::from(note.pitch);
                        while pitch < i16::from(low) {
                            pitch += 12;
                        }
                        while pitch > i16::from(high) {
                            pitch -= 12;
                        }
                        if pitch < i16::from(low) || pitch > i16::from(high) {
                            return Err(EngineError::TransformPitchOutOfRange);
                        }
                        note.pitch = u8::try_from(pitch)
                            .map_err(|_| EngineError::TransformPitchOutOfRange)?;
                    }
                }
                PatternTransformKind::IntervalRemap {
                    source_semitones,
                    target_semitones,
                } => {
                    let source_semitones =
                        u8::try_from(resolved_parameter.unwrap_or(i64::from(source_semitones)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    let target_semitones = u8::try_from(
                        resolved_secondary_parameter.unwrap_or(i64::from(target_semitones)),
                    )
                    .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::interval_remap(&mut notes, source_semitones, target_semitones)?;
                }
                PatternTransformKind::Legato { overlap_milli } => {
                    let overlap_milli =
                        u16::try_from(resolved_parameter.unwrap_or(i64::from(overlap_milli)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    musical::legato(&mut notes, overlap_milli)?;
                }
                PatternTransformKind::LimitLeap { maximum_semitones } => {
                    let maximum_semitones =
                        u8::try_from(resolved_parameter.unwrap_or(i64::from(maximum_semitones)))
                            .map_err(|_| EngineError::TransformParameterOutOfRange)?;
                    if maximum_semitones == 0 {
                        return Err(EngineError::TransformParameterOutOfRange);
                    }
                    notes.sort_by_key(|note| (note.start, note.id));
                    let mut previous_pitch = None;
                    for note in &mut notes {
                        if let Some(previous) = previous_pitch {
                            let original = note.pitch;
                            let pitch_class = original % 12;
                            let candidate = (0_u8..=127)
                                .filter(|candidate| candidate % 12 == pitch_class)
                                .min_by_key(|candidate| {
                                    (
                                        candidate.abs_diff(previous),
                                        candidate.abs_diff(original),
                                        *candidate,
                                    )
                                })
                                .expect("every MIDI pitch class has an in-range candidate");
                            let actual_semitones = candidate.abs_diff(previous);
                            if actual_semitones > maximum_semitones {
                                return Err(EngineError::TransformLeapConstraintUnsatisfied {
                                    previous,
                                    pitch: original,
                                    maximum_semitones,
                                });
                            }
                            note.pitch = candidate;
                        }
                        previous_pitch = Some(note.pitch);
                    }
                }
            }
            for note in &mut notes {
                note.provenance = Provenance::Transformed;
            }
            notes.sort_by_key(|note| (note.start, note.id));
        }

        if condition_matched && !lineage_already_updated {
            let previous = std::mem::take(&mut explanations);
            let copy_limit = derived_copy_limit(&node.kind, resolved_parameter);
            let before_by_id: BTreeMap<_, _> =
                before.iter().map(|event| (event.id, event)).collect();
            let mut derived_parent_ids = BTreeMap::new();
            for parent in &before {
                for copy in 1..copy_limit {
                    derived_parent_ids.insert(
                        derived_transform_event_id(
                            project_seed,
                            graph,
                            node.id.0,
                            parent.id.0,
                            cycle,
                            copy,
                        ),
                        parent.id,
                    );
                }
            }
            if matches!(
                &node.kind,
                PatternTransformKind::Stutter { .. }
                    | PatternTransformKind::Mask { .. }
                    | PatternTransformKind::Fragment { .. }
                    | PatternTransformKind::Crop { .. }
                    | PatternTransformKind::InterlockingComplement { .. }
                    | PatternTransformKind::EuclideanRedistribute { .. }
                    | PatternTransformKind::TieAdjacent { .. }
                    | PatternTransformKind::PitchClassMask { .. }
                    | PatternTransformKind::SeededThin { .. }
                    | PatternTransformKind::PhraseDensity { .. }
            ) {
                let surviving_ids: BTreeSet<_> = notes.iter().map(|note| note.id).collect();
                for removed in before
                    .iter()
                    .filter(|note| !surviving_ids.contains(&note.id))
                {
                    let mut explanation =
                        previous
                            .get(&removed.id)
                            .cloned()
                            .unwrap_or(WorkingExplanation {
                                source_event_id: removed.id.0,
                                steps: Vec::new(),
                            });
                    explanation.steps.push(EventTransformStep {
                        node_id: node.id.0,
                        kind: transform_kind_name(&node.kind),
                        resolved_parameter,
                        resolved_secondary_parameter,
                        input_event_id: removed.id.0,
                        output_event_id: removed.id.0,
                        changes: vec!["removed"],
                    });
                    removed_explanations.push(EventExplanation {
                        event_id: removed.id.0,
                        source_event_id: explanation.source_event_id,
                        steps: explanation.steps,
                    });
                }
            }
            for after in &notes {
                let parent_id = before_by_id
                    .contains_key(&after.id)
                    .then_some(after.id)
                    .or_else(|| derived_parent_ids.get(&after.id).copied());
                let parent = parent_id.and_then(|id| before_by_id.get(&id).copied());
                let (mut explanation, input_event_id, changes) = if let Some(parent) = parent {
                    (
                        previous
                            .get(&parent.id)
                            .cloned()
                            .unwrap_or(WorkingExplanation {
                                source_event_id: parent.id.0,
                                steps: Vec::new(),
                            }),
                        parent.id.0,
                        event_changes(parent, after),
                    )
                } else {
                    (
                        WorkingExplanation {
                            source_event_id: after.id.0,
                            steps: Vec::new(),
                        },
                        after.id.0,
                        Vec::new(),
                    )
                };
                if !changes.is_empty() {
                    explanation.steps.push(EventTransformStep {
                        node_id: node.id.0,
                        kind: transform_kind_name(&node.kind),
                        resolved_parameter,
                        resolved_secondary_parameter,
                        input_event_id,
                        output_event_id: after.id.0,
                        changes,
                    });
                }
                explanations.insert(after.id, explanation);
            }
        }

        let changed_events = before
            .iter()
            .zip(&notes)
            .filter(|(before, after)| before != after)
            .count()
            + before.len().abs_diff(notes.len());
        traces.push(TransformTrace {
            node_id: node.id.0,
            kind: transform_kind_name(&node.kind),
            enabled: node.enabled,
            condition_matched,
            before_count: before.len(),
            after_count: notes.len(),
            changed_events,
            resolved_parameter,
            resolved_secondary_parameter,
        });
        node_outputs.insert(node.id, (notes.clone(), explanations.clone()));
    }

    let explanations = notes
        .iter()
        .map(|note| {
            let explanation = explanations.remove(&note.id).unwrap_or(WorkingExplanation {
                source_event_id: note.id.0,
                steps: Vec::new(),
            });
            EventExplanation {
                event_id: note.id.0,
                source_event_id: explanation.source_event_id,
                steps: explanation.steps,
            }
        })
        .collect();
    Ok(TransformEvaluation {
        notes,
        traces,
        explanations,
        removed_explanations,
    })
}

pub fn transform_pattern_notes(
    project_seed: u64,
    pattern: &Pattern,
    graph: Option<&PatternTransformGraph>,
    cycle: i64,
) -> Result<Vec<NoteEvent>, EngineError> {
    Ok(evaluate_pattern_transforms(project_seed, pattern, graph, cycle)?.notes)
}

pub fn transform_pattern_notes_with_library(
    project_seed: u64,
    pattern: &Pattern,
    graph: Option<&PatternTransformGraph>,
    reusable_graphs: &[ReusableTransformGraph],
    cycle: i64,
) -> Result<Vec<NoteEvent>, EngineError> {
    Ok(evaluate_pattern_transforms_with_library(
        project_seed,
        pattern,
        graph,
        reusable_graphs,
        cycle,
    )?
    .notes)
}
