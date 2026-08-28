use serde::Serialize;

use crate::{MidiError, MidiSink, PortDirection, PortInfo};

pub const MANAGED_VIRTUAL_OUTPUT_ID: &str = "output:LIMINAL To Live:managed";
pub const MANAGED_VIRTUAL_OUTPUT_NAME: &str = "LIMINAL To Live";
pub const MIDI_SERVICES_RUNTIME_URL: &str = "https://github.com/microsoft/MIDI/releases/tag/rc-4";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ManagedVirtualPortState {
    Ready,
    Initializing,
    UnsupportedPlatform,
    RuntimeMissing,
    ServiceUnavailable,
    TransportUnavailable,
    CreationFailed,
    ConnectionFailed,
    SendFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManagedVirtualPortStatus {
    pub id: String,
    pub name: String,
    pub state: ManagedVirtualPortState,
    pub client_endpoint_id: Option<String>,
    pub detail: String,
    pub runtime_download_url: String,
}

impl ManagedVirtualPortStatus {
    fn unavailable(state: ManagedVirtualPortState, detail: impl Into<String>) -> Self {
        Self {
            id: MANAGED_VIRTUAL_OUTPUT_ID.into(),
            name: MANAGED_VIRTUAL_OUTPUT_NAME.into(),
            state,
            client_endpoint_id: None,
            detail: detail.into(),
            runtime_download_url: MIDI_SERVICES_RUNTIME_URL.into(),
        }
    }

    pub fn is_ready(&self) -> bool {
        self.state == ManagedVirtualPortState::Ready
    }

    pub fn port_info(&self) -> Option<PortInfo> {
        self.is_ready().then(|| PortInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            direction: PortDirection::Output,
        })
    }

    fn initializing(detail: impl Into<String>) -> Self {
        Self::unavailable(ManagedVirtualPortState::Initializing, detail)
    }
}

