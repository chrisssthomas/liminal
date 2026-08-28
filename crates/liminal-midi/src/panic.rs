use std::collections::BTreeSet;

use liminal_core::Project;

use crate::MidiError;
use crate::diagnostics::PanicReport;
use crate::port::{MidiSink, NativeMidiSink};

const PANIC_CONTROLLERS: [u8; 4] = [64, 120, 121, 123];

pub(crate) fn messages() -> Vec<[u8; 3]> {
    let mut messages = Vec::with_capacity(80);
    for channel in 0..16_u8 {
        for controller in PANIC_CONTROLLERS {
            messages.push([0xB0 | channel, controller, 0]);
        }
        messages.push([0xE0 | channel, 0, 64]);
    }
    messages
}
pub(crate) fn send_to_sink(sink: &mut dyn MidiSink) -> PanicReport {
    let mut report = PanicReport {
        routes_attempted: 1,
        ..PanicReport::default()
    };
    for message in messages() {
        if let Err(error) = sink.send(&message) {
            report.failures.push(error);
            return report;
        }
        report.messages_sent = report.messages_sent.saturating_add(1);
    }
    report.routes_reached = 1;
    report
}

pub(crate) fn merge(into: &mut PanicReport, report: PanicReport) {
    into.routes_attempted = into
        .routes_attempted
        .saturating_add(report.routes_attempted);
    into.routes_reached = into.routes_reached.saturating_add(report.routes_reached);
    into.messages_sent = into.messages_sent.saturating_add(report.messages_sent);
    into.failures.extend(report.failures);
    into.active_notes_remaining = into
        .active_notes_remaining
        .max(report.active_notes_remaining);
}

pub fn panic_project(project: &Project) -> Result<PanicReport, MidiError> {
    let mut destinations = project
        .tracks
        .iter()
        .filter(|track| track.route.destination.starts_with("output:"))
        .map(|track| track.route.destination.clone())
        .collect::<BTreeSet<_>>();
    if let Some(destination) = &project.midi_clock_destination
        && destination.starts_with("output:")
    {
        destinations.insert(destination.clone());
    }
    if destinations.is_empty() {
        return Err(MidiError::Render(
            "no configured native MIDI output is available for Panic".into(),
        ));
    }

    let mut combined = PanicReport::default();
    for destination in destinations {
        match NativeMidiSink::connect(&destination) {
            Ok(mut sink) => merge(&mut combined, send_to_sink(&mut sink)),
            Err(error) => {
                combined.routes_attempted = combined.routes_attempted.saturating_add(1);
                combined.failures.push(error);
            }
        }
    }
    Ok(combined)
}
