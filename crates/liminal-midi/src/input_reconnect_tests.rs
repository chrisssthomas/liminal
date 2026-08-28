use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::input::reconnect::{InputConnection, InputConnector, InputDispatch};
use crate::{InputMonitor, MidiClockState, MidiError, RouteConnectionState};

struct TestConnection;
impl InputConnection for TestConnection {}

#[derive(Default)]
struct TestInputConnector {
    available: AtomicBool,
    attempts: AtomicU64,
    dispatches: Mutex<Vec<InputDispatch>>,
}

impl TestInputConnector {
    fn set_available(&self, available: bool) {
        self.available.store(available, Ordering::Release);
    }

    fn emit_latest(&self, bytes: &[u8]) {
        self.dispatches
            .lock()
            .unwrap()
            .last()
            .expect("a live test input callback")
            .emit(bytes);
    }
}

impl InputConnector for TestInputConnector {
    fn connect(
        &self,
        port_id: &str,
        dispatch: InputDispatch,
    ) -> Result<Box<dyn InputConnection>, MidiError> {
        self.attempts.fetch_add(1, Ordering::Relaxed);
        if !self.available.load(Ordering::Acquire) {
            return Err(MidiError::PortUnavailable(port_id.into()));
        }
        self.dispatches.lock().unwrap().push(dispatch);
        Ok(Box::new(TestConnection))
    }

    fn is_available(&self, _port_id: &str) -> Result<bool, MidiError> {
        Ok(self.available.load(Ordering::Acquire))
    }
}

fn wait_for_state(monitor: &InputMonitor, expected: RouteConnectionState) {
    let deadline = Instant::now() + Duration::from_millis(500);
    while monitor.connection_status().state != expected {
        assert!(
            Instant::now() < deadline,
            "input connection state did not change"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn missing_input_arms_then_recovers_without_replacing_consumer_queues() {
    let connector = Arc::new(TestInputConnector::default());
    let clock = Arc::new(MidiClockState::new());
    let (monitor, tap) = InputMonitor::connect_with_clock_state_and_tap_internal(
        "input:Controller:0",
        Some(Arc::clone(&clock)),
        connector.clone(),
        Duration::from_millis(10),
    )
    .unwrap();

    let initial = monitor.connection_status();
    assert_eq!(initial.state, RouteConnectionState::Reconnecting);
    assert!(
        initial
            .last_error
            .as_deref()
            .unwrap()
            .contains("input:Controller:0")
    );
    assert!(!clock.snapshot().connected);

    connector.set_available(true);
    wait_for_state(&monitor, RouteConnectionState::Connected);
    connector.emit_latest(&[0x90, 64, 100]);

    assert_eq!(monitor.drain(8).unwrap()[0].bytes, [0x90, 64, 100]);
    assert_eq!(
        tap.recv_timeout(Duration::from_millis(50))
            .unwrap()
            .unwrap()
            .bytes,
        [0x90, 64, 100]
    );
    let recovered = monitor.connection_status();
    assert_eq!(recovered.recoveries, 1);
    assert!(recovered.reconnect_attempts >= 1);
    assert!(clock.snapshot().connected);

    drop(monitor);
    assert!(!clock.snapshot().connected);
}

#[test]
fn disappeared_input_reopens_and_callback_fanout_resumes() {
    let connector = Arc::new(TestInputConnector::default());
    connector.set_available(true);
    let clock = Arc::new(MidiClockState::new());
    let (monitor, tap) = InputMonitor::connect_with_clock_state_and_tap_internal(
        "input:Controller:0",
        Some(Arc::clone(&clock)),
        connector.clone(),
        Duration::from_millis(10),
    )
    .unwrap();
    assert_eq!(
        monitor.connection_status().state,
        RouteConnectionState::Connected
    );
    assert!(clock.snapshot().connected);

    connector.emit_latest(&[0xB0, 74, 20]);
    assert_eq!(monitor.drain(8).unwrap().len(), 1);
    assert!(
        tap.recv_timeout(Duration::from_millis(50))
            .unwrap()
            .is_some()
    );

    connector.set_available(false);
    wait_for_state(&monitor, RouteConnectionState::Reconnecting);
    assert_eq!(monitor.connection_status().disconnects, 1);
    assert!(!clock.snapshot().connected);

    connector.set_available(true);
    wait_for_state(&monitor, RouteConnectionState::Connected);
    assert_eq!(monitor.connection_status().recoveries, 1);
    assert_eq!(connector.dispatches.lock().unwrap().len(), 2);
    connector.emit_latest(&[0xB0, 74, 99]);

    assert_eq!(monitor.drain(8).unwrap()[0].bytes, [0xB0, 74, 99]);
    assert_eq!(
        tap.recv_timeout(Duration::from_millis(50))
            .unwrap()
            .unwrap()
            .bytes,
        [0xB0, 74, 99]
    );
}
