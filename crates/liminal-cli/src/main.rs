use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand};
use liminal_core::{DrumRoleLaneId, HarmonyLaneId, MotifLaneId, PatternTransformGraph, TrackId};
use liminal_engine::{
    evaluate_cross_track_relationships, evaluate_drum_role_lane_cycle, evaluate_harmony_cycle,
    evaluate_motif_cycle, freeze_drum_role_lane_cycle, freeze_harmony_lane_cycle,
    freeze_motif_lane_cycle, load_project, render_take, save_project,
};
use liminal_export::{DEFAULT_PPQN, export_project};
use liminal_import::import_midi_file;
use liminal_link::LinkController;
use liminal_midi::{
    InputMonitor, MidiSink, NativeMidiSink, PlaybackSession, list_inputs, list_outputs,
    managed_virtual_port_status,
};
use liminal_time::MusicalTime;

#[derive(Parser)]
#[command(name = "liminal", about = "Headless LIMINAL project tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Render {
        project: PathBuf,
        #[arg(long, default_value_t = 16)]
        bars: i64,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    Ports,
    ExportMidi {
        project: PathBuf,
        output: PathBuf,
        #[arg(long, default_value_t = 16)]
        bars: i64,
        #[arg(long, default_value_t = DEFAULT_PPQN)]
        ppqn: u16,
    },
    ImportMidi {
        input: PathBuf,
        output_project: PathBuf,
    },
    ApplyScript {
        project: PathBuf,
        script: PathBuf,
        output_project: PathBuf,
        #[arg(long)]
        track_id: u64,
    },
    AnalyzeTension {
        project: PathBuf,
        #[arg(long)]
        track_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    PreviewHarmony {
        project: PathBuf,
        #[arg(long)]
        lane_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    FreezeHarmony {
        project: PathBuf,
        output_project: PathBuf,
        #[arg(long)]
        lane_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
    },
    PreviewMotif {
        project: PathBuf,
        #[arg(long)]
        lane_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    FreezeMotif {
        project: PathBuf,
        output_project: PathBuf,
        #[arg(long)]
        lane_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
    },
    PreviewDrumRole {
        project: PathBuf,
        #[arg(long)]
        lane_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    PreviewRelationships {
        project: PathBuf,
        #[arg(long, default_value_t = 4)]
        bars: i64,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    FreezeDrumRole {
        project: PathBuf,
        output_project: PathBuf,
        #[arg(long)]
        lane_id: u64,
        #[arg(long, default_value_t = 0)]
        cycle: i64,
    },
    Play {
        project: PathBuf,
        #[arg(long)]
        output_port: String,
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
    Loopback {
        #[arg(long)]
        input_port: String,
        #[arg(long)]
        output_port: String,
        #[arg(long, default_value_t = 500)]
        timeout_ms: u64,
    },
    LinkProbe {
        #[arg(long, default_value_t = 120.0)]
        tempo: f64,
        #[arg(long, default_value_t = 4.0)]
        quantum: f64,
        #[arg(long, default_value_t = 10)]
        seconds: u64,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Cli { command } = Cli::parse();
    match command {
        Command::Render {
            project,
            bars,
            output,
        } => {
            let project = load_project(&project)?;
            let events = render_take(&project, MusicalTime::ZERO, MusicalTime::new(bars * 4, 1)?)?;
            let json = serde_json::to_string_pretty(&events)?;
            if let Some(path) = output {
                std::fs::write(path, json)?;
            } else {
                println!("{json}");
            }
        }
        Command::Ports => {
            let managed = managed_virtual_port_status();
            println!(
                "Managed virtual output: {:?} - {}",
                managed.state, managed.detail
            );
            if !managed.is_ready() {
                println!("  Runtime: {}", managed.runtime_download_url);
            }
            println!("MIDI outputs:");
            for port in list_outputs()? {
                println!("  {}  {}", port.id, port.name);
            }
            println!("MIDI inputs:");
            for port in list_inputs()? {
                println!("  {}  {}", port.id, port.name);
            }
        }
        Command::ExportMidi {
            project,
            output,
            bars,
            ppqn,
        } => {
            let project = load_project(&project)?;
            export_project(&output, &project, bars, ppqn)?;
            println!("Exported {}", output.display());
        }
        Command::ImportMidi {
            input,
            output_project,
        } => {
            let report = import_midi_file(&input)?;
            save_project(&output_project, &report.project)?;
            println!(
                "Imported {} track(s) and {} event(s) at {} PPQN into {}",
                report.imported_track_count,
                report.imported_event_count,
                report.source_ppqn,
                output_project.display()
            );
            let recoveries = report.ignored_event_count
                + report.unmatched_note_off_count
                + report.closed_dangling_note_count
                + report.ignored_tempo_change_count;
            if recoveries > 0 {
                println!("Handled or ignored {recoveries} non-lossless source records");
            }
        }
        Command::ApplyScript {
            project,
            script,
            output_project,
            track_id,
        } => {
            let mut project = load_project(&project)?;
            let track_id = TrackId(track_id);
            let pattern_id = project
                .tracks
                .iter()
                .find(|track| track.id == track_id)
                .map(|track| track.active_pattern)
                .ok_or("PulseScript target track does not exist")?;
            let first_node_id = project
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
                .ok_or("transform node ID space is exhausted")?;
            let source = std::fs::read_to_string(&script)?;
            let compiled = liminal_script::compile(&source, first_node_id)?;
            if let Some(graph) = project
                .pattern_transforms
                .iter_mut()
                .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
            {
                graph.nodes = compiled.nodes;
            } else {
                project.pattern_transforms.push(PatternTransformGraph {
                    track_id,
                    pattern_id,
                    nodes: compiled.nodes,
                });
            }
            project.validate()?;
            save_project(&output_project, &project)?;
            println!(
                "Applied {} PulseScript nodes from {} to track {} and saved {}",
                project
                    .pattern_transforms
                    .iter()
                    .find(|graph| graph.track_id == track_id && graph.pattern_id == pattern_id)
                    .map_or(0, |graph| graph.nodes.len()),
                script.display(),
                track_id.0,
                output_project.display()
            );
        }

        Command::AnalyzeTension {
            project,
            track_id,
            cycle,
            output,
        } => {
            let project = load_project(&project)?;
            let report = liminal_engine::analyze_track_tension(&project, TrackId(track_id), cycle)?;
            let json = serde_json::to_string_pretty(&report)?;
            if let Some(path) = output {
                std::fs::write(path, json)?;
            } else {
                println!("{json}");
            }
        }
        Command::PreviewHarmony {
            project,
            lane_id,
            cycle,
            output,
        } => {
            let project = load_project(&project)?;
            let preview = evaluate_harmony_cycle(&project, HarmonyLaneId(lane_id), cycle)?;
            let json = serde_json::to_string_pretty(&preview)?;
            if let Some(path) = output {
                std::fs::write(path, json)?;
            } else {
                println!("{json}");
            }
        }
        Command::FreezeHarmony {
            project,
            output_project,
            lane_id,
            cycle,
        } => {
            let mut project = load_project(&project)?;
            let count = freeze_harmony_lane_cycle(&mut project, HarmonyLaneId(lane_id), cycle)?;
            save_project(&output_project, &project)?;
            println!(
                "Froze {count} harmony notes from lane {lane_id}, cycle {cycle}, into {}",
                output_project.display()
            );
        }
        Command::PreviewMotif {
            project,
            lane_id,
            cycle,
            output,
        } => {
            let project = load_project(&project)?;
            let preview = evaluate_motif_cycle(&project, MotifLaneId(lane_id), cycle)?;
            let json = serde_json::to_string_pretty(&preview)?;
            if let Some(path) = output {
                std::fs::write(path, json)?;
            } else {
                println!("{json}");
            }
        }
        Command::FreezeMotif {
            project,
            output_project,
            lane_id,
            cycle,
        } => {
            let mut project = load_project(&project)?;
            let count = freeze_motif_lane_cycle(&mut project, MotifLaneId(lane_id), cycle)?;
            save_project(&output_project, &project)?;
            println!(
                "Froze {count} motif notes from lane {lane_id}, cycle {cycle}, into {}",
                output_project.display()
            );
        }
        Command::PreviewDrumRole {
            project,
            lane_id,
            cycle,
            output,
        } => {
            let project = load_project(&project)?;
            let preview = evaluate_drum_role_lane_cycle(&project, DrumRoleLaneId(lane_id), cycle)?;
            let json = serde_json::to_string_pretty(&preview)?;
            if let Some(path) = output {
                std::fs::write(path, json)?;
            } else {
                println!("{json}");
            }
        }
        Command::PreviewRelationships {
            project,
            bars,
            output,
        } => {
            if bars <= 0 {
                return Err("relationship preview bars must be positive".into());
            }
            let project = load_project(&project)?;
            let preview = evaluate_cross_track_relationships(
                &project,
                MusicalTime::ZERO,
                MusicalTime::new(bars * 4, 1)?,
            )?;
            let json = serde_json::to_string_pretty(&preview)?;
            if let Some(path) = output {
                std::fs::write(path, json)?;
            } else {
                println!("{json}");
            }
        }
        Command::FreezeDrumRole {
            project,
            output_project,
            lane_id,
            cycle,
        } => {
            let mut project = load_project(&project)?;
            let count = freeze_drum_role_lane_cycle(&mut project, DrumRoleLaneId(lane_id), cycle)?;
            save_project(&output_project, &project)?;
            println!(
                "Froze {count} drum-role notes from lane {lane_id}, cycle {cycle}, into {}",
                output_project.display()
            );
        }
        Command::Play {
            project,
            output_port,
            seconds,
        } => {
            let project = load_project(&project)?;
            let session = PlaybackSession::start(project, &output_port)?;
            thread::sleep(Duration::from_secs(seconds));
            let report = session.stop();
            println!("{}", serde_json::to_string_pretty(&report)?);
            if !report.failures.is_empty() || !report.recovery_failures.is_empty() {
                return Err("playback completed with MIDI failures".into());
            }
        }
        Command::LinkProbe {
            tempo,
            quantum,
            seconds,
        } => {
            let link = LinkController::new(tempo)?;
            link.set_start_stop_sync(false);
            link.set_enabled(true);
            let deadline = Instant::now() + Duration::from_secs(seconds);
            let mut maximum_peers = 0;
            let mut latest = link.snapshot(quantum)?;
            while Instant::now() < deadline {
                latest = link.snapshot(quantum)?;
                maximum_peers = maximum_peers.max(latest.peers);
                if maximum_peers > 0 {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
            link.set_enabled(false);
            println!("{}", serde_json::to_string_pretty(&latest)?);
            if maximum_peers == 0 {
                return Err(format!(
                    "no Link peer discovered in {seconds} seconds; enable Link in Ableton Live and retry"
                )
                .into());
            }
        }
        Command::Loopback {
            input_port,
            output_port,
            timeout_ms,
        } => {
            let monitor = InputMonitor::connect(&input_port)?;
            let mut output = NativeMidiSink::connect(&output_port)?;
            thread::sleep(Duration::from_millis(20));
            let probe = [0xBF, 119, 77];
            let sent_at = Instant::now();
            output.send(&probe)?;
            loop {
                if monitor
                    .drain(256)?
                    .into_iter()
                    .any(|event| event.bytes == probe)
                {
                    println!(
                        "Loopback passed in {} us with {} dropped input messages",
                        sent_at.elapsed().as_micros(),
                        monitor.dropped_messages()
                    );
                    break;
                }
                if sent_at.elapsed() >= Duration::from_millis(timeout_ms) {
                    return Err(format!(
                        "loopback timed out after {timeout_ms} ms; verify that the ports form one virtual cable"
                    )
                    .into());
                }
                thread::sleep(Duration::from_millis(1));
            }
        }
    }
    Ok(())
}
