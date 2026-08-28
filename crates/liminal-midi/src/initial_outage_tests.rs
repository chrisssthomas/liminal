use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use liminal_core::{Event, EventId, MidiRoute, NoteEvent, Provenance, TrackId};
use liminal_time::MusicalTime;

use crate::panic_tests::fixture;
use crate::reconnect::MidiSinkConnector;
use crate::routing::{MidiRouter, NativeMidiRouter};
use crate::{MidiError, MidiSink, PlaybackSession, RouteConnectionState};

struct RoutedRecordingSink {
    destination: String,
    messages: Arc<Mutex<BTreeMap<String, Vec<Vec<u8>>>>>,
}

impl MidiSink for RoutedRecordingSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        self.messages
            .lock()
            .unwrap()
            .entry(self.destination.clone())
            .or_default()
            .push(message.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct StartupOutageConnector {
    failures_before_success: usize,
    attempts: Mutex<BTreeMap<String, usize>>,
    messages: Arc<Mutex<BTreeMap<String, Vec<Vec<u8>>>>>,
}

impl StartupOutageConnector {
    fn new(failures_before_success: usize) -> Self {
        Self {
            failures_before_success,
            ..Self::default()
        }
    }
}

impl MidiSinkConnector for StartupOutageConnector {
    fn connect(&self, destination: &str) -> Result<Box<dyn MidiSink>, MidiError> {
        let attempt = {
            let mut attempts = self.attempts.lock().unwrap();
            let attempt = *attempts.entry(destination.into()).or_default();
            attempts.insert(destination.into(), attempt + 1);
            attempt
        };
        if destination == "output:A:0" && attempt < self.failures_before_success {
            return Err(MidiError::PortUnavailable(destination.into()));
        }
        Ok(Box::new(RoutedRecordingSink {
            destination: destination.into(),
            messages: Arc::clone(&self.messages),
        }))
    }
}

fn two_route_project() -> liminal_core::Project {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.route = MidiRoute {
        destination: "output:B:0".into(),
        ..second.route
    };
    second.patterns[0].events = vec![Event::Note(NoteEvent {
        id: EventId(2),
        start: MusicalTime::ZERO,
        duration: MusicalTime::new(4, 1).unwrap(),
        pitch: 67,
        velocity: 90,
        release_velocity: None,
        channel: 1,
        timing_offset_micros: 0,
        provenance: Provenance::Authored,
    })];
    project.tracks.push(second);
    project
}

#[test]
fn initial_route_outage_does_not_block_healthy_outputs_and_recovers_in_place() {
    let connector = Arc::new(StartupOutageConnector::new(2));
    let messages = Arc::clone(&connector.messages);
    let mut router = NativeMidiRouter::connect_with_connector(
        &two_route_project(),
        connector,
        Duration::from_millis(10),
    )
    .unwrap();

    let statuses = router.route_statuses();
    assert_eq!(statuses[0].state, RouteConnectionState::Reconnecting);
    assert!(
        statuses[0]
            .last_error
            .as_deref()
            .unwrap()
            .contains("output:A:0")
    );
    assert_eq!(statuses[1].state, RouteConnectionState::Connected);
    assert!(matches!(
        router.send_track(0, &[0x90, 60, 100]),
        Err(MidiError::RouteDisconnected(_))
    ));
    router.send_track(1, &[0x91, 67, 90]).unwrap();

    let deadline = Instant::now() + Duration::from_millis(500);
    let recovered = loop {
        let recovered = router.poll_reconnect();
        if !recovered.is_empty() {
            break recovered;
        }
        assert!(
            Instant::now() < deadline,
            "initially missing route did not recover"
        );
        thread::sleep(Duration::from_millis(5));
    };

    assert_eq!(recovered[0].destination, "output:A:0");
    let statuses = router.route_statuses();
    assert_eq!(statuses[0].state, RouteConnectionState::Connected);
    assert_eq!(statuses[0].recoveries, 1);
    assert!(statuses[0].reconnect_attempts >= 2);
    router.send_track(0, &[0x90, 60, 100]).unwrap();

    let messages = messages.lock().unwrap();
    assert_eq!(messages["output:B:0"], [vec![0x91, 67, 90]]);
    assert_eq!(messages["output:A:0"], [vec![0x90, 60, 100]]);
}

#[test]
fn playback_arms_when_every_output_is_initially_missing_then_joins_safely() {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();
    let connector = Arc::new(StartupOutageConnector::new(4));
    let messages = Arc::clone(&connector.messages);
    let router =
        NativeMidiRouter::connect_with_connector(&project, connector, Duration::from_millis(10))
            .unwrap();

    let session =
        PlaybackSession::start_with_router_delayed(project, Box::new(router), 0, false).unwrap();
    thread::sleep(Duration::from_millis(160));
    let report = session.stop();

    assert_eq!(report.route_recoveries, 1);
    assert_eq!(
        report.route_statuses[0].state,
        RouteConnectionState::Connected
    );
    assert_eq!(report.route_statuses[0].recoveries, 1);
    assert_eq!(report.active_notes_remaining, 0);
    let messages = messages.lock().unwrap();
    assert!(
        messages["output:A:0"]
            .iter()
            .any(|message| message == &[0x90, 60, 100])
    );
    assert!(
        messages["output:A:0"]
            .iter()
            .any(|message| message == &[0x80, 60, 0])
    );
}
