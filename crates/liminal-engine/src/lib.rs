mod analysis;
mod error;
mod event;
mod freeze;
mod harmony;
mod motif;
mod persistence;
mod relationship;
mod render;
mod rhythm;
mod take;
mod time_math;
mod transform;
mod transport;
mod tuning;

pub use analysis::{TensionAnalysisError, analyze_track_tension};
pub use error::EngineError;
pub use event::{MessageKind, RenderedEvent};
pub use freeze::freeze_pattern_cycle;
pub use harmony::{evaluate_harmony_cycle, freeze_harmony_lane_cycle};
pub use motif::{evaluate_motif_cycle, freeze_motif_lane_cycle};
pub use persistence::{load_project, save_project};
pub use relationship::{RelationshipDecision, RelationshipDiagnostic};
pub use render::{
    evaluate_cross_track_relationships, render, render_take, render_untuned,
    render_with_tuning_state,
};
pub use rhythm::{evaluate_drum_role_lane_cycle, freeze_drum_role_lane_cycle};
pub use take::freeze_performance_take;
pub use transform::{
    EventExplanation, EventTransformStep, TransformEvaluation, TransformTrace,
    evaluate_pattern_transforms, evaluate_pattern_transforms_with_library, transform_pattern_notes,
    transform_pattern_notes_with_library,
};
pub use transport::{
    MidiDestination, MockMidiDestination, NoteLedger, Transport, TransportState,
    common_pattern_period, quantized_boundary, scene_launch_boundary,
};
pub use tuning::TuningRenderState;

#[cfg(test)]
mod tests;
