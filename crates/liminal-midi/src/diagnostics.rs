use std::collections::VecDeque;

use liminal_core::{EvolutionStatePolicy, LaunchQuantization, ProceduralLaneId, SceneId, TrackId};
use liminal_time::MusicalTime;
use serde::Serialize;

use crate::{MidiError, RouteStatus};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaybackDiagnostic {
    pub scheduled_micros: i64,
    pub actual_micros: i64,
    pub error_micros: i64,
    pub message: [u8; 3],
    pub message_length: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TimingSummary {
    pub samples: usize,
    pub median_abs_micros: u64,
    pub p95_abs_micros: u64,
    pub p99_abs_micros: u64,
    pub p999_abs_micros: u64,
    pub maximum_abs_micros: u64,
}

pub fn summarize_timing(diagnostics: &VecDeque<PlaybackDiagnostic>) -> TimingSummary {
    let mut errors: Vec<u64> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.error_micros.unsigned_abs())
        .collect();
    errors.sort_unstable();
    if errors.is_empty() {
        return TimingSummary::default();
    }
    let percentile = |milli_percent: usize| {
        let rank = (errors.len() * milli_percent).div_ceil(1_000);
        errors[rank.saturating_sub(1).min(errors.len() - 1)]
    };
    TimingSummary {
        samples: errors.len(),
        median_abs_micros: percentile(500),
        p95_abs_micros: percentile(950),
        p99_abs_micros: percentile(990),
        p999_abs_micros: percentile(999),
        maximum_abs_micros: *errors.last().expect("non-empty timing errors"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingSceneStatus {
    pub scene_id: SceneId,
    pub target: MusicalTime,
    pub quantization: LaunchQuantization,
    pub evolution_policy: EvolutionStatePolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaybackLiveStatus {
    pub position: MusicalTime,
    pub active_scene: Option<SceneId>,
    pub pending_scene: Option<PendingSceneStatus>,
    pub routes: Vec<RouteStatus>,
}

impl Default for PlaybackLiveStatus {
    fn default() -> Self {
        Self {
            position: MusicalTime::ZERO,
            active_scene: None,
            pending_scene: None,
            routes: Vec::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SceneLaunchReport {
    pub scene_id: SceneId,
    pub time: MusicalTime,
    pub quantization: LaunchQuantization,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MacroMovementReport {
    pub lane_id: ProceduralLaneId,
    pub time: MusicalTime,
    pub probability_milli: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrackMuteReport {
    pub track_id: TrackId,
    pub time: MusicalTime,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PanicReport {
    pub routes_attempted: u64,
    pub routes_reached: u64,
    pub messages_sent: u64,
    pub active_notes_remaining: usize,
    pub failures: Vec<MidiError>,
}

#[derive(Debug, Default, Serialize)]
pub struct PlaybackReport {
    pub messages_sent: u64,
    pub clock_messages_sent: u64,
    pub diagnostics: VecDeque<PlaybackDiagnostic>,
    pub timing_summary: TimingSummary,
    pub scene_launches: Vec<SceneLaunchReport>,
    pub macro_movements: Vec<MacroMovementReport>,
    pub track_mutes: Vec<TrackMuteReport>,
    pub performance_events_replayed: u64,
    pub external_starts: u64,
    pub external_continues: u64,
    pub external_stops: u64,
    pub route_recoveries: u64,
    pub panic_requests: u64,
    pub panic_messages_sent: u64,
    pub route_statuses: Vec<RouteStatus>,
    pub failures: Vec<MidiError>,
    pub recovery_failures: Vec<MidiError>,
    pub active_notes_remaining: usize,
}
