use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::{MidiError, MidiSink, NativeMidiSink};

const COMMAND_CAPACITY: usize = 256;
const RESULT_CAPACITY: usize = 256;
const WORKER_POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteConnectionState {
    Connected,
    Reconnecting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteStatus {
    pub destination: String,
    pub state: RouteConnectionState,
    pub disconnects: u64,
    pub reconnect_attempts: u64,
    pub recoveries: u64,
    pub dropped_messages: u64,
    pub last_error: Option<String>,
}

impl RouteStatus {
    pub(crate) fn connected(destination: String) -> Self {
        Self {
            destination,
            state: RouteConnectionState::Connected,
            disconnects: 0,
            reconnect_attempts: 0,
            recoveries: 0,
            dropped_messages: 0,
            last_error: None,
        }
    }

    pub(crate) fn reconnecting(destination: String, error: &MidiError) -> Self {
        Self {
            destination,
            state: RouteConnectionState::Reconnecting,
            disconnects: 0,
            reconnect_attempts: 0,
            recoveries: 0,
            dropped_messages: 0,
            last_error: Some(error.to_string()),
        }
    }
}

pub(crate) trait MidiSinkConnector: Send + Sync + 'static {
    fn connect(&self, destination: &str) -> Result<Box<dyn MidiSink>, MidiError>;
}

pub(crate) struct NativeSinkConnector;

impl MidiSinkConnector for NativeSinkConnector {
    fn connect(&self, destination: &str) -> Result<Box<dyn MidiSink>, MidiError> {
        NativeMidiSink::connect(destination).map(|sink| Box::new(sink) as Box<dyn MidiSink>)
    }
}

enum ReconnectCommand {
    Reconnect {
        sink_index: usize,
        destination: String,
    },
    Shutdown,
}

pub(crate) enum ReconnectResult {
    Failed {
        sink_index: usize,
        error: MidiError,
    },
    Connected {
        sink_index: usize,
        sink: Box<dyn MidiSink>,
    },
}

pub(crate) struct ReconnectManager {
    commands: SyncSender<ReconnectCommand>,
    results: Receiver<ReconnectResult>,
    worker: Option<JoinHandle<()>>,
}

impl ReconnectManager {
    pub(crate) fn start(
        connector: Arc<dyn MidiSinkConnector>,
        retry_interval: Duration,
    ) -> Result<Self, MidiError> {
        let (commands, command_receiver) = mpsc::sync_channel(COMMAND_CAPACITY);
        let (result_sender, results) = mpsc::sync_channel(RESULT_CAPACITY);
        let worker = thread::Builder::new()
            .name("liminal-midi-reconnect".into())
            .spawn(move || {
                reconnect_worker(
                    connector,
                    retry_interval.max(Duration::from_millis(10)),
                    command_receiver,
                    result_sender,
                );
            })
            .map_err(|error| MidiError::ThreadStart(error.to_string()))?;
        Ok(Self {
            commands,
            results,
            worker: Some(worker),
        })
    }

    pub(crate) fn request(&self, sink_index: usize, destination: &str) -> Result<(), MidiError> {
        self.commands
            .try_send(ReconnectCommand::Reconnect {
                sink_index,
                destination: destination.to_owned(),
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => MidiError::ReconnectQueueFull,
                TrySendError::Disconnected(_) => MidiError::ReconnectQueueDisconnected,
            })
    }

    pub(crate) fn drain(&self) -> Vec<ReconnectResult> {
        let mut results = Vec::new();
        while let Ok(result) = self.results.try_recv() {
            results.push(result);
        }
        results
    }
}

impl Drop for ReconnectManager {
    fn drop(&mut self) {
        let _ = self.commands.try_send(ReconnectCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct ReconnectJob {
    destination: String,
    next_attempt: Instant,
}

fn reconnect_worker(
    connector: Arc<dyn MidiSinkConnector>,
    retry_interval: Duration,
    commands: Receiver<ReconnectCommand>,
    results: SyncSender<ReconnectResult>,
) {
    let mut jobs = BTreeMap::<usize, ReconnectJob>::new();
    loop {
        if jobs.is_empty() {
            match commands.recv() {
                Ok(ReconnectCommand::Reconnect {
                    sink_index,
                    destination,
                }) => {
                    jobs.insert(
                        sink_index,
                        ReconnectJob {
                            destination,
                            next_attempt: Instant::now(),
                        },
                    );
                }
                Ok(ReconnectCommand::Shutdown) | Err(_) => return,
            }
        }

        loop {
            match commands.try_recv() {
                Ok(ReconnectCommand::Reconnect {
                    sink_index,
                    destination,
                }) => {
                    jobs.entry(sink_index).or_insert(ReconnectJob {
                        destination,
                        next_attempt: Instant::now(),
                    });
                }
                Ok(ReconnectCommand::Shutdown) | Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => break,
            }
        }

        let now = Instant::now();
        let due = jobs
            .iter()
            .filter_map(|(index, job)| (job.next_attempt <= now).then_some(*index))
            .collect::<Vec<_>>();
        for sink_index in due {
            let Some(job) = jobs.get_mut(&sink_index) else {
                continue;
            };
            match connector.connect(&job.destination) {
                Ok(sink) => {
                    if results
                        .try_send(ReconnectResult::Connected { sink_index, sink })
                        .is_ok()
                    {
                        jobs.remove(&sink_index);
                    } else {
                        job.next_attempt = Instant::now() + WORKER_POLL;
                    }
                }
                Err(error) => {
                    let _ = results.try_send(ReconnectResult::Failed { sink_index, error });
                    job.next_attempt = Instant::now() + retry_interval;
                }
            }
        }

        if jobs.is_empty() {
            continue;
        }

        match commands.recv_timeout(WORKER_POLL) {
            Ok(ReconnectCommand::Reconnect {
                sink_index,
                destination,
            }) => {
                jobs.entry(sink_index).or_insert(ReconnectJob {
                    destination,
                    next_attempt: Instant::now(),
                });
            }
            Ok(ReconnectCommand::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}
