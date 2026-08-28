use std::collections::BTreeSet;

use liminal_time::MusicalTime;
use thiserror::Error;

use crate::model::*;

fn relationship_graph_is_acyclic(relationships: &[CrossTrackRelationship]) -> bool {
    fn visit(
        track: u64,
        edges: &[(u64, u64)],
        visiting: &mut BTreeSet<u64>,
        visited: &mut BTreeSet<u64>,
    ) -> bool {
        if visited.contains(&track) {
            return true;
        }
        if !visiting.insert(track) {
            return false;
        }
        for (_, target) in edges.iter().filter(|(source, _)| *source == track) {
            if !visit(*target, edges, visiting, visited) {
                return false;
            }
        }
        visiting.remove(&track);
        visited.insert(track);
        true
    }

    let edges = relationships
        .iter()
        .filter(|relationship| relationship.enabled)
        .flat_map(|relationship| {
            relationship
                .source_track_ids
                .iter()
                .map(move |source| (source.0, relationship.target_track_id.0))
        })
        .collect::<Vec<_>>();
    let nodes = edges
        .iter()
        .flat_map(|(source, target)| [*source, *target])
        .collect::<BTreeSet<_>>();
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    nodes
        .into_iter()
        .all(|node| visit(node, &edges, &mut visiting, &mut visited))
}

