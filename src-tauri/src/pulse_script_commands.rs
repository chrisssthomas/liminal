use serde::{Deserialize, Serialize};

use super::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PulseScriptRequest {
    track_id: u64,
    source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct UiPulseScriptCompilation {
    node_count: usize,
    definition_count: usize,
    instruction_count: usize,
    node_kinds: Vec<&'static str>,
}

fn node_kind(kind: &PatternTransformKind) -> &'static str {
    match kind {
        PatternTransformKind::Transpose { .. } => "transpose",
        PatternTransformKind::Reverse => "reverse",
        PatternTransformKind::Rotate { .. } => "rotate",
        PatternTransformKind::Repeat { .. } => "repeat",
        PatternTransformKind::Fragment { .. } => "fragment",
        PatternTransformKind::Ratchet { .. } => "ratchet",
        PatternTransformKind::Swing { .. } => "swing",
        PatternTransformKind::VelocityScale { .. } => "velocity_scale",
        PatternTransformKind::DurationGate { .. } => "duration_gate",
        PatternTransformKind::TimingNudge { .. } => "timing_nudge",
        PatternTransformKind::ScaleQuantize { .. } => "scale_quantize",
        PatternTransformKind::LimitLeap { .. } => "limit_leap",
        PatternTransformKind::RegisterFold { .. } => "register_fold",
        PatternTransformKind::SeededThin { .. } => "seeded_thin",
        PatternTransformKind::GhostDerive { .. } => "ghost_derive",
        _ => "unsupported",
    }
}

fn compilation_summary(compiled: &liminal_script::CompiledPulseScript) -> UiPulseScriptCompilation {
    UiPulseScriptCompilation {
        node_count: compiled.nodes.len(),
        definition_count: compiled.definition_count,
        instruction_count: compiled.instruction_count,
        node_kinds: compiled
            .nodes
            .iter()
            .map(|node| node_kind(&node.kind))
            .collect(),
    }
}

fn compile_candidate(
    project: &Project,
    track_id: TrackId,
    source: &str,
) -> Result<(Project, UiPulseScriptCompilation), String> {
    let pattern_id = transform_commands::active_transform_target(project, track_id)?;
    let first_node_id = transform_commands::next_transform_node_id(project)?;
    let compiled =
        liminal_script::compile(source, first_node_id).map_err(|error| error.to_string())?;
    let summary = compilation_summary(&compiled);
    let mut candidate = project.clone();
    if let Some(graph) = candidate
        .pattern_transforms
        .iter_mut()
        .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
    {
        graph.nodes = compiled.nodes;
    } else {
        candidate.pattern_transforms.push(PatternTransformGraph {
            track_id,
            pattern_id,
            nodes: compiled.nodes,
        });
    }
    candidate.validate().map_err(|error| error.to_string())?;
    Ok((candidate, summary))
}

#[tauri::command]
pub(super) fn compile_pulse_script(
    state: tauri::State<AppState>,
    request: PulseScriptRequest,
) -> Result<UiPulseScriptCompilation, String> {
    let project = state.project.lock().map_err(|error| error.to_string())?;
    compile_candidate(&project, TrackId(request.track_id), &request.source)
        .map(|(_, summary)| summary)
}

#[tauri::command]
pub(super) fn apply_pulse_script(
    state: tauri::State<AppState>,
    request: PulseScriptRequest,
) -> Result<UiProject, String> {
    transform_commands::require_stopped(&state, "applying PulseScript")?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    let (candidate, _) = compile_candidate(&project, TrackId(request.track_id), &request.source)?;
    drop(project);
    commit_project(&state, candidate)?;
    let project = state.project.lock().map_err(|error| error.to_string())?;
    Ok(ui_project(&project))
}

#[cfg(test)]
mod tests {
    use liminal_core::{IntegerParameterPattern, TransformCondition};

    use super::*;

    #[test]
    fn script_compilation_replaces_only_the_selected_graph_transactionally() {
        let project = foundation_project();
        let before = project.clone();
        let source = r#"
            def lift = transpose(semitones=7) |> scale_quantize(root=2, mask=2741);
            seed |> use(name=lift)
                 |> ratchet(count=choose([2, 3], weights=[8, 2], seed=17), gate=700)
                    when cycle % 4 == 3;
        "#;
        let (candidate, summary) = compile_candidate(&project, TrackId(1), source).unwrap();
        assert_eq!(project, before);
        assert_eq!(summary.node_count, 3);
        assert_eq!(summary.definition_count, 1);
        let graph = &candidate.pattern_transforms[0];
        assert!(matches!(
            graph.nodes[2].condition,
            TransformCondition::Every {
                period: 4,
                offset: 3,
            }
        ));
        assert!(matches!(
            &graph.nodes[2].parameter,
            Some(IntegerParameterPattern::WeightedChoice {
                values,
                weights,
                seed_offset: 17,
            }) if values == &[2, 3] && weights == &[8, 2]
        ));
        let projected = ui_project(&candidate);
        assert_eq!(
            projected.pattern_transforms[0].nodes[2].parameter_mode,
            "weighted_choice"
        );
        assert_eq!(
            projected.pattern_transforms[0].nodes[2].parameter_weights,
            vec![8, 2]
        );
    }

    #[test]
    fn invalid_script_preserves_the_source_project_and_reports_location() {
        let project = foundation_project();
        let before = project.clone();
        let error = compile_candidate(&project, TrackId(1), "seed |> ratchet(count=99, gate=700)")
            .unwrap_err();
        assert!(error.contains("PulseScript 1:9"));
        assert_eq!(project, before);
    }
}
