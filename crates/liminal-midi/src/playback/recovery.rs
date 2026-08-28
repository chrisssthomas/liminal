use liminal_engine::TuningRenderState;
use liminal_time::MusicalTime;

use crate::MidiError;
use crate::diagnostics::PlaybackReport;
use crate::routing::{ActiveNoteTracker, MidiRouter};

pub(super) fn push_unique_error(target: &mut Vec<MidiError>, error: MidiError) {
    if !target.contains(&error) {
        target.push(error);
    }
}

pub(super) fn append_unique_errors(target: &mut Vec<MidiError>, errors: Vec<MidiError>) {
    for error in errors {
        push_unique_error(target, error);
    }
}

fn song_position_sixteenths(time: MusicalTime) -> u16 {
    let value = (i128::from(time.numerator()) * 4)
        .div_euclid(i128::from(time.denominator()))
        .clamp(0, 16_383);
    u16::try_from(value).unwrap_or(16_383)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn recover_reconnected_routes(
    router: &mut dyn MidiRouter,
    tracker: &mut ActiveNoteTracker,
    tuning_state: &mut TuningRenderState,
    position: MusicalTime,
    paused: bool,
    send_clock: bool,
    clock_started: &mut bool,
    report: &mut PlaybackReport,
) {
    for route in router.poll_reconnect() {
        report.route_recoveries = report.route_recoveries.saturating_add(1);
        let recovery_errors = tracker.recover_tracks(router, &route.track_indices);
        append_unique_errors(&mut report.recovery_failures, recovery_errors);
        if !tracker.has_active_tracks(&route.track_indices) {
            tuning_state.clear_tracks(&route.track_indices);
        }

        if send_clock && route.carries_clock {
            for message in [vec![0xFC], {
                let position = song_position_sixteenths(position);
                vec![
                    0xF2,
                    u8::try_from(position & 0x7f).unwrap_or(0),
                    u8::try_from(position >> 7).unwrap_or(0),
                ]
            }] {
                match router.send_reconnected_clock(&route, &message) {
                    Ok(()) => {
                        report.clock_messages_sent = report.clock_messages_sent.saturating_add(1);
                        report.messages_sent = report.messages_sent.saturating_add(1);
                    }
                    Err(error) => push_unique_error(&mut report.recovery_failures, error),
                }
            }

            if !paused {
                let transport = if *clock_started { 0xFB } else { 0xFA };
                match router.send_reconnected_clock(&route, &[transport]) {
                    Ok(()) => {
                        *clock_started = true;
                        report.clock_messages_sent = report.clock_messages_sent.saturating_add(1);
                        report.messages_sent = report.messages_sent.saturating_add(1);
                    }
                    Err(error) => push_unique_error(&mut report.recovery_failures, error),
                }
            }
        }
    }
}
