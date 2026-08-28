mod clock;
mod diagnostics;
mod error;
mod input;
mod panic;
mod playback;
mod port;
mod reconnect;
mod routing;
mod virtual_port;

pub use clock::{InputEvent, MidiClockSnapshot, MidiClockState, MidiClockTransport};
pub use diagnostics::{
    MacroMovementReport, PanicReport, PendingSceneStatus, PlaybackDiagnostic, PlaybackLiveStatus,
    PlaybackReport, SceneLaunchReport, TimingSummary, TrackMuteReport, summarize_timing,
};
pub use error::MidiError;
pub use input::{InputConnectionStatus, InputEventTap, InputMonitor};
pub use panic::panic_project;
pub use playback::PlaybackSession;
pub use port::{MidiSink, NativeMidiSink, PortDirection, PortInfo, list_inputs, list_outputs};
pub use reconnect::{RouteConnectionState, RouteStatus};
pub use virtual_port::{
    MANAGED_VIRTUAL_OUTPUT_ID, MANAGED_VIRTUAL_OUTPUT_NAME, ManagedVirtualPortState,
    ManagedVirtualPortStatus, is_managed_virtual_output, managed_virtual_port_status,
    refresh_managed_virtual_port_status, shutdown_managed_virtual_port,
};

#[cfg(test)]
mod initial_outage_tests;
#[cfg(test)]
mod input_reconnect_tests;
#[cfg(test)]
mod panic_route_tests;
#[cfg(test)]
mod panic_tests;
#[cfg(test)]
mod tests;
