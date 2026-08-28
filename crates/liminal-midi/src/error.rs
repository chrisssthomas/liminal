use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize)]
pub enum MidiError {
    #[error("MIDI access failed: {0}")]
    Access(String),
    #[error("MIDI port is unavailable: {0}")]
    PortUnavailable(String),
    #[error("MIDI connection failed: {0}")]
    Connection(String),
    #[error("MIDI send failed: {0}")]
    Send(String),
    #[error("MIDI route is reconnecting: {0}")]
    RouteDisconnected(String),
    #[error("MIDI reconnect command queue is full")]
    ReconnectQueueFull,
    #[error("MIDI reconnect worker is unavailable")]
    ReconnectQueueDisconnected,
    #[error("MIDI input queue is disconnected")]
    InputQueueDisconnected,
    #[error("playback worker failed to start: {0}")]
    ThreadStart(String),
    #[error("playback worker panicked")]
    ThreadPanicked,
    #[error("project cannot be rendered: {0}")]
    Render(String),
    #[error("playback command queue is full")]
    CommandQueueFull,
    #[error("playback command queue is disconnected")]
    CommandQueueDisconnected,
    #[error("playback command response timed out")]
    CommandResponseTimeout,
}
