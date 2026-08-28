use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use midir::{Ignore, MidiInput, MidiInputConnection};
use serde::Serialize;

use crate::clock::{InputEvent, MidiClockState};
use crate::port::enumerate_input_ports;
use crate::{MidiError, RouteConnectionState};

pub(super) const NATIVE_INPUT_RECONNECT_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InputConnectionStatus {
    pub port_id: String,
    pub state: RouteConnectionState,
    pub disconnects: u64,
    pub reconnect_attempts: u64,
    pub recoveries: u64,
    pub last_error: Option<String>,
}

impl InputConnectionStatus {
    fn connected(port_id: String) -> Self {
        Self {
            port_id,
            state: RouteConnectionState::Connected,
            disconnects: 0,
            reconnect_attempts: 0,
            recoveries: 0,
            last_error: None,
        }
    }

    fn reconnecting(port_id: String, error: &MidiError) -> Self {
        Self {
            port_id,
            state: RouteConnectionState::Reconnecting,
            disconnects: 0,
            reconnect_attempts: 0,
            recoveries: 0,
            last_error: Some(error.to_string()),
        }
    }
}

#[derive(Clone)]
pub(crate) struct InputDispatch {
    epoch: Instant,
    primary: SyncSender<InputEvent>,
    primary_dropped: Arc<AtomicU64>,
    clock: Option<SyncSender<InputEvent>>,
    clock_state: Option<Arc<MidiClockState>>,
    tap: Option<SyncSender<InputEvent>>,
    tap_dropped: Option<Arc<AtomicU64>>,
}

impl InputDispatch {
    pub(crate) fn new(
        primary: SyncSender<InputEvent>,
        primary_dropped: Arc<AtomicU64>,
        clock: Option<SyncSender<InputEvent>>,
        clock_state: Option<Arc<MidiClockState>>,
        tap: Option<SyncSender<InputEvent>>,
        tap_dropped: Option<Arc<AtomicU64>>,
    ) -> Self {
        Self {
            epoch: Instant::now(),
            primary,
            primary_dropped,
            clock,
            clock_state,
            tap,
            tap_dropped,
        }
    }

