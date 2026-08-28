use std::collections::BTreeMap;

use super::*;

pub(super) fn require_stopped(state: &AppState, operation: &str) -> Result<(), String> {
    if state
        .playback
        .lock()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        return Err(format!("stop transport before {operation}"));
    }
    Ok(())
}

pub(super) fn active_transform_target(
    project: &Project,
    track_id: TrackId,
) -> Result<PatternId, String> {
    project
        .tracks
        .iter()
        .find(|track| track.id == track_id)
        .map(|track| track.active_pattern)
        .ok_or_else(|| format!("track {} does not exist", track_id.0))
}

pub(super) fn next_transform_node_id(project: &Project) -> Result<u64, String> {
    project
        .pattern_transforms
        .iter()
        .flat_map(|graph| &graph.nodes)
        .chain(
            project
                .reusable_transform_graphs
                .iter()
                .flat_map(|graph| &graph.nodes),
        )
        .map(|node| node.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "transform node ID space exhausted".to_owned())
}

pub(super) fn clone_nodes_with_fresh_ids(
    project: &Project,
    nodes: &[TransformNode],
) -> Result<Vec<TransformNode>, String> {
    let first_id = next_transform_node_id(project)?;
    let mut id_map = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        let id = first_id
            .checked_add(u64::try_from(index).map_err(|_| "too many transform nodes")?)
            .ok_or_else(|| "transform node ID space exhausted".to_owned())?;
        id_map.insert(node.id, TransformNodeId(id));
    }
    nodes
        .iter()
        .map(|node| {
            let mut clone = node.clone();
            clone.id = id_map[&node.id];
            clone.input = match &node.input {
                TransformInput::Previous => TransformInput::Previous,
                TransformInput::Source => TransformInput::Source,
                TransformInput::Node(input) => {
                    TransformInput::Node(*id_map.get(input).ok_or_else(|| {
                        "reusable graph input is outside its source graph".to_owned()
                    })?)
                }
                TransformInput::Merge(inputs) => TransformInput::Merge(
                    inputs
                        .iter()
                        .map(|input| {
                            id_map.get(input).copied().ok_or_else(|| {
                                "reusable merge input is outside its source graph".to_owned()
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            };
            Ok(clone)
        })
        .collect()
}

#[tauri::command]
pub(super) fn save_reusable_transform_graph(
    state: tauri::State<AppState>,
    track_id: u64,
    name: String,
) -> Result<UiProject, String> {
    require_stopped(&state, "saving a reusable graph")?;
    if name.trim().is_empty() {
        return Err("reusable graph name cannot be empty".to_owned());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let track_id = TrackId(track_id);
    let pattern_id = active_transform_target(&candidate, track_id)?;
    let source_nodes = candidate
        .pattern_transforms
        .iter()
        .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
        .map(|graph| graph.nodes.clone())
        .filter(|nodes| !nodes.is_empty())
        .ok_or_else(|| "the selected pattern has no transform graph".to_owned())?;
    let nodes = clone_nodes_with_fresh_ids(&candidate, &source_nodes)?;
    let graph_id = candidate
        .reusable_transform_graphs
        .iter()
        .map(|graph| graph.id.0)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "reusable graph ID space exhausted".to_owned())?;
    candidate
        .reusable_transform_graphs
        .push(ReusableTransformGraph {
            id: ReusableGraphId(graph_id),
            name: name.trim().to_owned(),
            nodes,
        });
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn update_reusable_transform_graph(
    state: tauri::State<AppState>,
    track_id: u64,
    reusable_graph_id: u64,
) -> Result<UiProject, String> {
    require_stopped(&state, "updating a reusable graph")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let track_id = TrackId(track_id);
    let pattern_id = active_transform_target(&candidate, track_id)?;
    let source_nodes = candidate
        .pattern_transforms
        .iter()
        .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
        .map(|graph| graph.nodes.clone())
        .filter(|nodes| !nodes.is_empty())
        .ok_or_else(|| "the selected pattern has no transform graph".to_owned())?;
    let nodes = clone_nodes_with_fresh_ids(&candidate, &source_nodes)?;
    let reusable = candidate
        .reusable_transform_graphs
        .iter_mut()
        .find(|graph| graph.id == ReusableGraphId(reusable_graph_id))
        .ok_or_else(|| format!("reusable graph {reusable_graph_id} does not exist"))?;
    reusable.nodes = nodes;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn append_reusable_transform(
    state: tauri::State<AppState>,
    track_id: u64,
    reusable_graph_id: u64,
) -> Result<UiProject, String> {
    require_stopped(&state, "applying a reusable graph")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let graph_id = ReusableGraphId(reusable_graph_id);
    if !candidate
        .reusable_transform_graphs
        .iter()
        .any(|graph| graph.id == graph_id)
    {
        return Err(format!("reusable graph {reusable_graph_id} does not exist"));
    }
    let node_id = next_transform_node_id(&candidate)?;
    let track_id = TrackId(track_id);
    let pattern_id = active_transform_target(&candidate, track_id)?;
    if let Some(graph) = candidate
        .pattern_transforms
        .iter_mut()
        .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
    {
        graph.nodes.push(TransformNode {
            id: TransformNodeId(node_id),
            enabled: true,
            input: TransformInput::Previous,
            condition: TransformCondition::Always,
            parameter: None,
            secondary_parameter: None,
            kind: PatternTransformKind::ApplyReusable { graph_id },
        });
    } else {
        candidate.pattern_transforms.push(PatternTransformGraph {
            track_id,
            pattern_id,
            nodes: vec![TransformNode {
                id: TransformNodeId(node_id),
                enabled: true,
                input: TransformInput::Previous,
                condition: TransformCondition::Always,
                parameter: None,
                secondary_parameter: None,
                kind: PatternTransformKind::ApplyReusable { graph_id },
            }],
        });
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn add_pattern_transform(
    state: tauri::State<AppState>,
    track_id: u64,
    kind: String,
) -> Result<UiProject, String> {
    require_stopped(&state, "editing transforms")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let track_id = TrackId(track_id);
    let pattern_id = active_transform_target(&candidate, track_id)?;
    let next_id = next_transform_node_id(&candidate)?;

    let kind = match kind.as_str() {
        "transpose" => PatternTransformKind::Transpose { semitones: 7 },
        "rotate" => PatternTransformKind::Rotate {
            offset: MusicalTime::new(1, 4).map_err(|error| error.to_string())?,
        },
        "reverse" => PatternTransformKind::Reverse,
        "mirror_time" => PatternTransformKind::MirrorTime,
        "stretch" => PatternTransformKind::Stretch {
            factor_milli: 1_500,
        },
        "compress" => PatternTransformKind::Compress { factor_milli: 500 },
        "repeat" => PatternTransformKind::Repeat { times: 2 },
        "stutter" => PatternTransformKind::Stutter {
            slices: 4,
            index: 0,
        },
        "mask" => PatternTransformKind::Mask {
            steps: 16,
            step_mask: 0xaaaa,
        },
        "fragment" => PatternTransformKind::Fragment { parts: 2, index: 0 },
        "crop" => PatternTransformKind::Crop { parts: 4, index: 0 },
        "polymetric_remap" => PatternTransformKind::PolymetricRemap {
            source_steps: 15,
            target_steps: 16,
        },
        "event_redistribute" => PatternTransformKind::EventRedistribute,
        "interlocking_complement" => PatternTransformKind::InterlockingComplement {
            steps: 16,
            step_mask: 0xaaaa,
        },
        "euclidean_redistribute" => PatternTransformKind::EuclideanRedistribute {
            pulses: 5,
            steps: 16,
        },
        "euclidean_accent" => PatternTransformKind::EuclideanAccent {
            pulses: 4,
            steps: 16,
        },
        "tuplet_subdivision" => PatternTransformKind::TupletSubdivision {
            notes: 3,
            in_space_of: 2,
        },
        "phrase_boundary_fill" => PatternTransformKind::PhraseBoundaryFill {
            steps: 16,
            count: 4,
        },
        "accent_map" => PatternTransformKind::AccentMap {
            steps: 16,
            step_mask: 0x1111,
        },
        "ghost_derive" => PatternTransformKind::GhostDerive {
            probability_milli: 350,
            velocity_milli: 350,
            seed_offset: next_id,
        },
        "tie_adjacent" => PatternTransformKind::TieAdjacent {
            maximum_gap_milli: 0,
        },
        "release_shape" => PatternTransformKind::ReleaseShape { amount_milli: 500 },
        "velocity_articulation" => PatternTransformKind::VelocityArticulation {
            threshold: 80,
            gate_milli: 500,
        },
        "ratchet" => PatternTransformKind::Ratchet {
            count: 3,
            gate_milli: 800,
        },
        "swing" => PatternTransformKind::Swing {
            steps: 16,
            amount_milli: 600,
        },
        "density_fill" => PatternTransformKind::DensityFill {
            steps: 16,
            probability_milli: 350,
            seed_offset: next_id,
        },
        "duration_gate" => PatternTransformKind::DurationGate { amount_milli: 750 },
        "timing_nudge" => PatternTransformKind::TimingNudge {
            offset_micros: 5_000,
        },
        "flam" => PatternTransformKind::Flam {
            delay_micros: 18_000,
            velocity_milli: 650,
        },
        "velocity_scale" => PatternTransformKind::VelocityScale { amount_milli: 800 },
        "velocity_curve" => PatternTransformKind::VelocityCurve { midpoint: 48 },
        "repetition_velocity" => PatternTransformKind::RepetitionVelocity { amount_milli: 850 },
        "seeded_thin" => PatternTransformKind::SeededThin {
            probability_milli: 750,
            seed_offset: next_id,
        },
        "phrase_density" => PatternTransformKind::PhraseDensity {
            probability_milli: 250,
            phrase_cycles: 8,
            seed_offset: next_id,
        },
        "invert_pitch" => PatternTransformKind::InvertPitch { axis: 60 },
        "octave_displace" => PatternTransformKind::OctaveDisplace { octaves: 1 },
        "pedal_tone" => PatternTransformKind::PedalTone { pitch: 48 },
        "pitch_class_mask" => PatternTransformKind::PitchClassMask {
            root: 0,
            pitch_class_mask: 1_709,
        },
        "scale_quantize" => PatternTransformKind::ScaleQuantize {
            root: 0,
            pitch_class_mask: 1_709,
        },
        "register_fold" => PatternTransformKind::RegisterFold { low: 48, high: 72 },
        "limit_leap" => PatternTransformKind::LimitLeap {
            maximum_semitones: 9,
        },
        "interval_remap" => PatternTransformKind::IntervalRemap {
            source_semitones: 7,
            target_semitones: 5,
        },
        "legato" => PatternTransformKind::Legato { overlap_milli: 100 },
        _ => return Err(format!("unknown pattern transform: {kind}")),
    };
    let graph = if let Some(index) = candidate
        .pattern_transforms
        .iter()
        .position(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
    {
        &mut candidate.pattern_transforms[index]
    } else {
        candidate.pattern_transforms.push(PatternTransformGraph {
            track_id,
            pattern_id,
            nodes: Vec::new(),
        });
        candidate
            .pattern_transforms
            .last_mut()
            .expect("graph was just inserted")
    };
    graph.nodes.push(TransformNode {
        id: TransformNodeId(next_id),
        enabled: true,
        input: TransformInput::Previous,
        parameter: None,
        secondary_parameter: None,
        condition: TransformCondition::Always,
        kind,
    });
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

struct ParameterPatternConfiguration {
    mode: String,
    values: Vec<i64>,
    weights: Vec<u16>,
    minimum: i64,
    maximum: i64,
    cycles: u16,
    looped: bool,
    seed_offset: u64,
    phase: u16,
}

fn configured_parameter_pattern(
    configuration: ParameterPatternConfiguration,
) -> Result<Option<IntegerParameterPattern>, String> {
    let ParameterPatternConfiguration {
        mode,
        values,
        weights,
        minimum,
        maximum,
        cycles,
        looped,
        seed_offset,
        phase,
    } = configuration;
    match mode.as_str() {
        "constant" => Ok(None),
        "sequence" => Ok(Some(IntegerParameterPattern::Sequence { values, looped })),
        "seeded_range" => Ok(Some(IntegerParameterPattern::SeededRange {
            minimum,
            maximum,
            seed_offset,
        })),
        "shuffled_bag" => Ok(Some(IntegerParameterPattern::ShuffledBag {
            values,
            seed_offset,
        })),
        "weighted_choice" => Ok(Some(IntegerParameterPattern::WeightedChoice {
            values,
            weights,
            seed_offset,
        })),
        "linear_ramp" => Ok(Some(IntegerParameterPattern::LinearRamp {
            start: minimum,
            end: maximum,
            cycles,
            looped,
        })),
        "triangle_lfo" => Ok(Some(IntegerParameterPattern::TriangleLfo {
            low: minimum,
            high: maximum,
            period: cycles,
            phase,
        })),
        _ => Err(format!("unknown parameter pattern: {mode}")),
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TransformConfiguration {
    node_id: u64,
    enabled: bool,
    input_mode: String,
    input_node_ids: Vec<u64>,
    amount: i64,
    secondary: i64,
    denominator: u32,
    condition_kind: String,
    condition_amount: u16,
    condition_offset: u16,
    parameter_mode: String,
    parameter_values: Vec<i64>,
    parameter_weights: Vec<u16>,
    parameter_minimum: i64,
    parameter_maximum: i64,
    parameter_cycles: u16,
    parameter_looped: bool,
    parameter_seed_offset: u64,
    parameter_phase: u16,
    secondary_parameter_mode: String,
    secondary_parameter_values: Vec<i64>,
    secondary_parameter_weights: Vec<u16>,
    secondary_parameter_minimum: i64,
    secondary_parameter_maximum: i64,
    secondary_parameter_cycles: u16,
    secondary_parameter_looped: bool,
    secondary_parameter_seed_offset: u64,
    secondary_parameter_phase: u16,
}

#[tauri::command]
pub(super) fn configure_pattern_transform(
    state: tauri::State<AppState>,
    configuration: TransformConfiguration,
) -> Result<UiProject, String> {
    require_stopped(&state, "editing transforms")?;
    let TransformConfiguration {
        node_id,
        enabled,
        input_mode,
        input_node_ids,
        amount,
        secondary,
        denominator,
        condition_kind,
        condition_amount,
        condition_offset,
        parameter_mode,
        parameter_values,
        parameter_weights,
        parameter_minimum,
        parameter_maximum,
        parameter_cycles,
        parameter_looped,
        parameter_seed_offset,
        parameter_phase,
        secondary_parameter_mode,
        secondary_parameter_values,
        secondary_parameter_weights,
        secondary_parameter_minimum,
        secondary_parameter_maximum,
        secondary_parameter_cycles,
        secondary_parameter_looped,
        secondary_parameter_seed_offset,
        secondary_parameter_phase,
    } = configuration;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let node = candidate
        .pattern_transforms
        .iter_mut()
        .flat_map(|graph| &mut graph.nodes)
        .find(|node| node.id == TransformNodeId(node_id))
        .ok_or_else(|| format!("transform node {node_id} does not exist"))?;
    node.enabled = enabled;
    node.input = match input_mode.as_str() {
        "previous" => TransformInput::Previous,
        "source" => TransformInput::Source,
        "node" if input_node_ids.len() == 1 => {
            TransformInput::Node(TransformNodeId(input_node_ids[0]))
        }
        "merge" => TransformInput::Merge(input_node_ids.into_iter().map(TransformNodeId).collect()),
        _ => return Err(format!("invalid transform input: {input_mode}")),
    };
    node.condition = match condition_kind.as_str() {
        "always" => TransformCondition::Always,
        "every" => TransformCondition::Every {
            period: condition_amount,
            offset: condition_offset,
        },
        "probability" => {
            let seed_offset = match node.condition {
                TransformCondition::SeededProbability { seed_offset, .. } => seed_offset,
                _ => node.id.0,
            };
            TransformCondition::SeededProbability {
                probability_milli: condition_amount,
                seed_offset,
            }
        }
        _ => return Err(format!("unknown transform condition: {condition_kind}")),
    };
    node.parameter = configured_parameter_pattern(ParameterPatternConfiguration {
        mode: parameter_mode,
        values: parameter_values,
        weights: parameter_weights,
        minimum: parameter_minimum,
        maximum: parameter_maximum,
        cycles: parameter_cycles,
        looped: parameter_looped,
        seed_offset: parameter_seed_offset,
        phase: parameter_phase,
    })?;
    node.secondary_parameter = configured_parameter_pattern(ParameterPatternConfiguration {
        mode: secondary_parameter_mode,
        values: secondary_parameter_values,
        weights: secondary_parameter_weights,
        minimum: secondary_parameter_minimum,
        maximum: secondary_parameter_maximum,
        cycles: secondary_parameter_cycles,
        looped: secondary_parameter_looped,
        seed_offset: secondary_parameter_seed_offset,
        phase: secondary_parameter_phase,
    })?;
    node.kind = match node.kind {
        PatternTransformKind::Transpose { .. } => PatternTransformKind::Transpose {
            semitones: i8::try_from(amount)
                .map_err(|_| "transpose must be between -128 and 127".to_owned())?,
        },
        PatternTransformKind::Rotate { .. } => PatternTransformKind::Rotate {
            offset: MusicalTime::new(amount, denominator).map_err(|error| error.to_string())?,
        },
        PatternTransformKind::Reverse => PatternTransformKind::Reverse,
        PatternTransformKind::MirrorTime => PatternTransformKind::MirrorTime,
        PatternTransformKind::Stretch { .. } => PatternTransformKind::Stretch {
            factor_milli: u16::try_from(amount)
                .map_err(|_| "stretch factor must be between 1001 and 4000".to_owned())?,
        },
        PatternTransformKind::Compress { .. } => PatternTransformKind::Compress {
            factor_milli: u16::try_from(amount)
                .map_err(|_| "compress factor must be between 1 and 1000".to_owned())?,
        },
        PatternTransformKind::Repeat { .. } => PatternTransformKind::Repeat {
            times: u8::try_from(amount)
                .map_err(|_| "repeat count must be between 1 and 32".to_owned())?,
        },
        PatternTransformKind::Stutter { .. } => PatternTransformKind::Stutter {
            slices: u8::try_from(amount)
                .map_err(|_| "stutter slices must be between 2 and 32".to_owned())?,
            index: u8::try_from(secondary)
                .map_err(|_| "stutter index must be non-negative".to_owned())?,
        },
        PatternTransformKind::Mask { .. } => PatternTransformKind::Mask {
            steps: u8::try_from(amount)
                .map_err(|_| "mask steps must be between 1 and 32".to_owned())?,
            step_mask: u32::try_from(secondary)
                .map_err(|_| "step mask must be a positive 32-bit value".to_owned())?,
        },
        PatternTransformKind::Fragment { .. } => PatternTransformKind::Fragment {
            parts: u8::try_from(amount)
                .map_err(|_| "fragment parts must be between 1 and 64".to_owned())?,
            index: u8::try_from(secondary)
                .map_err(|_| "fragment index must be non-negative".to_owned())?,
        },
        PatternTransformKind::Crop { .. } => PatternTransformKind::Crop {
            parts: u8::try_from(amount)
                .map_err(|_| "crop parts must be between 1 and 64".to_owned())?,
            index: u8::try_from(secondary)
                .map_err(|_| "crop index must be non-negative".to_owned())?,
        },
        PatternTransformKind::PolymetricRemap { .. } => PatternTransformKind::PolymetricRemap {
            source_steps: u8::try_from(amount)
                .map_err(|_| "source steps must be between 1 and 64".to_owned())?,
            target_steps: u8::try_from(secondary)
                .map_err(|_| "target steps must be between 1 and 64".to_owned())?,
        },
        PatternTransformKind::EventRedistribute => PatternTransformKind::EventRedistribute,
        PatternTransformKind::InterlockingComplement { .. } => {
            PatternTransformKind::InterlockingComplement {
                steps: u8::try_from(amount)
                    .map_err(|_| "complement steps must be between 1 and 32".to_owned())?,
                step_mask: u32::try_from(secondary)
                    .map_err(|_| "complement mask must be a positive 32-bit value".to_owned())?,
            }
        }
        PatternTransformKind::EuclideanRedistribute { .. } => {
            PatternTransformKind::EuclideanRedistribute {
                pulses: u8::try_from(amount)
                    .map_err(|_| "Euclidean pulses must be between 1 and 64".to_owned())?,
                steps: u8::try_from(secondary)
                    .map_err(|_| "Euclidean steps must be between 1 and 64".to_owned())?,
            }
        }
        PatternTransformKind::EuclideanAccent { .. } => PatternTransformKind::EuclideanAccent {
            pulses: u8::try_from(amount)
                .map_err(|_| "accent pulses must be between 1 and 64".to_owned())?,
            steps: u8::try_from(secondary)
                .map_err(|_| "accent steps must be between 1 and 64".to_owned())?,
        },
        PatternTransformKind::TupletSubdivision { .. } => PatternTransformKind::TupletSubdivision {
            notes: u8::try_from(amount)
                .map_err(|_| "tuplet notes must be between 2 and 32".to_owned())?,
            in_space_of: u8::try_from(secondary)
                .map_err(|_| "tuplet space must be between 1 and 32".to_owned())?,
        },
        PatternTransformKind::PhraseBoundaryFill { .. } => {
            PatternTransformKind::PhraseBoundaryFill {
                steps: u8::try_from(amount)
                    .map_err(|_| "phrase-fill steps must be between 1 and 64".to_owned())?,
                count: u8::try_from(secondary)
                    .map_err(|_| "phrase-fill count must be between 1 and 64".to_owned())?,
            }
        }
        PatternTransformKind::AccentMap { .. } => PatternTransformKind::AccentMap {
            steps: u8::try_from(amount)
                .map_err(|_| "accent-map steps must be between 1 and 32".to_owned())?,
            step_mask: u32::try_from(secondary)
                .map_err(|_| "accent map must be a positive 32-bit value".to_owned())?,
        },
        PatternTransformKind::GhostDerive { seed_offset, .. } => {
            PatternTransformKind::GhostDerive {
                probability_milli: u16::try_from(amount)
                    .map_err(|_| "ghost probability must be between 0 and 1000".to_owned())?,
                velocity_milli: u16::try_from(secondary)
                    .map_err(|_| "ghost velocity must be between 1 and 1000".to_owned())?,
                seed_offset,
            }
        }
        PatternTransformKind::TieAdjacent { .. } => PatternTransformKind::TieAdjacent {
            maximum_gap_milli: u16::try_from(amount)
                .map_err(|_| "tie gap must be between 0 and 1000".to_owned())?,
        },
        PatternTransformKind::ReleaseShape { .. } => PatternTransformKind::ReleaseShape {
            amount_milli: u16::try_from(amount)
                .map_err(|_| "release shape must be between 0 and 1000".to_owned())?,
        },
        PatternTransformKind::VelocityArticulation { .. } => {
            PatternTransformKind::VelocityArticulation {
                threshold: u8::try_from(amount)
                    .map_err(|_| "velocity threshold must be between 1 and 127".to_owned())?,
                gate_milli: u16::try_from(secondary)
                    .map_err(|_| "articulation gate must be between 1 and 1000".to_owned())?,
            }
        }
        PatternTransformKind::Ratchet { .. } => PatternTransformKind::Ratchet {
            count: u8::try_from(amount)
                .map_err(|_| "ratchet count must be between 1 and 32".to_owned())?,
            gate_milli: u16::try_from(secondary)
                .map_err(|_| "ratchet gate must be between 1 and 1000".to_owned())?,
        },
        PatternTransformKind::Swing { .. } => PatternTransformKind::Swing {
            steps: u8::try_from(amount)
                .map_err(|_| "swing steps must be between 2 and 64".to_owned())?,
            amount_milli: u16::try_from(secondary)
                .map_err(|_| "swing amount must be between 0 and 1000".to_owned())?,
        },
        PatternTransformKind::DensityFill { seed_offset, .. } => {
            PatternTransformKind::DensityFill {
                steps: u8::try_from(amount)
                    .map_err(|_| "density-fill steps must be between 1 and 32".to_owned())?,
                probability_milli: u16::try_from(secondary).map_err(|_| {
                    "density-fill probability must be between 0 and 1000".to_owned()
                })?,
                seed_offset,
            }
        }
        PatternTransformKind::DurationGate { .. } => PatternTransformKind::DurationGate {
            amount_milli: u16::try_from(amount)
                .map_err(|_| "duration gate must be between 1 and 4000".to_owned())?,
        },
        PatternTransformKind::TimingNudge { .. } => PatternTransformKind::TimingNudge {
            offset_micros: i32::try_from(amount)
                .map_err(|_| "timing nudge is outside the i32 range".to_owned())?,
        },
        PatternTransformKind::Flam { .. } => PatternTransformKind::Flam {
            delay_micros: u32::try_from(amount)
                .map_err(|_| "flam delay must be between 1 and 250000 microseconds".to_owned())?,
            velocity_milli: u16::try_from(secondary)
                .map_err(|_| "flam velocity must be between 1 and 1000".to_owned())?,
        },
        PatternTransformKind::VelocityScale { .. } => PatternTransformKind::VelocityScale {
            amount_milli: u16::try_from(amount)
                .map_err(|_| "velocity scale must be between 0 and 4000".to_owned())?,
        },
        PatternTransformKind::VelocityCurve { .. } => PatternTransformKind::VelocityCurve {
            midpoint: u8::try_from(amount)
                .map_err(|_| "velocity midpoint must be between 1 and 126".to_owned())?,
        },
        PatternTransformKind::RepetitionVelocity { .. } => {
            PatternTransformKind::RepetitionVelocity {
                amount_milli: u16::try_from(amount)
                    .map_err(|_| "repetition velocity must be between 1 and 2000".to_owned())?,
            }
        }
        PatternTransformKind::SeededThin { seed_offset, .. } => PatternTransformKind::SeededThin {
            probability_milli: u16::try_from(amount)
                .map_err(|_| "probability must be between 0 and 1000".to_owned())?,
            seed_offset,
        },
        PatternTransformKind::PhraseDensity { seed_offset, .. } => {
            PatternTransformKind::PhraseDensity {
                probability_milli: u16::try_from(amount)
                    .map_err(|_| "probability must be between 0 and 1000".to_owned())?,
                phrase_cycles: u16::try_from(secondary)
                    .map_err(|_| "phrase cycles must be between 1 and 256".to_owned())?,
                seed_offset,
            }
        }
        PatternTransformKind::InvertPitch { .. } => PatternTransformKind::InvertPitch {
            axis: u8::try_from(amount)
                .map_err(|_| "inversion axis must be between 0 and 127".to_owned())?,
        },
        PatternTransformKind::OctaveDisplace { .. } => PatternTransformKind::OctaveDisplace {
            octaves: i8::try_from(amount)
                .map_err(|_| "octave displacement must be between -10 and 10".to_owned())?,
        },
        PatternTransformKind::PedalTone { .. } => PatternTransformKind::PedalTone {
            pitch: u8::try_from(amount)
                .map_err(|_| "pedal tone must be between 0 and 127".to_owned())?,
        },
        PatternTransformKind::PitchClassMask { .. } => PatternTransformKind::PitchClassMask {
            root: u8::try_from(amount)
                .map_err(|_| "pitch-class root must be between 0 and 11".to_owned())?,
            pitch_class_mask: u16::try_from(secondary)
                .map_err(|_| "pitch-class mask must be a 12-bit value".to_owned())?,
        },
        PatternTransformKind::ScaleQuantize { .. } => PatternTransformKind::ScaleQuantize {
            root: u8::try_from(amount)
                .map_err(|_| "scale root must be between 0 and 11".to_owned())?,
            pitch_class_mask: u16::try_from(secondary)
                .map_err(|_| "scale mask must be a 12-bit value".to_owned())?,
        },
        PatternTransformKind::RegisterFold { .. } => PatternTransformKind::RegisterFold {
            low: u8::try_from(amount)
                .map_err(|_| "register low must be between 0 and 127".to_owned())?,
            high: u8::try_from(secondary)
                .map_err(|_| "register high must be between 0 and 127".to_owned())?,
        },
        PatternTransformKind::LimitLeap { .. } => PatternTransformKind::LimitLeap {
            maximum_semitones: u8::try_from(amount)
                .map_err(|_| "maximum leap must be between 1 and 127".to_owned())?,
        },
        PatternTransformKind::IntervalRemap { .. } => PatternTransformKind::IntervalRemap {
            source_semitones: u8::try_from(amount)
                .map_err(|_| "source interval must be between 1 and 127".to_owned())?,
            target_semitones: u8::try_from(secondary)
                .map_err(|_| "target interval must be between 1 and 127".to_owned())?,
        },
        PatternTransformKind::Legato { .. } => PatternTransformKind::Legato {
            overlap_milli: u16::try_from(amount)
                .map_err(|_| "legato overlap must be between 0 and 1000".to_owned())?,
        },
        PatternTransformKind::ApplyReusable { graph_id } => {
            PatternTransformKind::ApplyReusable { graph_id }
        }
    };
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}
#[tauri::command]
pub(super) fn move_pattern_transform(
    state: tauri::State<AppState>,
    node_id: u64,
    direction: i8,
) -> Result<UiProject, String> {
    require_stopped(&state, "reordering transforms")?;
    if ![-1, 1].contains(&direction) {
        return Err("transform move direction must be -1 or 1".into());
    }
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let graph = candidate
        .pattern_transforms
        .iter_mut()
        .find(|graph| {
            graph
                .nodes
                .iter()
                .any(|node| node.id == TransformNodeId(node_id))
        })
        .ok_or_else(|| format!("transform node {node_id} does not exist"))?;
    let index = graph
        .nodes
        .iter()
        .position(|node| node.id == TransformNodeId(node_id))
        .expect("graph was selected by node ID");
    let destination = if direction < 0 {
        index.saturating_sub(1)
    } else {
        (index + 1).min(graph.nodes.len() - 1)
    };
    graph.nodes.swap(index, destination);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn remove_pattern_transform(
    state: tauri::State<AppState>,
    node_id: u64,
) -> Result<UiProject, String> {
    require_stopped(&state, "removing transforms")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let before: usize = candidate
        .pattern_transforms
        .iter()
        .map(|graph| graph.nodes.len())
        .sum();
    for graph in &mut candidate.pattern_transforms {
        graph
            .nodes
            .retain(|node| node.id != TransformNodeId(node_id));
    }
    candidate
        .pattern_transforms
        .retain(|graph| !graph.nodes.is_empty());
    let after: usize = candidate
        .pattern_transforms
        .iter()
        .map(|graph| graph.nodes.len())
        .sum();
    if before == after {
        return Err(format!("transform node {node_id} does not exist"));
    }
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[tauri::command]
pub(super) fn preview_pattern_transforms(
    state: tauri::State<AppState>,
    track_id: u64,
    cycle: i64,
) -> Result<UiTransformPreview, String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let track_id = TrackId(track_id);
    let pattern_id = active_transform_target(&project, track_id)?;
    let pattern = project
        .tracks
        .iter()
        .find(|track| track.id == track_id)
        .and_then(|track| {
            track
                .patterns
                .iter()
                .find(|pattern| pattern.id == pattern_id)
        })
        .ok_or_else(|| "active pattern does not exist".to_owned())?;
    let graph = project
        .pattern_transforms
        .iter()
        .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id);
    let evaluation = evaluate_pattern_transforms_with_library(
        project.root_seed,
        pattern,
        graph,
        &project.reusable_transform_graphs,
        cycle,
    )
    .map_err(|error| error.to_string())?;
    Ok(UiTransformPreview::from(evaluation))
}
#[tauri::command]
pub(super) fn freeze_pattern_transforms(
    state: tauri::State<AppState>,
    track_id: u64,
    cycle: i64,
) -> Result<UiProject, String> {
    require_stopped(&state, "freezing transforms")?;
    let mut candidate = state
        .project
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    freeze_pattern_cycle(&mut candidate, TrackId(track_id), cycle)
        .map_err(|error| error.to_string())?;
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}
