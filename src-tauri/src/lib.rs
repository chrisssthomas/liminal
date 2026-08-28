use liminal_core::{
    ChannelPressureEvent, ControlChangeEvent, ControllerMappingMode, ControllerTarget, Event,
    EventId, EvolutionLane, EvolutionLaneId, EvolutionOperator, EvolutionStatePolicy,
    EvolutionTarget, IntegerParameterPattern, LaunchQuantization, LinkSettings, MidiControlSource,
    MidiRoute, NoteEvent, PROJECT_SCHEMA_VERSION, Pattern, PatternId, PatternTransformGraph,
    PatternTransformKind, PerformanceAction, PerformanceEvent, PitchBendEvent, PolyPressureEvent,
    ProceduralGenerator, ProceduralLane, ProceduralLaneId, ProceduralTransform, ProgramChangeEvent,
    Project, Provenance, ReusableGraphId, ReusableTransformGraph, Scene, SceneId, SceneSlot,
    TensionSettings, TensionWeights, Track, TrackId, TransformCondition, TransformInput,
    TransformNode, TransformNodeId,
};
use liminal_engine::{
    MessageKind, Transport, TransportState, evaluate_pattern_transforms_with_library,
    freeze_pattern_cycle, freeze_performance_take as freeze_take, load_project, render,
    save_project,
};
use liminal_export::{DEFAULT_PPQN, export_project};
use liminal_link::LinkSnapshot;
use liminal_midi::{
    InputEvent, InputMonitor, MANAGED_VIRTUAL_OUTPUT_ID, ManagedVirtualPortStatus,
    MidiClockSnapshot, PanicReport, PlaybackLiveStatus, PlaybackReport, PlaybackSession, PortInfo,
    list_inputs, list_outputs, managed_virtual_port_status, panic_project,
    refresh_managed_virtual_port_status,
};
use liminal_time::MusicalTime;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

mod controller_commands;
mod drum_role_commands;
mod drum_role_ui;
mod evolution_commands;
mod expression_commands;
mod foundation;
mod harmony_commands;
mod import_commands;
mod midi_commands;
mod motif_commands;
mod motif_ui;
mod native_task;
mod note_commands;
mod performance_commands;
mod procedural_commands;
mod project_commands;
mod project_state;
mod pulse_script_commands;
mod recording;
mod relationship_commands;
mod relationship_ui;
mod runtime_state;
mod seed_commands;
mod settings_commands;
mod tension_commands;
mod time_update;
mod transform_commands;
mod transport_commands;
mod tuning_commands;
mod ui;
mod ui_dto;

use foundation::{foundation_project, route_project_to_managed};
#[cfg(test)]
use procedural_commands::freeze_lane;
#[cfg(test)]
use project_commands::empty_project;
use project_state::{
    apply_link_configuration, commit_project, history_status_value, persist_if_configured,
};
use recording::{RecordingCapture, RecordingReport, apply_recording};
use runtime_state::*;
#[cfg(test)]
use transform_commands::clone_nodes_with_fresh_ids;
use ui::ui_project;
use ui_dto::*;

mod app;

pub use app::run;

#[cfg(test)]
mod tests;