    pub(crate) fn emit(&self, bytes: &[u8]) {
        let event = InputEvent {
            timestamp_micros: u64::try_from(self.epoch.elapsed().as_micros()).unwrap_or(u64::MAX),
            bytes: bytes.to_vec(),
        };
        if let Some(clock) = self.clock.as_ref()
            && clock.try_send(event.clone()).is_err()
            && let Some(state) = self.clock_state.as_ref()
        {
            state.record_drop();
        }
        if let Some(tap) = self.tap.as_ref()
            && tap.try_send(event.clone()).is_err()
            && let Some(dropped) = self.tap_dropped.as_ref()
        {
            dropped.fetch_add(1, Ordering::Relaxed);
        }
        if self.primary.try_send(event).is_err() {
            self.primary_dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub(crate) trait InputConnection: Send {}

impl InputConnection for MidiInputConnection<()> {}

pub(crate) trait InputConnector: Send + Sync + 'static {
    fn connect(
        &self,
        port_id: &str,
        dispatch: InputDispatch,
    ) -> Result<Box<dyn InputConnection>, MidiError>;

    fn is_available(&self, port_id: &str) -> Result<bool, MidiError>;
}

pub(super) struct NativeInputConnector;

impl InputConnector for NativeInputConnector {
    fn connect(
        &self,
        port_id: &str,
        dispatch: InputDispatch,
    ) -> Result<Box<dyn InputConnection>, MidiError> {
        let mut input = MidiInput::new("LIMINAL input")
            .map_err(|error| MidiError::Access(error.to_string()))?;
        input.ignore(Ignore::None);
        let ports = input.ports();
        let infos = enumerate_input_ports(&input)?;
        let Some((port, info)) = ports
            .into_iter()
            .zip(infos)
            .find(|(_, info)| info.id == port_id)
        else {
            return Err(MidiError::PortUnavailable(port_id.to_owned()));
        };
        input
            .connect(
                &port,
                &format!("{} -> LIMINAL", info.name),
                move |_backend_timestamp_micros, bytes, _| dispatch.emit(bytes),
                (),
            )
            .map(|connection| Box::new(connection) as Box<dyn InputConnection>)
            .map_err(|error| MidiError::Connection(error.to_string()))
    }

    fn is_available(&self, port_id: &str) -> Result<bool, MidiError> {
        let input = MidiInput::new("LIMINAL input availability")
            .map_err(|error| MidiError::Access(error.to_string()))?;
        Ok(enumerate_input_ports(&input)?
            .iter()
            .any(|info| info.id == port_id))
    }
}

pub(super) struct ReconnectingInput {
    pub status: Arc<Mutex<InputConnectionStatus>>,
    pub stop: Arc<AtomicBool>,
    pub worker: Option<JoinHandle<()>>,
}

impl ReconnectingInput {
    pub(super) fn start(
        port_id: String,
        connector: Arc<dyn InputConnector>,
        dispatch: InputDispatch,
        clock_state: Option<Arc<MidiClockState>>,
        retry_interval: Duration,
    ) -> Result<Self, MidiError> {
        let initial = connector.connect(&port_id, dispatch.clone());
        let (connection, initial_connected, status) = match initial {
            Ok(connection) => {
                if let Some(state) = clock_state.as_ref() {
                    state.connection_opened();
                }
                (
                    Some(connection),
                    true,
                    InputConnectionStatus::connected(port_id.clone()),
                )
            }
            Err(error) => (
                None,
                false,
                InputConnectionStatus::reconnecting(port_id.clone(), &error),
            ),
        };
        let status = Arc::new(Mutex::new(status));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_status = Arc::clone(&status);
        let worker_stop = Arc::clone(&stop);
        let worker_clock = clock_state.as_ref().map(Arc::clone);
        let worker = thread::Builder::new()
            .name("liminal-midi-input-reconnect".into())
            .spawn(move || {
                reconnect_loop(
                    port_id,
                    connector,
                    dispatch,
                    connection,
                    worker_clock,
                    worker_status,
                    worker_stop,
                    retry_interval.max(Duration::from_millis(10)),
                );
            })
            .map_err(|error| {
                if initial_connected && let Some(state) = clock_state.as_ref() {
                    state.connection_closed();
                }
                MidiError::ThreadStart(error.to_string())
            })?;
        Ok(Self {
            status,
            stop,
            worker: Some(worker),
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn reconnect_loop(
    port_id: String,
    connector: Arc<dyn InputConnector>,
    dispatch: InputDispatch,
    mut connection: Option<Box<dyn InputConnection>>,
    clock_state: Option<Arc<MidiClockState>>,
    status: Arc<Mutex<InputConnectionStatus>>,
    stop: Arc<AtomicBool>,
    retry_interval: Duration,
) {
    while !stop.load(Ordering::Acquire) {
        if connection.is_some() {
            match connector.is_available(&port_id) {
                Ok(true) => {}
                Ok(false) => {
                    connection = None;
                    if let Some(state) = clock_state.as_ref() {
                        state.connection_closed();
                    }
                    let error = MidiError::PortUnavailable(port_id.clone());
                    if let Ok(mut status) = status.lock() {
                        status.state = RouteConnectionState::Reconnecting;
                        status.disconnects = status.disconnects.saturating_add(1);
                        status.last_error = Some(error.to_string());
                    }
                }
                Err(error) => {
                    if let Ok(mut status) = status.lock() {
                        status.last_error = Some(error.to_string());
                    }
                }
            }
        } else {
            let result = connector.connect(&port_id, dispatch.clone());
            if let Ok(mut status) = status.lock() {
                status.reconnect_attempts = status.reconnect_attempts.saturating_add(1);
                match result {
                    Ok(reconnected) => {
                        connection = Some(reconnected);
                        status.state = RouteConnectionState::Connected;
                        status.recoveries = status.recoveries.saturating_add(1);
                        status.last_error = None;
                        if let Some(state) = clock_state.as_ref() {
                            state.connection_opened();
                        }
                    }
                    Err(error) => status.last_error = Some(error.to_string()),
                }
            }
        }
        thread::sleep(retry_interval);
    }
    if connection.take().is_some()
        && let Some(state) = clock_state.as_ref()
    {
        state.connection_closed();
    }
}
