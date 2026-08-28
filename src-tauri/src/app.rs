use std::sync::{Arc, Mutex};

use liminal_engine::Transport;
use liminal_link::LinkController;
use liminal_midi::{
    MANAGED_VIRTUAL_OUTPUT_ID, MidiClockState, managed_virtual_port_status,
    shutdown_managed_virtual_port,
};

use crate::foundation::foundation_project;
use crate::runtime_state::{AppState, EditHistory, ExternalClockMonitor, LinkTempoMonitor};
use crate::{
    controller_commands, drum_role_commands, evolution_commands, expression_commands,
    harmony_commands, import_commands, midi_commands, motif_commands, note_commands,
    performance_commands, procedural_commands, project_commands, pulse_script_commands,
    relationship_commands, seed_commands, settings_commands, tension_commands, transform_commands,
    transport_commands, tuning_commands,
};
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut initial_project = foundation_project();
    if managed_virtual_port_status().is_ready() {
        for track in &mut initial_project.tracks {
            track.route.destination = MANAGED_VIRTUAL_OUTPUT_ID.into();
        }
    }
    let transport = Transport::from_project(&initial_project);
    let link = Arc::new(
        LinkController::new(initial_project.tempo_bpm).expect("valid foundation Link tempo"),
    );
    link.set_start_stop_sync(initial_project.link.start_stop_sync);
    link.set_enabled(initial_project.link.enabled);
    let project = Arc::new(Mutex::new(initial_project));
    let playback = Arc::new(Mutex::new(None));
    let link_tempo_monitor = LinkTempoMonitor::start(
        Arc::clone(&project),
        Arc::clone(&playback),
        Arc::clone(&link),
    )
    .expect("Link tempo monitor must start");
    let clock = Arc::new(MidiClockState::new());
    let external_clock_monitor = ExternalClockMonitor::start(
        Arc::clone(&project),
        Arc::clone(&playback),
        Arc::clone(&clock),
    )
    .expect("external MIDI Clock monitor must start");
    let run_result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            project,
            project_path: Arc::new(Mutex::new(None)),
            history: Arc::new(Mutex::new(EditHistory::default())),
            transport: Mutex::new(transport),
            playback,
            input_monitor: Mutex::new(None),
            recording: Mutex::new(None),
            controller_worker: Mutex::new(None),
            controller_runtime: Arc::new(controller_commands::ControllerRuntimeState::default()),
            controller_learn: Mutex::new(None),
            link,
            clock,
            _link_tempo_monitor: link_tempo_monitor,
            _external_clock_monitor: external_clock_monitor,
        })
        .invoke_handler(tauri::generate_handler![
            midi_commands::midi_outputs,
            midi_commands::midi_inputs,
            midi_commands::managed_virtual_midi_status,
            midi_commands::refresh_managed_virtual_midi_status,
            settings_commands::project_summary,
            project_commands::new_empty_project,
            project_commands::duplicate_pattern,
            midi_commands::select_midi_output,
            settings_commands::set_track_channel,
            tuning_commands::import_scala_tuning,
            tuning_commands::reset_scala_tuning,
            tuning_commands::set_track_tuning_output,
            tuning_commands::tuning_preview,
            settings_commands::set_tempo,
            seed_commands::set_project_seed,
            seed_commands::reroll_project_seed,
            settings_commands::set_send_midi_clock,
            settings_commands::set_midi_clock_slave,
            settings_commands::midi_clock_status,
            settings_commands::set_midi_clock_destination,
            settings_commands::set_link_settings,
            settings_commands::link_status,
            settings_commands::set_performance_replay,
            settings_commands::clear_performance,
            settings_commands::freeze_performance_take,
            performance_commands::create_performance_event,
            performance_commands::update_performance_event,
            performance_commands::delete_performance_event,
            midi_commands::connect_midi_input,
            midi_commands::disconnect_midi_input,
            midi_commands::poll_midi_input,
            controller_commands::arm_controller_learn,
            controller_commands::cancel_controller_learn,
            controller_commands::set_controller_mapping_enabled,
            controller_commands::set_controller_mapping_omni,
            controller_commands::remove_controller_mapping,
            controller_commands::controller_runtime_status,
            midi_commands::start_recording,
            midi_commands::stop_recording,
            midi_commands::tracker_notes,
            expression_commands::tracker_expression_events,
            expression_commands::create_expression_event,
            expression_commands::update_expression_event,
            transform_commands::add_pattern_transform,
            transform_commands::save_reusable_transform_graph,
            transform_commands::update_reusable_transform_graph,
            transform_commands::append_reusable_transform,
            transform_commands::configure_pattern_transform,
            transform_commands::move_pattern_transform,
            transform_commands::remove_pattern_transform,
            transform_commands::preview_pattern_transforms,
            transform_commands::freeze_pattern_transforms,
            pulse_script_commands::compile_pulse_script,
            pulse_script_commands::apply_pulse_script,
            tension_commands::set_tension_settings,
            tension_commands::analyze_tension,
            harmony_commands::upsert_harmony_lane,
            harmony_commands::preview_harmony_cycle,
            harmony_commands::freeze_harmony_cycle,
            motif_commands::upsert_motif_lane,
            motif_commands::preview_motif_cycle,
            motif_commands::freeze_motif_cycle,
            drum_role_commands::upsert_drum_role_lane,
            drum_role_commands::preview_drum_role_cycle,
            drum_role_commands::freeze_drum_role_cycle,
            relationship_commands::upsert_cross_track_relationship,
            relationship_commands::preview_cross_track_relationships,
            note_commands::update_note,
            note_commands::create_note,
            note_commands::create_note_at,
            note_commands::delete_event,
            note_commands::history_status,
            note_commands::undo_project,
            note_commands::redo_project,
            procedural_commands::upsert_euclidean_lane,
            procedural_commands::freeze_procedural_lane,
            procedural_commands::set_lane_probability,
            evolution_commands::upsert_density_evolution,
            evolution_commands::upsert_weighted_urn_evolution,
            evolution_commands::upsert_trajectory_evolution,
            evolution_commands::set_evolution_enabled,
            evolution_commands::reset_evolution_phase,
            evolution_commands::evolution_state,
            project_commands::set_active_pattern,
            project_commands::capture_scene,
            project_commands::launch_scene,
            settings_commands::save_project_file,
            settings_commands::load_project_file,
            import_commands::import_midi_project,
            settings_commands::export_midi_file,
            transport_commands::start_transport,
            transport_commands::stop_transport,
            transport_commands::panic_midi,
            transport_commands::transport_state,
            transport_commands::playback_status
        ])
        .run(tauri::generate_context!());
    shutdown_managed_virtual_port();
    run_result.expect("error while running LIMINAL");
}