fn relationship_pitches_are_valid(pitches: &[u8]) -> bool {
    pitches.len() <= 128
        && pitches.iter().all(|pitch| *pitch <= 127)
        && pitches.windows(2).all(|pair| pair[0] < pair[1])
}
fn scene_cycle_at(time: MusicalTime, pattern_length: MusicalTime) -> Option<u64> {
    if time < MusicalTime::ZERO || pattern_length <= MusicalTime::ZERO {
        return None;
    }
    let numerator = i128::from(time.numerator()) * i128::from(pattern_length.denominator());
    let denominator = i128::from(time.denominator()) * i128::from(pattern_length.numerator());
    u64::try_from(numerator.div_euclid(denominator)).ok()
}
fn primary_parameter_bounds_valid(kind: &PatternTransformKind, minimum: i64, maximum: i64) -> bool {
    match kind {
        PatternTransformKind::Transpose { .. } => minimum >= -128 && maximum <= 127,
        PatternTransformKind::Rotate { .. } => true,
        PatternTransformKind::Stretch { .. } => minimum >= 1_001 && maximum <= 4_000,
        PatternTransformKind::Compress { .. } => minimum >= 1 && maximum <= 1_000,
        PatternTransformKind::Reverse
        | PatternTransformKind::MirrorTime
        | PatternTransformKind::EventRedistribute
        | PatternTransformKind::ApplyReusable { .. } => false,
        PatternTransformKind::Repeat { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::Stutter { .. } => minimum >= 2 && maximum <= 32,
        PatternTransformKind::Mask { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::Fragment { .. } | PatternTransformKind::Crop { .. } => {
            minimum >= 1 && maximum <= 64
        }
        PatternTransformKind::PolymetricRemap { .. } => minimum >= 1 && maximum <= 64,
        PatternTransformKind::InterlockingComplement { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::EuclideanRedistribute { .. }
        | PatternTransformKind::EuclideanAccent { .. } => minimum >= 1 && maximum <= 64,
        PatternTransformKind::TupletSubdivision { .. } => minimum >= 2 && maximum <= 32,
        PatternTransformKind::PhraseBoundaryFill { .. } => minimum >= 1 && maximum <= 64,
        PatternTransformKind::AccentMap { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::GhostDerive { .. }
        | PatternTransformKind::TieAdjacent { .. }
        | PatternTransformKind::ReleaseShape { .. } => minimum >= 0 && maximum <= 1_000,
        PatternTransformKind::VelocityArticulation { .. } => minimum >= 1 && maximum <= 127,
        PatternTransformKind::Ratchet { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::Swing { .. } => minimum >= 2 && maximum <= 64,
        PatternTransformKind::DensityFill { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::DurationGate { .. } => minimum >= 1 && maximum <= 4_000,
        PatternTransformKind::TimingNudge { .. } => {
            minimum >= i64::from(i32::MIN) && maximum <= i64::from(i32::MAX)
        }
        PatternTransformKind::Flam { .. } => minimum >= 1 && maximum <= 250_000,
        PatternTransformKind::VelocityScale { .. } => minimum >= 0 && maximum <= 4_000,
        PatternTransformKind::VelocityCurve { .. } => minimum >= 1 && maximum <= 126,
        PatternTransformKind::RepetitionVelocity { .. } => minimum >= 1 && maximum <= 2_000,
        PatternTransformKind::SeededThin { .. } | PatternTransformKind::PhraseDensity { .. } => {
            minimum >= 0 && maximum <= 1_000
        }
        PatternTransformKind::InvertPitch { .. } => minimum >= 0 && maximum <= 127,
        PatternTransformKind::OctaveDisplace { .. } => minimum >= -10 && maximum <= 10,
        PatternTransformKind::PedalTone { .. } => minimum >= 0 && maximum <= 127,
        PatternTransformKind::PitchClassMask { .. }
        | PatternTransformKind::ScaleQuantize { .. } => minimum >= 0 && maximum <= 11,
        PatternTransformKind::RegisterFold { .. } => minimum >= 0 && maximum <= 127,
        PatternTransformKind::LimitLeap { .. } | PatternTransformKind::IntervalRemap { .. } => {
            minimum >= 1 && maximum <= 127
        }
        PatternTransformKind::Legato { .. } => minimum >= 0 && maximum <= 1_000,
    }
}

fn secondary_parameter_bounds_valid(
    kind: &PatternTransformKind,
    minimum: i64,
    maximum: i64,
) -> bool {
    match kind {
        PatternTransformKind::Stutter { .. } => minimum >= 0 && maximum <= 31,
        PatternTransformKind::Mask { .. } => minimum >= 1 && maximum <= i64::from(u32::MAX),
        PatternTransformKind::Fragment { .. } | PatternTransformKind::Crop { .. } => {
            minimum >= 0 && maximum <= 63
        }
        PatternTransformKind::PolymetricRemap { .. } => minimum >= 1 && maximum <= 64,
        PatternTransformKind::InterlockingComplement { .. } => {
            minimum >= 1 && maximum <= i64::from(u32::MAX)
        }
        PatternTransformKind::EuclideanRedistribute { .. }
        | PatternTransformKind::EuclideanAccent { .. } => minimum >= 1 && maximum <= 64,
        PatternTransformKind::TupletSubdivision { .. } => minimum >= 1 && maximum <= 32,
        PatternTransformKind::PhraseBoundaryFill { .. } => minimum >= 1 && maximum <= 64,
        PatternTransformKind::AccentMap { .. } => minimum >= 1 && maximum <= i64::from(u32::MAX),
        PatternTransformKind::GhostDerive { .. }
        | PatternTransformKind::VelocityArticulation { .. } => minimum >= 1 && maximum <= 1_000,
        PatternTransformKind::Ratchet { .. } | PatternTransformKind::Flam { .. } => {
            minimum >= 1 && maximum <= 1_000
        }
        PatternTransformKind::PitchClassMask { .. }
        | PatternTransformKind::ScaleQuantize { .. } => minimum >= 1 && maximum <= 0x0fff,
        PatternTransformKind::RegisterFold { .. } => minimum >= 0 && maximum <= 127,
        PatternTransformKind::PhraseDensity { .. } => minimum >= 1 && maximum <= 256,
        PatternTransformKind::Swing { .. } | PatternTransformKind::DensityFill { .. } => {
            minimum >= 0 && maximum <= 1_000
        }
        PatternTransformKind::IntervalRemap { .. } => minimum >= 1 && maximum <= 127,
        _ => false,
    }
}

fn primary_parameter_bounds(node: &TransformNode) -> Option<(i64, i64)> {
    node.parameter
        .as_ref()
        .and_then(IntegerParameterPattern::bounds)
        .or_else(|| {
            let value = match node.kind {
                PatternTransformKind::Transpose { semitones } => i64::from(semitones),
                PatternTransformKind::Rotate { offset } => offset.numerator(),
                PatternTransformKind::Stretch { factor_milli }
                | PatternTransformKind::Compress { factor_milli } => i64::from(factor_milli),
                PatternTransformKind::Repeat { times } => i64::from(times),
                PatternTransformKind::Stutter { slices, .. } => i64::from(slices),
                PatternTransformKind::Mask { steps, .. } => i64::from(steps),
                PatternTransformKind::Fragment { parts, .. }
                | PatternTransformKind::Crop { parts, .. } => i64::from(parts),
                PatternTransformKind::PolymetricRemap { source_steps, .. } => {
                    i64::from(source_steps)
                }
                PatternTransformKind::InterlockingComplement { steps, .. } => i64::from(steps),
                PatternTransformKind::EuclideanRedistribute { pulses, .. }
                | PatternTransformKind::EuclideanAccent { pulses, .. } => i64::from(pulses),
                PatternTransformKind::TupletSubdivision { notes, .. } => i64::from(notes),
                PatternTransformKind::PhraseBoundaryFill { steps, .. }
                | PatternTransformKind::AccentMap { steps, .. } => i64::from(steps),
                PatternTransformKind::GhostDerive {
                    probability_milli, ..
                } => i64::from(probability_milli),
                PatternTransformKind::TieAdjacent { maximum_gap_milli } => {
                    i64::from(maximum_gap_milli)
                }
                PatternTransformKind::ReleaseShape { amount_milli } => i64::from(amount_milli),
                PatternTransformKind::VelocityArticulation { threshold, .. } => {
                    i64::from(threshold)
                }
                PatternTransformKind::Ratchet { count, .. } => i64::from(count),
                PatternTransformKind::Swing { steps, .. }
                | PatternTransformKind::DensityFill { steps, .. } => i64::from(steps),
                PatternTransformKind::DurationGate { amount_milli } => i64::from(amount_milli),
                PatternTransformKind::TimingNudge { offset_micros } => i64::from(offset_micros),
                PatternTransformKind::Flam { delay_micros, .. } => i64::from(delay_micros),
                PatternTransformKind::VelocityScale { amount_milli }
                | PatternTransformKind::RepetitionVelocity { amount_milli } => {
                    i64::from(amount_milli)
                }
                PatternTransformKind::SeededThin {
                    probability_milli, ..
                }
                | PatternTransformKind::PhraseDensity {
                    probability_milli, ..
                } => i64::from(probability_milli),
                PatternTransformKind::VelocityCurve { midpoint } => i64::from(midpoint),
                PatternTransformKind::InvertPitch { axis } => i64::from(axis),
                PatternTransformKind::OctaveDisplace { octaves } => i64::from(octaves),
                PatternTransformKind::PedalTone { pitch } => i64::from(pitch),
                PatternTransformKind::PitchClassMask { root, .. }
                | PatternTransformKind::ScaleQuantize { root, .. } => i64::from(root),
                PatternTransformKind::RegisterFold { low, .. } => i64::from(low),
                PatternTransformKind::LimitLeap { maximum_semitones } => {
                    i64::from(maximum_semitones)
                }
                PatternTransformKind::IntervalRemap {
                    source_semitones, ..
                } => i64::from(source_semitones),
                PatternTransformKind::Legato { overlap_milli } => i64::from(overlap_milli),
                PatternTransformKind::Reverse
                | PatternTransformKind::MirrorTime
                | PatternTransformKind::EventRedistribute
                | PatternTransformKind::ApplyReusable { .. } => return None,
            };
            Some((value, value))
        })
}

fn secondary_parameter_bounds(node: &TransformNode) -> Option<(i64, i64)> {
    node.secondary_parameter
        .as_ref()
        .and_then(IntegerParameterPattern::bounds)
        .or_else(|| {
            let value = match node.kind {
                PatternTransformKind::Stutter { index, .. } => i64::from(index),
                PatternTransformKind::Mask { step_mask, .. } => i64::from(step_mask),
                PatternTransformKind::Fragment { index, .. }
                | PatternTransformKind::Crop { index, .. } => i64::from(index),
                PatternTransformKind::PolymetricRemap { target_steps, .. } => {
                    i64::from(target_steps)
                }
                PatternTransformKind::InterlockingComplement { step_mask, .. } => {
                    i64::from(step_mask)
                }
                PatternTransformKind::EuclideanRedistribute { steps, .. }
                | PatternTransformKind::EuclideanAccent { steps, .. } => i64::from(steps),
                PatternTransformKind::TupletSubdivision { in_space_of, .. } => {
                    i64::from(in_space_of)
                }
                PatternTransformKind::PhraseBoundaryFill { count, .. } => i64::from(count),
                PatternTransformKind::AccentMap { step_mask, .. } => i64::from(step_mask),
                PatternTransformKind::GhostDerive { velocity_milli, .. } => {
                    i64::from(velocity_milli)
                }
                PatternTransformKind::VelocityArticulation { gate_milli, .. } => {
                    i64::from(gate_milli)
                }
                PatternTransformKind::Ratchet { gate_milli, .. } => i64::from(gate_milli),
                PatternTransformKind::Flam { velocity_milli, .. } => i64::from(velocity_milli),
                PatternTransformKind::PitchClassMask {
                    pitch_class_mask, ..
                }
                | PatternTransformKind::ScaleQuantize {
                    pitch_class_mask, ..
                } => i64::from(pitch_class_mask),
                PatternTransformKind::RegisterFold { high, .. } => i64::from(high),
                PatternTransformKind::PhraseDensity { phrase_cycles, .. } => {
                    i64::from(phrase_cycles)
                }
                PatternTransformKind::Swing { amount_milli, .. } => i64::from(amount_milli),
                PatternTransformKind::DensityFill {
                    probability_milli, ..
                } => i64::from(probability_milli),
                PatternTransformKind::IntervalRemap {
                    target_semitones, ..
                } => i64::from(target_semitones),
                _ => return None,
            };
            Some((value, value))
        })
}

fn transform_node_definition_valid(node: &TransformNode) -> bool {
    if let Some(parameter) = &node.parameter {
        let Some((minimum, maximum)) = parameter.bounds() else {
            return false;
        };
        if !parameter.structurally_valid()
            || !primary_parameter_bounds_valid(&node.kind, minimum, maximum)
        {
            return false;
        }
    }
    if let Some(parameter) = &node.secondary_parameter {
        let Some((minimum, maximum)) = parameter.bounds() else {
            return false;
        };
        if !parameter.structurally_valid()
            || !secondary_parameter_bounds_valid(&node.kind, minimum, maximum)
        {
            return false;
        }
    }
    let compatible_bounds = match node.kind {
        PatternTransformKind::Stutter { .. } => {
            let Some((minimum_slices, _)) = primary_parameter_bounds(node) else {
                return false;
            };
            let Some((_, maximum_index)) = secondary_parameter_bounds(node) else {
                return false;
            };
            maximum_index < minimum_slices
        }
        PatternTransformKind::Mask { .. }
        | PatternTransformKind::InterlockingComplement { .. }
        | PatternTransformKind::AccentMap { .. } => {
            let Some((minimum_steps, _)) = primary_parameter_bounds(node) else {
                return false;
            };
            let Some((_, maximum_mask)) = secondary_parameter_bounds(node) else {
                return false;
            };
            let available_bits = if minimum_steps == 32 {
                i64::from(u32::MAX)
            } else {
                (1_i64 << minimum_steps) - 1
            };
            maximum_mask <= available_bits
        }
        PatternTransformKind::Fragment { .. } | PatternTransformKind::Crop { .. } => {
            let Some((minimum_parts, _)) = primary_parameter_bounds(node) else {
                return false;
            };
            let Some((_, maximum_index)) = secondary_parameter_bounds(node) else {
                return false;
            };
            maximum_index < minimum_parts
        }
        PatternTransformKind::EuclideanRedistribute { .. }
        | PatternTransformKind::EuclideanAccent { .. } => {
            let Some((_, maximum_pulses)) = primary_parameter_bounds(node) else {
                return false;
            };
            let Some((minimum_steps, _)) = secondary_parameter_bounds(node) else {
                return false;
            };
            maximum_pulses <= minimum_steps
        }
        PatternTransformKind::PhraseBoundaryFill { .. } => {
            let Some((minimum_steps, _)) = primary_parameter_bounds(node) else {
                return false;
            };
            let Some((_, maximum_count)) = secondary_parameter_bounds(node) else {
                return false;
            };
            maximum_count <= minimum_steps
        }
        PatternTransformKind::RegisterFold { .. } => {
            let Some((_, maximum_low)) = primary_parameter_bounds(node) else {
                return false;
            };
            let Some((minimum_high, _)) = secondary_parameter_bounds(node) else {
                return false;
            };
            maximum_low <= minimum_high
        }
        _ => true,
    };
    if !compatible_bounds {
        return false;
    }
    match node.condition {
        TransformCondition::Every { period, offset } if period == 0 || offset >= period => {
            return false;
        }
        TransformCondition::SeededProbability {
            probability_milli, ..
        } if probability_milli > 1_000 => return false,
        _ => {}
    }
    match node.kind {
        PatternTransformKind::Stretch { factor_milli } => (1_001..=4_000).contains(&factor_milli),
        PatternTransformKind::Compress { factor_milli } => (1..=1_000).contains(&factor_milli),
        PatternTransformKind::Repeat { times } => times > 0 && times <= 32,
        PatternTransformKind::Stutter { slices, index } => {
            (2..=32).contains(&slices) && index < slices
        }
        PatternTransformKind::Mask { steps, step_mask }
        | PatternTransformKind::InterlockingComplement { steps, step_mask }
        | PatternTransformKind::AccentMap { steps, step_mask } => {
            steps > 0
                && steps <= 32
                && step_mask > 0
                && (steps == 32 || step_mask >> u32::from(steps) == 0)
        }
        PatternTransformKind::Fragment { parts, index }
        | PatternTransformKind::Crop { parts, index } => parts > 0 && parts <= 64 && index < parts,
        PatternTransformKind::PolymetricRemap {
            source_steps,
            target_steps,
        } => (1..=64).contains(&source_steps) && (1..=64).contains(&target_steps),
        PatternTransformKind::EventRedistribute => {
            node.parameter.is_none() && node.secondary_parameter.is_none()
        }
        PatternTransformKind::EuclideanRedistribute { pulses, steps }
        | PatternTransformKind::EuclideanAccent { pulses, steps } => {
            pulses > 0 && steps > 0 && steps <= 64 && pulses <= steps
        }
        PatternTransformKind::TupletSubdivision { notes, in_space_of } => {
            (2..=32).contains(&notes) && (1..=32).contains(&in_space_of)
        }
        PatternTransformKind::PhraseBoundaryFill { steps, count } => {
            steps > 0 && steps <= 64 && count > 0 && count <= steps
        }
        PatternTransformKind::GhostDerive {
            probability_milli,
            velocity_milli,
            ..
        } => probability_milli <= 1_000 && (1..=1_000).contains(&velocity_milli),
        PatternTransformKind::TieAdjacent { maximum_gap_milli } => maximum_gap_milli <= 1_000,
        PatternTransformKind::ReleaseShape { amount_milli } => amount_milli <= 1_000,
        PatternTransformKind::VelocityArticulation {
            threshold,
            gate_milli,
        } => (1..=127).contains(&threshold) && (1..=1_000).contains(&gate_milli),
        PatternTransformKind::Ratchet { count, gate_milli } => {
            count > 0 && count <= 32 && gate_milli > 0 && gate_milli <= 1_000
        }
        PatternTransformKind::Swing {
            steps,
            amount_milli,
        } => (2..=64).contains(&steps) && amount_milli <= 1_000,
        PatternTransformKind::DensityFill {
            steps,
            probability_milli,
            ..
        } => (1..=32).contains(&steps) && probability_milli <= 1_000,
        PatternTransformKind::DurationGate { amount_milli } => {
            amount_milli > 0 && amount_milli <= 4_000
        }
        PatternTransformKind::Flam {
            delay_micros,
            velocity_milli,
        } => (1..=250_000).contains(&delay_micros) && (1..=1_000).contains(&velocity_milli),
        PatternTransformKind::VelocityScale { amount_milli } => amount_milli <= 4_000,
        PatternTransformKind::VelocityCurve { midpoint } => (1..=126).contains(&midpoint),
        PatternTransformKind::RepetitionVelocity { amount_milli } => {
            (1..=2_000).contains(&amount_milli)
        }
        PatternTransformKind::SeededThin {
            probability_milli, ..
        } => probability_milli <= 1_000,
        PatternTransformKind::PhraseDensity {
            probability_milli,
            phrase_cycles,
            ..
        } => probability_milli <= 1_000 && phrase_cycles > 0 && phrase_cycles <= 256,
        PatternTransformKind::InvertPitch { axis } => axis <= 127,
        PatternTransformKind::OctaveDisplace { octaves } => (-10..=10).contains(&octaves),
        PatternTransformKind::PedalTone { pitch } => pitch <= 127,
        PatternTransformKind::PitchClassMask {
            root,
            pitch_class_mask,
        }
        | PatternTransformKind::ScaleQuantize {
            root,
            pitch_class_mask,
        } => root <= 11 && pitch_class_mask != 0 && pitch_class_mask & !0x0FFF == 0,
        PatternTransformKind::RegisterFold { low, high } => low <= high && high <= 127,
        PatternTransformKind::LimitLeap { maximum_semitones } => {
            maximum_semitones > 0 && maximum_semitones <= 127
        }
        PatternTransformKind::IntervalRemap {
            source_semitones,
            target_semitones,
        } => source_semitones > 0 && target_semitones > 0,
        PatternTransformKind::Legato { overlap_milli } => overlap_milli <= 1_000,
        PatternTransformKind::ApplyReusable { .. } => {
            node.parameter.is_none() && node.secondary_parameter.is_none()
        }
        _ => node.secondary_parameter.is_none(),
    }
}
fn reusable_graph_is_acyclic(
    graph_id: ReusableGraphId,
    graphs: &[ReusableTransformGraph],
    stack: &mut BTreeSet<u64>,
    depth: usize,
) -> bool {
    if depth > 8 || !stack.insert(graph_id.0) {
        return false;
    }
    let Some(graph) = graphs.iter().find(|graph| graph.id == graph_id) else {
        stack.remove(&graph_id.0);
        return false;
    };
    let valid = graph.nodes.iter().all(|node| match node.kind {
        PatternTransformKind::ApplyReusable { graph_id } => {
            reusable_graph_is_acyclic(graph_id, graphs, stack, depth + 1)
        }
        _ => true,
    });
    stack.remove(&graph_id.0);
    valid
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("unsupported project schema version {0}")]
    UnsupportedSchema(u32),
    #[error("project or track tuning definition is invalid")]
    InvalidTuning,
    #[error("track tuning output mode or fallback channel is invalid")]
    InvalidTuningOutput,
    #[error("tempo must be finite and positive")]
    InvalidTempo,
    #[error("loop end must be after loop start")]
    InvalidLoop,
    #[error("track IDs must be unique")]
    DuplicateTrackId,
    #[error("scene IDs must be unique")]
    DuplicateSceneId,
    #[error("active scene does not exist")]
    MissingActiveScene,
    #[error("scene slot does not resolve to a track pattern")]
    InvalidSceneSlot,
    #[error("scene cannot contain multiple slots for one track")]
    DuplicateSceneTrack,
    #[error("performance event time cannot be negative")]
    InvalidPerformanceTime,
    #[error("performance scene launch refers to a missing scene")]
    InvalidPerformanceScene,
    #[error("performance origin does not resolve to project state")]
    InvalidPerformanceOrigin,
    #[error("performance origin contains duplicate track or macro entries")]
    DuplicatePerformanceOriginEntry,
    #[error("scene launch quantization must contain at least one bar")]
    InvalidLaunchQuantization,
    #[error("procedural lane IDs must be unique")]
    DuplicateProceduralLaneId,
    #[error("procedural lane does not resolve to a track pattern")]
    InvalidProceduralLaneTarget,
    #[error("procedural generator parameters are invalid")]
    InvalidProceduralGenerator,
    #[error("procedural transform parameters are invalid")]
    InvalidProceduralTransform,
    #[error("evolution lane IDs must be unique")]
    DuplicateEvolutionLaneId,
    #[error("only one evolution lane may target a procedural parameter")]
    DuplicateEvolutionTarget,
    #[error("evolution lane does not resolve to a procedural lane")]
    InvalidEvolutionLaneTarget,
    #[error("evolution lane bounds or operators are invalid")]
    InvalidEvolutionDefinition,
    #[error("harmony lane IDs must be unique")]
    DuplicateHarmonyLaneId,
    #[error("harmony lane does not resolve to a track pattern")]
    InvalidHarmonyLaneTarget,
    #[error("harmony graph, transition, or voice-leading definition is invalid")]
    InvalidHarmonyDefinition,
    #[error("motif lane IDs must be unique")]
    DuplicateMotifLaneId,
    #[error("motif lane does not resolve to a track pattern")]
    InvalidMotifLaneTarget,
    #[error("motif definition, variation, or identity constraint is invalid")]
    InvalidMotifDefinition,
    #[error("drum-role lane IDs must be unique")]
    DuplicateDrumRoleLaneId,
    #[error("drum-role lane does not resolve to a track pattern")]
    InvalidDrumRoleLaneTarget,
    #[error("drum-role profile, rhythm constraints, or output bounds are invalid")]
    InvalidDrumRoleDefinition,
    #[error("cross-track relationship IDs must be unique")]
    DuplicateCrossTrackRelationshipId,
    #[error("cross-track relationship refers to a missing or self-referential track")]
    InvalidCrossTrackRelationshipTarget,
    #[error("cross-track relationship parameters are invalid")]
    InvalidCrossTrackRelationshipDefinition,
    #[error("cross-track relationship dependencies contain a cycle")]
    CrossTrackRelationshipCycle,
    #[error("controller mapping IDs must be unique")]
    DuplicateControllerMappingId,
    #[error("controller mapping source, mode, or range is invalid")]
    InvalidControllerMapping,
    #[error("controller mapping target does not exist")]
    InvalidControllerTarget,
    #[error("pattern transform graph does not resolve to a track pattern")]
    InvalidTransformTarget,
    #[error("only one transform graph may target a track pattern")]
    DuplicateTransformTarget,
    #[error("transform node IDs must be unique")]
    DuplicateTransformNodeId,
    #[error("pattern transform parameters are invalid")]
    InvalidPatternTransform,
    #[error("MIDI Clock destination must be a native output port ID")]
    InvalidClockDestination,
    #[error("external MIDI Clock input must be a native input port ID")]
    InvalidClockInput,
    #[error("external MIDI Clock cannot be enabled with Link or Clock master output")]
    ConflictingClockSources,
    #[error("Ableton Link quantum must be between 1 and 64 beats")]
    InvalidLinkQuantum,
    #[error("tension settings contain an invalid weight, harmony mask, or analysis bound")]
    InvalidTensionSettings,
    #[error("pattern IDs must be unique within a track")]
    DuplicatePatternId,
    #[error("event IDs must be unique across a project")]
    DuplicateEventId,
    #[error("pattern length must be positive")]
    InvalidPatternLength,
    #[error("event start must be inside its pattern")]
    InvalidEventStart,
    #[error("MIDI pitch, velocity and channel must fit MIDI 1.0 ranges")]
    InvalidMidiValue,
    #[error("note duration must be positive")]
    InvalidDuration,
    #[error("active pattern does not exist")]
    MissingActivePattern,
}

impl Project {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.schema_version != PROJECT_SCHEMA_VERSION {
            return Err(ValidationError::UnsupportedSchema(self.schema_version));
        }
        if !self.tuning.is_valid() {
            return Err(ValidationError::InvalidTuning);
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 {
            return Err(ValidationError::InvalidTempo);
        }
        if self.loop_end <= self.loop_start {
            return Err(ValidationError::InvalidLoop);
        }

        if self
            .midi_clock_destination
            .as_ref()
            .is_some_and(|destination| !destination.starts_with("output:"))
        {
            return Err(ValidationError::InvalidClockDestination);
        }
        if self.midi_clock_slave.enabled {
            if self
                .midi_clock_slave
                .input_port
                .as_ref()
                .is_none_or(|port| !port.starts_with("input:"))
            {
                return Err(ValidationError::InvalidClockInput);
            }
            if self.link.enabled || self.send_midi_clock {
                return Err(ValidationError::ConflictingClockSources);
            }
        }
        if self.link.quantum == 0 || self.link.quantum > 64 {
            return Err(ValidationError::InvalidLinkQuantum);
        }
        let tension_weights = [
            self.tension.weights.density,
            self.tension.weights.syncopation,
            self.tension.weights.average_velocity,
            self.tension.weights.register,
            self.tension.weights.dissonance,
            self.tension.weights.chromatic_alteration,
            self.tension.weights.interval_size,
            self.tension.weights.event_rate_acceleration,
            self.tension.weights.phrase_instability,
            self.tension.weights.controller_intensity,
        ];
        if self.tension.harmony_root > 11
            || self.tension.harmony_pitch_class_mask == 0
            || self.tension.harmony_pitch_class_mask > 0x0fff
            || !(1..=256).contains(&self.tension.density_reference)
            || !(1..=256).contains(&self.tension.phrase_cycles)
            || tension_weights.iter().any(|weight| *weight > 1_000)
            || tension_weights.iter().all(|weight| *weight == 0)
        {
            return Err(ValidationError::InvalidTensionSettings);
        }

        let mut track_ids = BTreeSet::new();
        let mut event_ids = BTreeSet::new();
        for track in &self.tracks {
            if track
                .tuning_override
                .as_ref()
                .is_some_and(|tuning| !tuning.is_valid())
            {
                return Err(ValidationError::InvalidTuning);
            }
            if !track.route.tuning_output.is_valid()
                || track
                    .route
                    .channel_override
                    .is_some_and(|channel| channel > 15)
            {
                return Err(ValidationError::InvalidTuningOutput);
            }
            if !track_ids.insert(track.id.0) {
                return Err(ValidationError::DuplicateTrackId);
            }
            if !track
                .patterns
                .iter()
                .any(|pattern| pattern.id == track.active_pattern)
            {
                return Err(ValidationError::MissingActivePattern);
            }

            let mut pattern_ids = BTreeSet::new();
            for pattern in &track.patterns {
                if !pattern_ids.insert(pattern.id.0) {
                    return Err(ValidationError::DuplicatePatternId);
                }
                if pattern.length <= MusicalTime::ZERO {
                    return Err(ValidationError::InvalidPatternLength);
                }
                for event in &pattern.events {
                    if !event_ids.insert(event.id().0) {
                        return Err(ValidationError::DuplicateEventId);
                    }
                    if event.start() < MusicalTime::ZERO || event.start() >= pattern.length {
                        return Err(ValidationError::InvalidEventStart);
                    }
                    match event {
                        Event::Note(note) => {
                            if note.pitch > 127
                                || note.velocity > 127
                                || note.release_velocity.is_some_and(|value| value > 127)
                                || note.channel > 15
                            {
                                return Err(ValidationError::InvalidMidiValue);
                            }
                            if note.duration <= MusicalTime::ZERO {
                                return Err(ValidationError::InvalidDuration);
                            }
                        }
                        Event::ControlChange(control) => {
                            if control.controller > 127
                                || control.value > 127
                                || control.channel > 15
                            {
                                return Err(ValidationError::InvalidMidiValue);
                            }
                        }
                        Event::PitchBend(bend) => {
                            if bend.value > 16_383 || bend.channel > 15 {
                                return Err(ValidationError::InvalidMidiValue);
                            }
                        }
                        Event::ChannelPressure(pressure) => {
                            if pressure.pressure > 127 || pressure.channel > 15 {
                                return Err(ValidationError::InvalidMidiValue);
                            }
                        }
                        Event::PolyPressure(pressure) => {
                            if pressure.pitch > 127
                                || pressure.pressure > 127
                                || pressure.channel > 15
                            {
                                return Err(ValidationError::InvalidMidiValue);
                            }
                        }
                        Event::ProgramChange(program) => {
                            if program.program > 127 || program.channel > 15 {
                                return Err(ValidationError::InvalidMidiValue);
                            }
                        }
                    }
                }
            }
        }

        let mut transform_targets = BTreeSet::new();
        let mut transform_node_ids = BTreeSet::new();
        let mut reusable_graph_ids = BTreeSet::new();
        for graph in &self.reusable_transform_graphs {
            if !reusable_graph_ids.insert(graph.id.0)
                || graph.name.trim().is_empty()
                || graph.nodes.len() > 64
            {
                return Err(ValidationError::InvalidPatternTransform);
            }
        }
        for graph in &self.reusable_transform_graphs {
            let mut available_node_ids = BTreeSet::new();
            for node in &graph.nodes {
                if !transform_node_ids.insert(node.id.0) {
                    return Err(ValidationError::DuplicateTransformNodeId);
                }
                let valid_input = match &node.input {
                    TransformInput::Previous | TransformInput::Source => true,
                    TransformInput::Node(input) => available_node_ids.contains(&input.0),
                    TransformInput::Merge(inputs) => {
                        let unique: BTreeSet<_> = inputs.iter().map(|input| input.0).collect();
                        (2..=8).contains(&inputs.len())
                            && unique.len() == inputs.len()
                            && inputs
                                .iter()
                                .all(|input| available_node_ids.contains(&input.0))
                    }
                };
                if !valid_input
                    || !transform_node_definition_valid(node)
                    || matches!(
                        node.kind,
                        PatternTransformKind::ApplyReusable { graph_id }
                            if !reusable_graph_ids.contains(&graph_id.0)
                    )
                {
                    return Err(ValidationError::InvalidPatternTransform);
                }
                available_node_ids.insert(node.id.0);
            }
            if !reusable_graph_is_acyclic(
                graph.id,
                &self.reusable_transform_graphs,
                &mut BTreeSet::new(),
                0,
            ) {
                return Err(ValidationError::InvalidPatternTransform);
            }
        }
        for graph in &self.pattern_transforms {
            let mut available_node_ids = BTreeSet::new();
            if !transform_targets.insert((graph.track_id.0, graph.pattern_id.0)) {
                return Err(ValidationError::DuplicateTransformTarget);
            }
            let Some(track) = self.tracks.iter().find(|track| track.id == graph.track_id) else {
                return Err(ValidationError::InvalidTransformTarget);
            };
            if !track
                .patterns
                .iter()
                .any(|pattern| pattern.id == graph.pattern_id)
            {
                return Err(ValidationError::InvalidTransformTarget);
            }
            for node in &graph.nodes {
                if !transform_node_ids.insert(node.id.0) {
                    return Err(ValidationError::DuplicateTransformNodeId);
                }
                let valid_input = match &node.input {
                    TransformInput::Previous | TransformInput::Source => true,
                    TransformInput::Node(input) => available_node_ids.contains(&input.0),
                    TransformInput::Merge(inputs) => {
                        let unique: BTreeSet<_> = inputs.iter().map(|input| input.0).collect();
                        (2..=8).contains(&inputs.len())
                            && unique.len() == inputs.len()
                            && inputs
                                .iter()
                                .all(|input| available_node_ids.contains(&input.0))
                    }
                };
                if !valid_input {
                    return Err(ValidationError::InvalidPatternTransform);
                }
                available_node_ids.insert(node.id.0);
                if matches!(
                    node.kind,
                    PatternTransformKind::ApplyReusable { graph_id }
                        if !reusable_graph_ids.contains(&graph_id.0)
                ) {
                    return Err(ValidationError::InvalidPatternTransform);
                }
                if !transform_node_definition_valid(node) {
                    return Err(ValidationError::InvalidPatternTransform);
                }
            }
        }

        let mut scene_ids = BTreeSet::new();
        for scene in &self.scenes {
            if !scene_ids.insert(scene.id.0) {
                return Err(ValidationError::DuplicateSceneId);
            }
            let mut scene_tracks = BTreeSet::new();
            for slot in &scene.slots {
                if !scene_tracks.insert(slot.track_id.0) {
                    return Err(ValidationError::DuplicateSceneTrack);
                }
                let Some(track) = self.tracks.iter().find(|track| track.id == slot.track_id) else {
                    return Err(ValidationError::InvalidSceneSlot);
                };
                if !track
                    .patterns
                    .iter()
                    .any(|pattern| pattern.id == slot.pattern_id)
                {
                    return Err(ValidationError::InvalidSceneSlot);
                }
            }
        }
        if self
            .active_scene
            .is_some_and(|active| !self.scenes.iter().any(|scene| scene.id == active))
        {
            return Err(ValidationError::MissingActiveScene);
        }
        let mut lane_ids = BTreeSet::new();
        for lane in &self.procedural_lanes {
            if !lane_ids.insert(lane.id.0) {
                return Err(ValidationError::DuplicateProceduralLaneId);
            }
            let Some(track) = self.tracks.iter().find(|track| track.id == lane.track_id) else {
                return Err(ValidationError::InvalidProceduralLaneTarget);
            };
            if !track
                .patterns
                .iter()
                .any(|pattern| pattern.id == lane.pattern_id)
            {
                return Err(ValidationError::InvalidProceduralLaneTarget);
            }
            match lane.generator {
                ProceduralGenerator::Euclidean {
                    pulses,
                    steps,
                    pitch,
                    velocity,
                    channel,
                    gate_milli,
                    ..
                } => {
                    if steps == 0
                        || pulses > steps
                        || pitch > 127
                        || velocity > 127
                        || channel > 15
                        || gate_milli == 0
                        || gate_milli > 1_000
                    {
                        return Err(ValidationError::InvalidProceduralGenerator);
                    }
                }
            }
            for transform in &lane.transforms {
                match *transform {
                    ProceduralTransform::SeededProbability {
                        probability_milli, ..
                    } if probability_milli > 1_000 => {
                        return Err(ValidationError::InvalidProceduralTransform);
                    }
                    ProceduralTransform::RatchetAccumulator {
                        base,
                        every_cycles,
                        maximum,
                        ..
                    } if base == 0 || every_cycles == 0 || maximum < base => {
                        return Err(ValidationError::InvalidProceduralTransform);
                    }
                    _ => {}
                }
            }
        }

        let mut evolution_ids = BTreeSet::new();
        let mut evolution_targets = BTreeSet::new();
        for evolution in &self.evolution_lanes {
            if !evolution_ids.insert(evolution.id.0) {
                return Err(ValidationError::DuplicateEvolutionLaneId);
            }
            if !evolution_targets.insert((evolution.procedural_lane_id.0, evolution.target)) {
                return Err(ValidationError::DuplicateEvolutionTarget);
            }
            let Some(procedural) = self
                .procedural_lanes
                .iter()
                .find(|lane| lane.id == evolution.procedural_lane_id)
            else {
                return Err(ValidationError::InvalidEvolutionLaneTarget);
            };
            let (target_minimum, target_maximum) = match evolution.target {
                EvolutionTarget::PulseCount => match procedural.generator {
                    ProceduralGenerator::Euclidean { steps, .. } => (0, i32::from(steps)),
                },
                EvolutionTarget::ProbabilityMilli => (0, 1_000),
                EvolutionTarget::RatchetCount => (1, 32),
            };
            if evolution.name.trim().is_empty()
                || evolution.minimum < target_minimum
                || evolution.maximum > target_maximum
                || evolution.minimum > evolution.maximum
                || !(evolution.minimum..=evolution.maximum).contains(&evolution.initial_value)
                || !(1..=256).contains(&evolution.history_capacity)
                || evolution.operators.len() > 16
            {
                return Err(ValidationError::InvalidEvolutionDefinition);
            }
            for operator in &evolution.operators {
                let valid = match operator {
                    EvolutionOperator::Accumulate {
                        amount,
                        every_cycles,
                    } => *amount != 0 && *every_cycles > 0,
                    EvolutionOperator::SeededRandomWalk {
                        maximum_step,
                        inertia_milli,
                        home,
                        home_pull_milli,
                        ..
                    } => {
                        *maximum_step > 0
                            && *inertia_milli <= 1_000
                            && *home_pull_milli <= 1_000
                            && (evolution.minimum..=evolution.maximum).contains(home)
                    }
                    EvolutionOperator::SparseRecovery {
                        threshold,
                        consecutive_cycles,
                        recovery_value,
                        recovery_cycles,
                    } => {
                        (evolution.minimum..=evolution.maximum).contains(threshold)
                            && (evolution.minimum..=evolution.maximum).contains(recovery_value)
                            && *consecutive_cycles > 0
                            && *recovery_cycles > 0
                    }
                    EvolutionOperator::WeightedUrn {
                        values,
                        weights,
                        fatigue_milli,
                        recovery_milli,
                        ..
                    } => {
                        (2..=32).contains(&values.len())
                            && values.len() == weights.len()
                            && values.iter().enumerate().all(|(index, value)| {
                                (evolution.minimum..=evolution.maximum).contains(value)
                                    && !values[..index].contains(value)
                            })
                            && weights.iter().all(|weight| *weight > 0)
                            && (1..=1_000).contains(fatigue_milli)
                            && (1..=1_000).contains(recovery_milli)
                    }
                    EvolutionOperator::ApproachTarget {
                        target,
                        amount,
                        every_cycles,
                    }
                    | EvolutionOperator::RetreatFromTarget {
                        target,
                        amount,
                        every_cycles,
                    } => {
                        (evolution.minimum..=evolution.maximum).contains(target)
                            && *amount > 0
                            && *every_cycles > 0
                    }
                    EvolutionOperator::Oscillate {
                        lower,
                        upper,
                        amount,
                        every_cycles,
                    } => {
                        evolution.minimum <= *lower
                            && *lower < *upper
                            && *upper <= evolution.maximum
                            && *amount > 0
                            && i32::from(*amount) <= upper.saturating_sub(*lower)
                            && *every_cycles > 0
                    }
                    EvolutionOperator::RiseThenReset {
                        amount,
                        every_cycles,
                        reset_at,
                        reset_to,
                    } => {
                        *amount > 0
                            && *every_cycles > 0
                            && (evolution.minimum..=evolution.maximum).contains(reset_at)
                            && (evolution.minimum..=evolution.maximum).contains(reset_to)
                            && *reset_to < *reset_at
                    }
                };
                if !valid {
                    return Err(ValidationError::InvalidEvolutionDefinition);
                }
            }
        }
        let mut harmony_lane_ids = BTreeSet::new();
        for lane in &self.harmony_lanes {
            if !harmony_lane_ids.insert(lane.id.0) {
                return Err(ValidationError::DuplicateHarmonyLaneId);
            }
            let Some(track) = self.tracks.iter().find(|track| track.id == lane.track_id) else {
                return Err(ValidationError::InvalidHarmonyLaneTarget);
            };
            if !track
                .patterns
                .iter()
                .any(|pattern| pattern.id == lane.pattern_id)
            {
                return Err(ValidationError::InvalidHarmonyLaneTarget);
            }
            let feedback_valid = match lane.tension_feedback {
                HarmonyTensionFeedback::Disabled => true,
                HarmonyTensionFeedback::Track {
                    source_track_id,
                    influence_milli,
                } => {
                    let source_index = self
                        .tracks
                        .iter()
                        .position(|candidate| candidate.id == source_track_id);
                    let target_index = self
                        .tracks
                        .iter()
                        .position(|candidate| candidate.id == lane.track_id);
                    self.tension.enabled
                        && (1..=1_000).contains(&influence_milli)
                        && source_index.is_some()
                        && source_index
                            .zip(target_index)
                            .is_some_and(|(source, target)| source < target)
                }
            };
            let voice = &lane.voice_leading;
            let spacing_span = u16::from(voice.minimum_spacing)
                .saturating_mul(u16::from(voice.voice_count.saturating_sub(1)));
            let voice_weights = [
                voice.movement_weight,
                voice.leap_penalty,
                voice.common_tone_reward,
                voice.parallel_motion_penalty,
                voice.root_doubling_reward,
                voice.bass_movement_weight,
            ];
            if !feedback_valid
                || lane.name.trim().is_empty()
                || lane.name.len() > 128
                || !(2..=32).contains(&lane.chords.len())
                || !(1..=64).contains(&lane.transitions.len())
                || !(1..=16).contains(&lane.steps_per_cycle)
                || !(1..=32).contains(&lane.recent_history_capacity)
                || lane.recent_history_penalty > 1_000
                || lane.velocity == 0
                || lane.velocity > 127
                || lane.channel > 15
                || !(1..=1_000).contains(&lane.gate_milli)
                || !(1..=8).contains(&voice.voice_count)
                || voice.lowest_note > voice.highest_note
                || u16::from(voice.highest_note.saturating_sub(voice.lowest_note)) < spacing_span
                || voice.minimum_spacing > voice.maximum_spacing
                || voice.maximum_spacing > 36
                || voice.maximum_voice_leap > 36
                || voice_weights.iter().any(|weight| *weight > 1_000)
                || voice.pinned_voices.len() != usize::from(voice.voice_count)
                || voice.pinned_voices.iter().flatten().any(|note| {
                    *note < voice.lowest_note || *note > voice.highest_note || *note > 127
                })
                || !(lane.tension_curve.len() == 1
                    || lane.tension_curve.len() == usize::from(lane.steps_per_cycle))
                || lane.tension_curve.iter().any(|value| *value > 1_000)
            {
                return Err(ValidationError::InvalidHarmonyDefinition);
            }
            let mut chord_ids = BTreeSet::new();
            for chord in &lane.chords {
                if !chord_ids.insert(chord.id.0)
                    || chord.symbol.trim().is_empty()
                    || chord.symbol.len() > 64
                    || chord.root_pitch_class > 11
                    || chord.pitch_class_mask == 0
                    || chord.pitch_class_mask > 0x0fff
                    || chord.pitch_class_mask & (1_u16 << chord.root_pitch_class) == 0
                    || chord
                        .bass_pitch_class
                        .is_some_and(|pitch_class| pitch_class > 11)
                    || chord.tension_milli > 1_000
                {
                    return Err(ValidationError::InvalidHarmonyDefinition);
                }
            }
            if !chord_ids.contains(&lane.initial_chord.0) {
                return Err(ValidationError::InvalidHarmonyDefinition);
            }
            let mut transition_keys = BTreeSet::new();
            for transition in &lane.transitions {
                if !chord_ids.contains(&transition.from.0)
                    || !chord_ids.contains(&transition.to.0)
                    || transition.weight == 0
                    || transition.minimum_tension_milli > transition.maximum_tension_milli
                    || transition.maximum_tension_milli > 1_000
                    || !transition_keys.insert((
                        transition.from.0,
                        transition.to.0,
                        transition.minimum_tension_milli,
                        transition.maximum_tension_milli,
                    ))
                {
                    return Err(ValidationError::InvalidHarmonyDefinition);
                }
            }
            if !matches!(lane.tension_feedback, HarmonyTensionFeedback::Disabled)
                && lane.chords.iter().any(|chord| {
                    (0..=1_000).any(|desired| {
                        !lane.transitions.iter().any(|transition| {
                            transition.from == chord.id
                                && transition.minimum_tension_milli <= desired
                                && desired <= transition.maximum_tension_milli
                        })
                    })
                })
            {
                return Err(ValidationError::InvalidHarmonyDefinition);
            }
            if lane.chords.iter().any(|chord| {
                lane.tension_curve.iter().any(|desired| {
                    !lane.transitions.iter().any(|transition| {
                        transition.from == chord.id
                            && transition.minimum_tension_milli <= *desired
                            && *desired <= transition.maximum_tension_milli
                    })
                })
            }) {
                return Err(ValidationError::InvalidHarmonyDefinition);
            }
        }
        let mut motif_lane_ids = BTreeSet::new();
        for lane in &self.motif_lanes {
            if !motif_lane_ids.insert(lane.id.0) {
                return Err(ValidationError::DuplicateMotifLaneId);
            }
            let Some(track) = self.tracks.iter().find(|track| track.id == lane.track_id) else {
                return Err(ValidationError::InvalidMotifLaneTarget);
            };
            let Some(pattern) = track
                .patterns
                .iter()
                .find(|pattern| pattern.id == lane.pattern_id)
            else {
                return Err(ValidationError::InvalidMotifLaneTarget);
            };
            let attack_count = lane.intervals.len().saturating_add(1);
            if lane.name.trim().is_empty()
                || lane.name.len() > 128
                || !(2..=8).contains(&attack_count)
                || lane.rhythm.len() != attack_count
                || !(lane.durations.len() == 1 || lane.durations.len() == attack_count)
                || lane.accents.len() != attack_count
                || lane.anchor_pitch > 127
                || lane.scale_root > 11
                || lane.scale_pitch_class_mask == 0
                || lane.scale_pitch_class_mask > 0x0fff
                || lane.scale_pitch_class_mask & (1_u16 << lane.scale_root) == 0
                || lane.lowest_note > lane.highest_note
                || lane.anchor_pitch < lane.lowest_note
                || lane.anchor_pitch > lane.highest_note
                || lane.maximum_leap > 36
                || !(1..=32).contains(&lane.variations.len())
                || !(100..=1_000).contains(&lane.minimum_identity_milli)
                || !(1..=32).contains(&lane.recent_history_capacity)
                || lane.recent_history_penalty > 1_000
                || lane.channel > 15
                || lane
                    .intervals
                    .iter()
                    .any(|interval| interval.unsigned_abs() > 24)
                || lane
                    .accents
                    .iter()
                    .any(|velocity| *velocity == 0 || *velocity > 127)
                || lane
                    .durations
                    .iter()
                    .any(|duration| *duration <= MusicalTime::ZERO)
                || lane
                    .rhythm
                    .iter()
                    .any(|start| *start < MusicalTime::ZERO || *start >= pattern.length)
                || lane.rhythm.windows(2).any(|pair| pair[0] >= pair[1])
            {
                return Err(ValidationError::InvalidMotifDefinition);
            }
            let mut variation_ids = BTreeSet::new();
            let mut has_exact_repeat = false;
            for variation in &lane.variations {
                let kind_valid = match variation.kind {
                    MotifVariationKind::ExactRepeat => {
                        has_exact_repeat = true;
                        true
                    }
                    MotifVariationKind::Transpose { semitones } => {
                        semitones != 0 && semitones.unsigned_abs() <= 48
                    }
                    MotifVariationKind::RhythmicDisplacement { offset } => {
                        offset != MusicalTime::ZERO
                            && offset
                                > MusicalTime::ZERO
                                    .checked_sub(pattern.length)
                                    .map_err(|_| ValidationError::InvalidMotifDefinition)?
                            && offset < pattern.length
                    }
                    MotifVariationKind::IntervalScale {
                        numerator,
                        denominator,
                    } => {
                        (1..=8).contains(&numerator)
                            && (1..=8).contains(&denominator)
                            && numerator != denominator
                    }
                    MotifVariationKind::ContourRemap { span_semitones } => {
                        (1..=36).contains(&span_semitones)
                    }
                    MotifVariationKind::Fragment {
                        start_attack,
                        attack_count: count,
                    } => {
                        count > 0
                            && usize::from(start_attack) < attack_count
                            && usize::from(start_attack) + usize::from(count) <= attack_count
                    }
                    MotifVariationKind::Completion {
                        attack_count: count,
                    } => (2..=u8::try_from(attack_count).unwrap_or(0)).contains(&count),
                    MotifVariationKind::Answer { transpose, .. } => transpose.unsigned_abs() <= 36,
                    MotifVariationKind::OrnamentInsertion {
                        every_attacks,
                        interval,
                    } => {
                        (1..=8).contains(&every_attacks)
                            && interval != 0
                            && interval.unsigned_abs() <= 12
                    }
                    MotifVariationKind::CadenceAdjustment { target_pitch_class } => {
                        target_pitch_class <= 11
                            && lane.scale_pitch_class_mask & (1_u16 << target_pitch_class) != 0
                    }
                };
                if !variation_ids.insert(variation.id.0)
                    || variation.name.trim().is_empty()
                    || variation.name.len() > 64
                    || variation.weight == 0
                    || variation.weight > 1_000
                    || !kind_valid
                {
                    return Err(ValidationError::InvalidMotifDefinition);
                }
            }
            if !has_exact_repeat {
                return Err(ValidationError::InvalidMotifDefinition);
            }
        }
        let mut drum_role_lane_ids = BTreeSet::new();
        for lane in &self.drum_role_lanes {
            if !drum_role_lane_ids.insert(lane.id.0) {
                return Err(ValidationError::DuplicateDrumRoleLaneId);
            }
            let Some(track) = self.tracks.iter().find(|track| track.id == lane.track_id) else {
                return Err(ValidationError::InvalidDrumRoleLaneTarget);
            };
            let Some(pattern) = track
                .patterns
                .iter()
                .find(|pattern| pattern.id == lane.pattern_id)
            else {
                return Err(ValidationError::InvalidDrumRoleLaneTarget);
            };
            let maximum_candidates = lane.allowed_subdivisions.iter().copied().max().unwrap_or(0);
            let subdivisions_valid = (1..=8).contains(&lane.allowed_subdivisions.len())
                && lane.allowed_subdivisions.iter().all(|subdivision| {
                    (2..=128).contains(subdivision)
                        && (lane.allow_tuplets || subdivision.is_power_of_two())
                })
                && lane
                    .allowed_subdivisions
                    .windows(2)
                    .all(|pair| pair[0] < pair[1]);
            let mut accent_positions = BTreeSet::new();
            let accents_valid = (1..=64).contains(&lane.metrical_accents.len())
                && lane.metrical_accents.iter().all(|accent| {
                    accent.position >= MusicalTime::ZERO
                        && accent.position < pattern.length
                        && (1..=1_000).contains(&accent.strength_milli)
                        && accent_positions.insert(accent.position)
                });
            if lane.name.trim().is_empty()
                || lane.name.len() > 128
                || lane.pitch > 127
                || lane.channel > 15
                || !subdivisions_valid
                || !accents_valid
                || lane.minimum_onsets == 0
                || lane.minimum_onsets > lane.maximum_onsets
                || lane.maximum_onsets > maximum_candidates
                || lane.desired_density_milli > 1_000
                || lane.syncopation_milli > 1_000
                || lane.regularity_milli > 1_000
                || lane.burstiness_milli > 1_000
                || lane.rest_preference_milli > 1_000
                || !(1..=256).contains(&lane.phrase_cycles)
                || lane.minimum_velocity == 0
                || lane.minimum_velocity > lane.maximum_velocity
                || lane.maximum_velocity > 127
                || lane.duration <= MusicalTime::ZERO
                || lane.duration > pattern.length
                || !(1..=8).contains(&lane.ratchet_maximum)
            {
                return Err(ValidationError::InvalidDrumRoleDefinition);
            }
        }
        let maximum_relationship_time = MusicalTime::new(64, 1)
            .map_err(|_| ValidationError::InvalidCrossTrackRelationshipDefinition)?;
        let minimum_relationship_time = MusicalTime::ZERO
            .checked_sub(maximum_relationship_time)
            .map_err(|_| ValidationError::InvalidCrossTrackRelationshipDefinition)?;
        let mut relationship_ids = BTreeSet::new();
        for relationship in &self.cross_track_relationships {
            if !relationship_ids.insert(relationship.id.0) {
                return Err(ValidationError::DuplicateCrossTrackRelationshipId);
            }
            let mut sources = BTreeSet::new();
            if relationship.name.trim().is_empty()
                || relationship.name.len() > 128
                || !(1..=8).contains(&relationship.source_track_ids.len())
                || !self
                    .tracks
                    .iter()
                    .any(|track| track.id == relationship.target_track_id)
                || relationship.source_track_ids.iter().any(|source| {
                    *source == relationship.target_track_id
                        || !sources.insert(source.0)
                        || !self.tracks.iter().any(|track| track.id == *source)
                })
            {
                return Err(ValidationError::InvalidCrossTrackRelationshipTarget);
            }
            let valid = match &relationship.kind {
                CrossTrackRelationshipKind::AlignAttacks {
                    source_pitches,
                    maximum_distance,
                    probability_milli,
                } => {
                    relationship_pitches_are_valid(source_pitches)
                        && *maximum_distance > MusicalTime::ZERO
                        && *maximum_distance <= maximum_relationship_time
                        && *probability_milli <= 1_000
                }
                CrossTrackRelationshipKind::FillGaps {
                    source_pitches,
                    clearance,
                }
                | CrossTrackRelationshipKind::AvoidAttacks {
                    source_pitches,
                    clearance,
                } => {
                    relationship_pitches_are_valid(source_pitches)
                        && *clearance > MusicalTime::ZERO
                        && *clearance <= maximum_relationship_time
                }
                CrossTrackRelationshipKind::Answer {
                    source_pitches,
                    delay,
                    transpose,
                    probability_milli,
                    maximum_answers,
                    channel,
                } => {
                    relationship_pitches_are_valid(source_pitches)
                        && *delay > MusicalTime::ZERO
                        && *delay <= maximum_relationship_time
                        && transpose.unsigned_abs() <= 48
                        && *probability_milli <= 1_000
                        && (1..=256).contains(maximum_answers)
                        && *channel <= 15
                }
                CrossTrackRelationshipKind::DensityControl {
                    controller,
                    minimum,
                    maximum,
                    reference_attacks,
                    sample_step,
                    channel,
                } => {
                    *controller <= 127
                        && *minimum <= *maximum
                        && *maximum <= 127
                        && (1..=1_024).contains(reference_attacks)
                        && *sample_step > MusicalTime::ZERO
                        && *sample_step <= maximum_relationship_time
                        && *channel <= 15
                }
                CrossTrackRelationshipKind::NearMissGhosts {
                    source_pitches,
                    offset,
                    pitch,
                    velocity,
                    duration,
                    probability_milli,
                    channel,
                } => {
                    relationship_pitches_are_valid(source_pitches)
                        && *offset != MusicalTime::ZERO
                        && *offset > minimum_relationship_time
                        && *offset < maximum_relationship_time
                        && *pitch <= 127
                        && (1..=127).contains(velocity)
                        && *duration > MusicalTime::ZERO
                        && *duration <= maximum_relationship_time
                        && *probability_milli <= 1_000
                        && *channel <= 15
                }
            };
            if !valid {
                return Err(ValidationError::InvalidCrossTrackRelationshipDefinition);
            }
        }
        if !relationship_graph_is_acyclic(&self.cross_track_relationships) {
            return Err(ValidationError::CrossTrackRelationshipCycle);
        }
        if self.controller_mappings.len() > 256 {
            return Err(ValidationError::InvalidControllerMapping);
        }
        let mut controller_mapping_ids = BTreeSet::new();
        for mapping in &self.controller_mappings {
            if !controller_mapping_ids.insert(mapping.id.0) {
                return Err(ValidationError::DuplicateControllerMappingId);
            }
            let source_valid = match mapping.source {
                MidiControlSource::ControlChange {
                    channel,
                    controller,
                } => channel.is_none_or(|channel| channel <= 15) && controller <= 127,
                MidiControlSource::Note { channel, note } => {
                    channel.is_none_or(|channel| channel <= 15) && note <= 127
                }
            };
            if mapping.name.trim().is_empty() || !source_valid {
                return Err(ValidationError::InvalidControllerMapping);
            }
            let target_valid = match (&mapping.target, &mapping.mode) {
                (
                    ControllerTarget::ProceduralProbability { lane_id },
                    ControllerMappingMode::Absolute { minimum, maximum },
                ) => {
                    minimum <= maximum
                        && *maximum <= 1_000
                        && self.procedural_lanes.iter().any(|lane| lane.id == *lane_id)
                }
                (
                    ControllerTarget::SceneLaunch {
                        scene_id,
                        quantization,
                    },
                    ControllerMappingMode::Trigger { threshold },
                ) => {
                    *threshold <= 127
                        && quantization.is_valid()
                        && self.scenes.iter().any(|scene| scene.id == *scene_id)
                }
                (
                    ControllerTarget::TrackMute { track_id },
                    ControllerMappingMode::Toggle { threshold },
                ) => *threshold <= 127 && self.tracks.iter().any(|track| track.id == *track_id),
                _ => false,
            };
            if !target_valid {
                return Err(ValidationError::InvalidControllerTarget);
            }
        }

        if let Some(origin) = &self.performance_origin {
            if origin
                .active_scene
                .is_some_and(|scene_id| !self.scenes.iter().any(|scene| scene.id == scene_id))
            {
                return Err(ValidationError::InvalidPerformanceOrigin);
            }
            let mut origin_tracks = BTreeSet::new();
            for slot in &origin.patterns {
                if !origin_tracks.insert(slot.track_id.0) {
                    return Err(ValidationError::DuplicatePerformanceOriginEntry);
                }
                let Some(track) = self.tracks.iter().find(|track| track.id == slot.track_id) else {
                    return Err(ValidationError::InvalidPerformanceOrigin);
                };
                if !track
                    .patterns
                    .iter()
                    .any(|pattern| pattern.id == slot.pattern_id)
                {
                    return Err(ValidationError::InvalidPerformanceOrigin);
                }
            }
            let mut origin_macros = BTreeSet::new();
            for macro_state in &origin.macros {
                if macro_state.probability_milli > 1_000
                    || !origin_macros.insert(macro_state.lane_id.0)
                    || !self
                        .procedural_lanes
                        .iter()
                        .any(|lane| lane.id == macro_state.lane_id)
                {
                    return Err(ValidationError::InvalidPerformanceOrigin);
                }
            }
            let mut origin_mutes = BTreeSet::new();
            for mute_state in &origin.mutes {
                if !origin_mutes.insert(mute_state.track_id.0)
                    || !self
                        .tracks
                        .iter()
                        .any(|track| track.id == mute_state.track_id)
                {
                    return Err(ValidationError::InvalidPerformanceOrigin);
                }
            }
        }
        for event in &self.performance {
            if event.time < MusicalTime::ZERO {
                return Err(ValidationError::InvalidPerformanceTime);
            }
            match event.action {
                PerformanceAction::SceneLaunch {
                    scene_id,
                    quantization,
                } => {
                    if !self.scenes.iter().any(|scene| scene.id == scene_id) {
                        return Err(ValidationError::InvalidPerformanceScene);
                    }
                    if !quantization.is_valid() {
                        return Err(ValidationError::InvalidLaunchQuantization);
                    }
                }
                PerformanceAction::MacroMovement {
                    lane_id,
                    probability_milli,
                } => {
                    if probability_milli > 1_000
                        || !self.procedural_lanes.iter().any(|lane| lane.id == lane_id)
                    {
                        return Err(ValidationError::InvalidProceduralTransform);
                    }
                }
                PerformanceAction::TrackMute { track_id, .. } => {
                    if !self.tracks.iter().any(|track| track.id == track_id) {
                        return Err(ValidationError::InvalidPerformanceOrigin);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn capture_performance_origin(&self) -> PerformanceOrigin {
        let mut patterns: Vec<_> = self
            .tracks
            .iter()
            .map(|track| SceneSlot {
                track_id: track.id,
                pattern_id: track.active_pattern,
            })
            .collect();
        patterns.sort_by_key(|slot| slot.track_id.0);
        let mut macros: Vec<_> = self
            .procedural_lanes
            .iter()
            .map(|lane| {
                let probability_milli = lane
                    .transforms
                    .iter()
                    .find_map(|transform| match transform {
                        ProceduralTransform::SeededProbability {
                            probability_milli, ..
                        } => Some(*probability_milli),
                        _ => None,
                    })
                    .unwrap_or(1_000);
                PerformanceMacroState {
                    lane_id: lane.id,
                    probability_milli,
                }
            })
            .collect();
        macros.sort_by_key(|state| state.lane_id.0);
        let mut mutes: Vec<_> = self
            .tracks
            .iter()
            .map(|track| PerformanceTrackMuteState {
                track_id: track.id,
                muted: track.muted,
            })
            .collect();
        mutes.sort_by_key(|state| state.track_id.0);
        PerformanceOrigin {
            root_seed: Some(self.root_seed),
            active_scene: self.active_scene,
            patterns,
            macros,
            mutes,
        }
    }

    pub fn restore_performance_origin(&mut self) -> Result<(), ValidationError> {
        let Some(origin) = self.performance_origin.clone() else {
            return Ok(());
        };
        if let Some(root_seed) = origin.root_seed {
            self.root_seed = root_seed;
        }
        for slot in origin.patterns {
            let track = self
                .tracks
                .iter_mut()
                .find(|track| track.id == slot.track_id)
                .ok_or(ValidationError::InvalidPerformanceOrigin)?;
            if !track
                .patterns
                .iter()
                .any(|pattern| pattern.id == slot.pattern_id)
            {
                return Err(ValidationError::InvalidPerformanceOrigin);
            }
            track.active_pattern = slot.pattern_id;
        }
        for mute_state in origin.mutes {
            let track = self
                .tracks
                .iter_mut()
                .find(|track| track.id == mute_state.track_id)
                .ok_or(ValidationError::InvalidPerformanceOrigin)?;
            track.muted = mute_state.muted;
        }
        for macro_state in origin.macros {
            let lane = self
                .procedural_lanes
                .iter_mut()
                .find(|lane| lane.id == macro_state.lane_id)
                .ok_or(ValidationError::InvalidPerformanceOrigin)?;
            if let Some(probability) =
                lane.transforms
                    .iter_mut()
                    .find_map(|transform| match transform {
                        ProceduralTransform::SeededProbability {
                            probability_milli, ..
                        } => Some(probability_milli),
                        _ => None,
                    })
            {
                *probability = macro_state.probability_milli;
            } else {
                lane.transforms
                    .push(ProceduralTransform::SeededProbability {
                        probability_milli: macro_state.probability_milli,
                        seed_offset: 0,
                    });
            }
        }
        self.active_scene = origin.active_scene;
        self.validate()
    }
    pub fn set_probability_macro(
        &mut self,
        lane_id: ProceduralLaneId,
        probability_milli: u16,
    ) -> Result<(), ValidationError> {
        if probability_milli > 1_000 {
            return Err(ValidationError::InvalidProceduralTransform);
        }
        let lane = self
            .procedural_lanes
            .iter_mut()
            .find(|lane| lane.id == lane_id)
            .ok_or(ValidationError::InvalidProceduralLaneTarget)?;
        if let Some(probability) =
            lane.transforms
                .iter_mut()
                .find_map(|transform| match transform {
                    ProceduralTransform::SeededProbability {
                        probability_milli, ..
                    } => Some(probability_milli),
                    _ => None,
                })
        {
            *probability = probability_milli;
        } else {
            lane.transforms
                .push(ProceduralTransform::SeededProbability {
                    probability_milli,
                    seed_offset: 0,
                });
        }
        Ok(())
    }

    pub fn apply_performance_action(
        &mut self,
        action: &PerformanceAction,
    ) -> Result<(), ValidationError> {
        self.apply_performance_action_at(action, MusicalTime::ZERO)
    }

    pub fn apply_performance_action_at(
        &mut self,
        action: &PerformanceAction,
        time: MusicalTime,
    ) -> Result<(), ValidationError> {
        match *action {
            PerformanceAction::SceneLaunch { scene_id, .. } => {
                self.activate_scene_at(scene_id, time)
            }
            PerformanceAction::MacroMovement {
                lane_id,
                probability_milli,
            } => self.set_probability_macro(lane_id, probability_milli),
            PerformanceAction::TrackMute { track_id, muted } => {
                self.set_track_mute(track_id, muted)
            }
        }
    }
    pub fn set_track_mute(
        &mut self,
        track_id: TrackId,
        muted: bool,
    ) -> Result<(), ValidationError> {
        let track = self
            .tracks
            .iter_mut()
            .find(|track| track.id == track_id)
            .ok_or(ValidationError::InvalidControllerTarget)?;
        track.muted = muted;
        Ok(())
    }
    pub fn activate_scene(&mut self, scene_id: SceneId) -> Result<(), ValidationError> {
        self.activate_scene_at(scene_id, MusicalTime::ZERO)
    }

    pub fn activate_scene_at(
        &mut self,
        scene_id: SceneId,
        time: MusicalTime,
    ) -> Result<(), ValidationError> {
        let scene = self
            .scenes
            .iter()
            .find(|scene| scene.id == scene_id)
            .ok_or(ValidationError::MissingActiveScene)?
            .clone();
        for slot in &scene.slots {
            let track = self
                .tracks
                .iter_mut()
                .find(|track| track.id == slot.track_id)
                .ok_or(ValidationError::InvalidSceneSlot)?;
            if !track
                .patterns
                .iter()
                .any(|pattern| pattern.id == slot.pattern_id)
            {
                return Err(ValidationError::InvalidSceneSlot);
            }
            track.active_pattern = slot.pattern_id;
        }
        if scene.evolution_policy == EvolutionStatePolicy::Reset {
            let phase_resets: Vec<_> = self
                .procedural_lanes
                .iter()
                .filter_map(|lane| {
                    let slot = scene.slots.iter().find(|slot| {
                        slot.track_id == lane.track_id && slot.pattern_id == lane.pattern_id
                    })?;
                    let track = self.tracks.iter().find(|track| track.id == slot.track_id)?;
                    let pattern = track
                        .patterns
                        .iter()
                        .find(|pattern| pattern.id == slot.pattern_id)?;
                    scene_cycle_at(time, pattern.length).map(|cycle| (lane.id, cycle))
                })
                .collect();
            for evolution in &mut self.evolution_lanes {
                if let Some((_, cycle)) = phase_resets
                    .iter()
                    .find(|(lane_id, _)| *lane_id == evolution.procedural_lane_id)
                {
                    evolution.phase_offset_cycles = *cycle;
                }
            }
        }
        self.active_scene = Some(scene_id);
        self.validate()
    }
}
