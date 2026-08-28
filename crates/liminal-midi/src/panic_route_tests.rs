use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use liminal_core::{EventId, MidiRoute, TrackId};

use crate::panic_tests::fixture;
use crate::reconnect::MidiSinkConnector;
use crate::routing::{MidiRouter, NativeMidiRouter};
use crate::{MidiError, MidiSink};

struct FailingSink;

impl MidiSink for FailingSink {
    fn send(&mut self, _message: &[u8]) -> Result<(), MidiError> {
        Err(MidiError::Send("injected panic-route failure".into()))
    }
}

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
struct PanicConnector {
    messages: Arc<Mutex<BTreeMap<String, Vec<Vec<u8>>>>>,
}

impl MidiSinkConnector for PanicConnector {
    fn connect(&self, destination: &str) -> Result<Box<dyn MidiSink>, MidiError> {
        if destination == "output:A:0" {
            Ok(Box::new(FailingSink))
        } else {
            Ok(Box::new(RoutedRecordingSink {
                destination: destination.into(),
                messages: Arc::clone(&self.messages),
            }))
        }
    }
}

#[test]
fn panic_isolates_a_failed_output_and_clears_the_remaining_route() {
    let mut project = fixture();
    project.tracks[0].route.destination = "output:A:0".into();
    let mut second = project.tracks[0].clone();
    second.id = TrackId(2);
    second.route = MidiRoute {
        destination: "output:B:0".into(),
        ..second.route
    };
    if let Some(liminal_core::Event::Note(note)) = second.patterns[0].events.first_mut() {
        note.id = EventId(2);
    }
    project.tracks.push(second);

    let connector = Arc::new(PanicConnector::default());
    let messages = Arc::clone(&connector.messages);
    let mut router =
        NativeMidiRouter::connect_with_connector(&project, connector, Duration::from_secs(60))
            .unwrap();

    let report = router.panic();

    assert_eq!(report.routes_attempted, 2);
    assert_eq!(report.routes_reached, 1);
    assert_eq!(report.messages_sent, 80);
    assert_eq!(report.failures.len(), 1);
    let messages = messages.lock().unwrap();
    assert_eq!(messages["output:B:0"].len(), 80);
    assert_eq!(messages["output:B:0"][79], [0xEF, 0, 64]);
}
