use std::collections::{BTreeMap, BTreeSet};

use liminal_core::{
    ControllerMapping, ControllerMappingId, ControllerMappingMode, ControllerTarget,
    LaunchQuantization, MidiControlSource, ProceduralLaneId, Project, SceneId, TrackId,
    ValidationError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControllerAction {
    SetProbability {
        lane_id: ProceduralLaneId,
        probability_milli: u16,
    },
    LaunchScene {
        scene_id: SceneId,
        quantization: LaunchQuantization,
    },
    ToggleTrackMute {
        track_id: TrackId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedControllerAction {
    SetProbability {
        lane_id: ProceduralLaneId,
        probability_milli: u16,
    },
    LaunchScene {
        scene_id: SceneId,
        quantization: LaunchQuantization,
    },
    SetTrackMute {
        track_id: TrackId,
        muted: bool,
    },
}

#[derive(Debug, Clone, Copy, Default)]
struct MappingState {
    active: bool,
    last_output: Option<u16>,
}

#[derive(Debug, Default)]
pub struct ControllerMapper {
    states: BTreeMap<ControllerMappingId, MappingState>,
}

impl ControllerMapper {
    pub fn process(
        &mut self,
        mappings: &[ControllerMapping],
        bytes: &[u8],
    ) -> Vec<ControllerAction> {
        let Some((source_kind, channel, number, value)) = decode_source_value(bytes) else {
            return Vec::new();
        };
        let live_ids: BTreeSet<_> = mappings.iter().map(|mapping| mapping.id).collect();
        self.states.retain(|id, _| live_ids.contains(id));
        let mut actions = Vec::new();
        for mapping in mappings.iter().filter(|mapping| mapping.enabled) {
            if !source_matches(&mapping.source, source_kind, channel, number) {
                continue;
            }
            let state = self.states.entry(mapping.id).or_default();
            match (&mapping.target, &mapping.mode) {
                (
                    ControllerTarget::ProceduralProbability { lane_id },
                    ControllerMappingMode::Absolute { minimum, maximum },
                ) => {
                    let output = scale_absolute(value, *minimum, *maximum);
                    if state.last_output != Some(output) {
                        state.last_output = Some(output);
                        actions.push(ControllerAction::SetProbability {
                            lane_id: *lane_id,
                            probability_milli: output,
                        });
                    }
                }
                (
                    ControllerTarget::SceneLaunch {
                        scene_id,
                        quantization,
                    },
                    ControllerMappingMode::Trigger { threshold },
                ) => {
                    let active = value >= *threshold;
                    if active && !state.active {
                        actions.push(ControllerAction::LaunchScene {
                            scene_id: *scene_id,
                            quantization: *quantization,
                        });
                    }
                    state.active = active;
                }
                (
                    ControllerTarget::TrackMute { track_id },
                    ControllerMappingMode::Toggle { threshold },
                ) => {
                    let active = value >= *threshold;
                    if active && !state.active {
                        actions.push(ControllerAction::ToggleTrackMute {
                            track_id: *track_id,
                        });
                    }
                    state.active = active;
                }
                _ => {}
            }
        }
        actions
    }
}

pub fn learn_source(bytes: &[u8]) -> Option<MidiControlSource> {
    let status = *bytes.first()?;
    let channel = status & 0x0f;
    match status & 0xf0 {
        0xb0 if bytes.len() >= 3 && bytes[1] <= 127 && bytes[2] <= 127 => {
            Some(MidiControlSource::ControlChange {
                channel: Some(channel),
                controller: bytes[1],
            })
        }
        0x90 if bytes.len() >= 3 && bytes[1] <= 127 && (1..=127).contains(&bytes[2]) => {
            Some(MidiControlSource::Note {
                channel: Some(channel),
                note: bytes[1],
            })
        }
        _ => None,
    }
}

pub fn resolve_controller_action(
    project: &Project,
    action: &ControllerAction,
) -> Result<ResolvedControllerAction, ValidationError> {
    Ok(match *action {
        ControllerAction::SetProbability {
            lane_id,
            probability_milli,
        } => {
            if probability_milli > 1_000
                || !project
                    .procedural_lanes
                    .iter()
                    .any(|lane| lane.id == lane_id)
            {
                return Err(ValidationError::InvalidControllerTarget);
            }
            ResolvedControllerAction::SetProbability {
                lane_id,
                probability_milli,
            }
        }
        ControllerAction::LaunchScene {
            scene_id,
            quantization,
        } => {
            if !quantization.is_valid() || !project.scenes.iter().any(|scene| scene.id == scene_id)
            {
                return Err(ValidationError::InvalidControllerTarget);
            }
            ResolvedControllerAction::LaunchScene {
                scene_id,
                quantization,
            }
        }
        ControllerAction::ToggleTrackMute { track_id } => {
            let muted = project
                .tracks
                .iter()
                .find(|track| track.id == track_id)
                .map(|track| !track.muted)
                .ok_or(ValidationError::InvalidControllerTarget)?;
            ResolvedControllerAction::SetTrackMute { track_id, muted }
        }
    })
}

pub fn apply_resolved_action(
    project: &mut Project,
    action: &ResolvedControllerAction,
) -> Result<(), ValidationError> {
    match *action {
        ResolvedControllerAction::SetProbability {
            lane_id,
            probability_milli,
        } => project.set_probability_macro(lane_id, probability_milli),
        ResolvedControllerAction::LaunchScene { scene_id, .. } => project.activate_scene(scene_id),
        ResolvedControllerAction::SetTrackMute { track_id, muted } => {
            project.set_track_mute(track_id, muted)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceKind {
    ControlChange,
    Note,
}

fn decode_source_value(bytes: &[u8]) -> Option<(SourceKind, u8, u8, u8)> {
    let status = *bytes.first()?;
    let channel = status & 0x0f;
    match status & 0xf0 {
        0xb0 if bytes.len() >= 3 && bytes[1] <= 127 && bytes[2] <= 127 => {
            Some((SourceKind::ControlChange, channel, bytes[1], bytes[2]))
        }
        0x90 if bytes.len() >= 3 && bytes[1] <= 127 && bytes[2] <= 127 => {
            Some((SourceKind::Note, channel, bytes[1], bytes[2]))
        }
        0x80 if bytes.len() >= 3 && bytes[1] <= 127 => {
            Some((SourceKind::Note, channel, bytes[1], 0))
        }
        _ => None,
    }
}

fn source_matches(source: &MidiControlSource, kind: SourceKind, channel: u8, number: u8) -> bool {
    match *source {
        MidiControlSource::ControlChange {
            channel: expected,
            controller,
        } => {
            kind == SourceKind::ControlChange
                && controller == number
                && expected.is_none_or(|expected| expected == channel)
        }
        MidiControlSource::Note {
            channel: expected,
            note,
        } => {
            kind == SourceKind::Note
                && note == number
                && expected.is_none_or(|expected| expected == channel)
        }
    }
}

fn scale_absolute(value: u8, minimum: u16, maximum: u16) -> u16 {
    let span = u32::from(maximum.saturating_sub(minimum));
    let scaled = (span * u32::from(value) + 63) / 127;
    minimum.saturating_add(u16::try_from(scaled).unwrap_or(u16::MAX))
}
