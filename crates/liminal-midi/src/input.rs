pub(crate) mod reconnect;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::MidiError;
use crate::clock::{InputEvent, MidiClockState};

pub use reconnect::InputConnectionStatus;
use reconnect::{
    InputConnector, InputDispatch, NATIVE_INPUT_RECONNECT_INTERVAL, NativeInputConnector,
    ReconnectingInput,
};

const INPUT_QUEUE_CAPACITY: usize = 2_048;
const CLOCK_QUEUE_CAPACITY: usize = 2_048;
const TAP_QUEUE_CAPACITY: usize = 2_048;

pub struct InputEventTap {
    receiver: Receiver<InputEvent>,
    dropped: Arc<AtomicU64>,
}

impl InputEventTap {
    pub fn recv_timeout(&self, timeout: Duration) -> Result<Option<InputEvent>, MidiError> {
        match self.receiver.recv_timeout(timeout) {
            Ok(event) => Ok(Some(event)),
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(MidiError::InputQueueDisconnected),
        }
    }

    pub fn dropped_messages(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

pub struct InputMonitor {
    reconnect: ReconnectingInput,
    receiver: Receiver<InputEvent>,
    dropped: Arc<AtomicU64>,
    clock_stop: Arc<AtomicBool>,
    clock_worker: Option<JoinHandle<()>>,
}

impl InputMonitor {
    pub fn connect(port_id_to_open: &str) -> Result<Self, MidiError> {
        Self::connect_with_clock_state(port_id_to_open, None)
    }

    pub fn connect_with_clock_state(
        port_id_to_open: &str,
        clock_state: Option<Arc<MidiClockState>>,
    ) -> Result<Self, MidiError> {
        Self::connect_internal(
            port_id_to_open,
            clock_state,
            None,
            None,
            Arc::new(NativeInputConnector),
            NATIVE_INPUT_RECONNECT_INTERVAL,
        )
    }

    pub fn connect_with_clock_state_and_tap(
        port_id_to_open: &str,
        clock_state: Option<Arc<MidiClockState>>,
    ) -> Result<(Self, InputEventTap), MidiError> {
        Self::connect_with_clock_state_and_tap_internal(
            port_id_to_open,
            clock_state,
            Arc::new(NativeInputConnector),
            NATIVE_INPUT_RECONNECT_INTERVAL,
        )
    }

    pub(crate) fn connect_with_clock_state_and_tap_internal(
        port_id_to_open: &str,
        clock_state: Option<Arc<MidiClockState>>,
        connector: Arc<dyn InputConnector>,
        retry_interval: Duration,
    ) -> Result<(Self, InputEventTap), MidiError> {
        let (tap_sender, tap_receiver) = mpsc::sync_channel(TAP_QUEUE_CAPACITY);
        let tap_dropped = Arc::new(AtomicU64::new(0));
        let monitor = Self::connect_internal(
            port_id_to_open,
            clock_state,
            Some(tap_sender),
            Some(Arc::clone(&tap_dropped)),
            connector,
            retry_interval,
        )?;
        Ok((
            monitor,
            InputEventTap {
                receiver: tap_receiver,
                dropped: tap_dropped,
            },
        ))
    }

    fn connect_internal(
        port_id_to_open: &str,
        clock_state: Option<Arc<MidiClockState>>,
        tap_sender: Option<mpsc::SyncSender<InputEvent>>,
        tap_dropped: Option<Arc<AtomicU64>>,
        connector: Arc<dyn InputConnector>,
        retry_interval: Duration,
    ) -> Result<Self, MidiError> {
        let (sender, receiver) = mpsc::sync_channel(INPUT_QUEUE_CAPACITY);
        let dropped = Arc::new(AtomicU64::new(0));
        let clock_stop = Arc::new(AtomicBool::new(false));
        let (clock_sender, clock_worker) = if let Some(state) = clock_state.as_ref() {
            let (clock_sender, clock_receiver) = mpsc::sync_channel(CLOCK_QUEUE_CAPACITY);
            let worker_stop = Arc::clone(&clock_stop);
            let worker_state = Arc::clone(state);
            let worker = thread::Builder::new()
                .name("liminal-midi-clock-input".into())
                .spawn(move || {
                    while !worker_stop.load(Ordering::Acquire) {
                        match clock_receiver.recv_timeout(Duration::from_millis(20)) {
                            Ok(event) => worker_state.consume(&event),
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                })
                .map_err(|error| MidiError::ThreadStart(error.to_string()))?;
            (Some(clock_sender), Some(worker))
        } else {
            (None, None)
        };
        let dispatch = InputDispatch::new(
            sender,
            Arc::clone(&dropped),
            clock_sender,
            clock_state.as_ref().map(Arc::clone),
            tap_sender,
            tap_dropped,
        );
        let reconnect = match ReconnectingInput::start(
            port_id_to_open.to_owned(),
            connector,
            dispatch,
            clock_state,
            retry_interval,
        ) {
            Ok(reconnect) => reconnect,
            Err(error) => {
                clock_stop.store(true, Ordering::Release);
                if let Some(worker) = clock_worker {
                    let _ = worker.join();
                }
                return Err(error);
            }
        };
        Ok(Self {
            reconnect,
            receiver,
            dropped,
            clock_stop,
            clock_worker,
        })
    }

    pub fn drain(&self, limit: usize) -> Result<Vec<InputEvent>, MidiError> {
        let mut events = Vec::with_capacity(limit.min(256));
        for _ in 0..limit {
            match self.receiver.try_recv() {
                Ok(event) => events.push(event),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    return Err(MidiError::InputQueueDisconnected);
                }
            }
        }
        Ok(events)
    }

    pub fn dropped_messages(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn connection_status(&self) -> InputConnectionStatus {
        self.reconnect
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl Drop for InputMonitor {
    fn drop(&mut self) {
        self.reconnect.stop.store(true, Ordering::Release);
        if let Some(worker) = self.reconnect.worker.take() {
            let _ = worker.join();
        }
        self.clock_stop.store(true, Ordering::Release);
        if let Some(worker) = self.clock_worker.take() {
            let _ = worker.join();
        }
    }
}