pub fn is_managed_virtual_output(destination: &str) -> bool {
    destination == MANAGED_VIRTUAL_OUTPUT_ID
}

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::{CStr, c_char, c_void};
    use std::ptr::NonNull;
    use std::sync::{Mutex, OnceLock};

    use super::*;

    const ERROR_CAPACITY: usize = 1024;
    const VALUE_CAPACITY: usize = 2048;

    const RUNTIME_MISSING: i32 = 1;
    const SERVICE_UNAVAILABLE: i32 = 2;
    const TRANSPORT_UNAVAILABLE: i32 = 3;
    const CONNECTION_FAILED: i32 = 5;
    const SEND_FAILED: i32 = 6;

    unsafe extern "C" {
        fn liminal_virtual_midi_create(
            handle: *mut *mut c_void,
            error: *mut c_char,
            error_capacity: usize,
        ) -> i32;
        fn liminal_virtual_midi_destroy(handle: *mut c_void);
        fn liminal_virtual_midi_send(
            handle: *mut c_void,
            message: *const u8,
            message_length: usize,
            error: *mut c_char,
            error_capacity: usize,
        ) -> i32;
        fn liminal_virtual_midi_client_endpoint_id(
            handle: *mut c_void,
            value: *mut c_char,
            value_capacity: usize,
        ) -> i32;
    }

    struct VirtualPortHandle(NonNull<c_void>);

    // The C++ bridge serializes sends and owns the WinRT worker thread.
    unsafe impl Send for VirtualPortHandle {}
    unsafe impl Sync for VirtualPortHandle {}

    impl Drop for VirtualPortHandle {
        fn drop(&mut self) {
            // SAFETY: the pointer was returned by liminal_virtual_midi_create and is owned here.
            unsafe { liminal_virtual_midi_destroy(self.0.as_ptr()) };
        }
    }

    struct Initialization {
        handle: Option<VirtualPortHandle>,
        status: ManagedVirtualPortStatus,
    }

    static PORT: OnceLock<Mutex<Initialization>> = OnceLock::new();

    fn ffi_text(buffer: &[c_char]) -> String {
        // SAFETY: all bridge functions always terminate non-empty output buffers.
        unsafe { CStr::from_ptr(buffer.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    }

    fn state_for_result(result: i32) -> ManagedVirtualPortState {
        match result {
            RUNTIME_MISSING => ManagedVirtualPortState::RuntimeMissing,
            SERVICE_UNAVAILABLE => ManagedVirtualPortState::ServiceUnavailable,
            TRANSPORT_UNAVAILABLE => ManagedVirtualPortState::TransportUnavailable,
            CONNECTION_FAILED => ManagedVirtualPortState::ConnectionFailed,
            SEND_FAILED => ManagedVirtualPortState::SendFailed,
            _ => ManagedVirtualPortState::CreationFailed,
        }
    }

    fn initialize() -> Initialization {
        let mut handle = std::ptr::null_mut();
        let mut error = [0 as c_char; ERROR_CAPACITY];
        // SAFETY: all buffers are writable for the supplied capacities and handle is an out pointer.
        let result =
            unsafe { liminal_virtual_midi_create(&mut handle, error.as_mut_ptr(), error.len()) };
        let Some(handle) = NonNull::new(handle) else {
            let detail = ffi_text(&error);
            return Initialization {
                handle: None,
                status: ManagedVirtualPortStatus::unavailable(
                    state_for_result(result),
                    if detail.is_empty() {
                        "Windows MIDI Services did not create the LIMINAL endpoint".into()
                    } else {
                        detail
                    },
                ),
            };
        };
        let handle = VirtualPortHandle(handle);
        let mut client_id = [0 as c_char; VALUE_CAPACITY];
        // SAFETY: the bridge handle is live and the output buffer is writable.
        let client_result = unsafe {
            liminal_virtual_midi_client_endpoint_id(
                handle.0.as_ptr(),
                client_id.as_mut_ptr(),
                client_id.len(),
            )
        };
        if client_result != 0 {
            return Initialization {
                handle: None,
                status: ManagedVirtualPortStatus::unavailable(
                    state_for_result(client_result),
                    "The LIMINAL endpoint was created without a client endpoint",
                ),
            };
        }
        Initialization {
            handle: Some(handle),
            status: ManagedVirtualPortStatus {
                id: MANAGED_VIRTUAL_OUTPUT_ID.into(),
                name: MANAGED_VIRTUAL_OUTPUT_NAME.into(),
                state: ManagedVirtualPortState::Ready,
                client_endpoint_id: Some(ffi_text(&client_id)),
                detail: "App-owned Windows MIDI Services endpoint is online".into(),
                runtime_download_url: MIDI_SERVICES_RUNTIME_URL.into(),
            },
        }
    }

    fn port() -> &'static Mutex<Initialization> {
        PORT.get_or_init(|| Mutex::new(initialize()))
    }

    pub(super) fn status() -> ManagedVirtualPortStatus {
        let Some(port) = PORT.get() else {
            return ManagedVirtualPortStatus::initializing(
                "The LIMINAL endpoint will initialize in the background",
            );
        };
        port.try_lock().map_or_else(
            |_| {
                ManagedVirtualPortStatus::initializing(
                    "Windows MIDI Services endpoint initialization is still running",
                )
            },
            |initialization| initialization.status.clone(),
        )
    }

    pub(super) fn connect_status() -> ManagedVirtualPortStatus {
        let mut initialization = port()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if initialization.handle.is_none() {
            *initialization = initialize();
        }
        initialization.status.clone()
    }

    pub(super) fn shutdown() {
        if let Some(port) = PORT.get() {
            // Never keep application shutdown waiting on a stuck Windows MIDI Services call.
            if let Ok(mut initialization) = port.try_lock() {
                initialization.handle = None;
            }
        }
    }

    pub(super) fn send(message: &[u8]) -> Result<(), MidiError> {
        let mut initialization = port()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(handle) = initialization.handle.as_ref() else {
            return Err(MidiError::Connection(initialization.status.detail.clone()));
        };
        let mut error = [0 as c_char; ERROR_CAPACITY];
        // SAFETY: the handle is process-owned and the input/output slices remain live for the call.
        let result = unsafe {
            liminal_virtual_midi_send(
                handle.0.as_ptr(),
                message.as_ptr(),
                message.len(),
                error.as_mut_ptr(),
                error.len(),
            )
        };
        if result == 0 {
            return Ok(());
        }

        let detail = ffi_text(&error);
        let detail = if detail.is_empty() {
            format!("Windows MIDI Services send failed with code {result}")
        } else {
            detail
        };
        if matches!(result, CONNECTION_FAILED | SEND_FAILED) {
            initialization.status =
                ManagedVirtualPortStatus::unavailable(state_for_result(result), detail.clone());
            initialization.handle = None;
        }
        Err(MidiError::Send(detail))
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use super::*;

    pub(super) fn status() -> ManagedVirtualPortStatus {
        ManagedVirtualPortStatus::unavailable(
            ManagedVirtualPortState::UnsupportedPlatform,
            "The managed LIMINAL virtual endpoint is available only in the native Windows build",
        )
    }

    pub(super) fn connect_status() -> ManagedVirtualPortStatus {
        status()
    }

    pub(super) fn shutdown() {}

    pub(super) fn send(_message: &[u8]) -> Result<(), MidiError> {
        Err(MidiError::Connection(
            "the managed LIMINAL virtual endpoint is available only on Windows".into(),
        ))
    }
}

pub fn managed_virtual_port_status() -> ManagedVirtualPortStatus {
    platform::status()
}

pub fn refresh_managed_virtual_port_status() -> ManagedVirtualPortStatus {
    platform::connect_status()
}

pub fn shutdown_managed_virtual_port() {
    platform::shutdown();
}

pub struct ManagedVirtualMidiSink;

impl ManagedVirtualMidiSink {
    pub fn connect() -> Result<Self, MidiError> {
        let status = platform::connect_status();
        if status.is_ready() {
            Ok(Self)
        } else {
            Err(MidiError::Connection(status.detail))
        }
    }
}

impl MidiSink for ManagedVirtualMidiSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        platform::send(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_destination_identity_is_exact() {
        assert!(is_managed_virtual_output(MANAGED_VIRTUAL_OUTPUT_ID));
        assert!(!is_managed_virtual_output("output:LIMINAL To Live:0"));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn non_windows_status_is_explicit_and_not_routable() {
        let status = platform::connect_status();
        assert_eq!(status.state, ManagedVirtualPortState::UnsupportedPlatform);
        assert!(status.port_info().is_none());
        assert_eq!(refresh_managed_virtual_port_status(), status);
    }
}
