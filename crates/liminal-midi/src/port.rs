use std::collections::BTreeMap;

use midir::{MidiInput, MidiOutput, MidiOutputConnection};
use serde::Serialize;

use crate::MidiError;
use crate::virtual_port::{
    ManagedVirtualMidiSink, is_managed_virtual_output, managed_virtual_port_status,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PortInfo {
    pub id: String,
    pub name: String,
    pub direction: PortDirection,
}

pub fn list_outputs() -> Result<Vec<PortInfo>, MidiError> {
    let output = MidiOutput::new("LIMINAL port discovery")
        .map_err(|error| MidiError::Access(error.to_string()))?;
    let mut ports = enumerate_output_ports(&output)?;
    if let Some(managed) = managed_virtual_port_status().port_info() {
        ports.insert(0, managed);
    }
    Ok(ports)
}

pub fn list_inputs() -> Result<Vec<PortInfo>, MidiError> {
    let input = MidiInput::new("LIMINAL port discovery")
        .map_err(|error| MidiError::Access(error.to_string()))?;
    enumerate_input_ports(&input)
}

pub(crate) fn port_id(direction: PortDirection, name: &str, occurrence: usize) -> String {
    let direction = match direction {
        PortDirection::Input => "input",
        PortDirection::Output => "output",
    };
    format!("{direction}:{name}:{occurrence}")
}

fn enumerate_output_ports(output: &MidiOutput) -> Result<Vec<PortInfo>, MidiError> {
    let mut occurrences = BTreeMap::<String, usize>::new();
    output
        .ports()
        .into_iter()
        .map(|port| {
            let name = output
                .port_name(&port)
                .map_err(|error| MidiError::Access(error.to_string()))?;
            let occurrence = occurrences.entry(name.clone()).or_default();
            let info = PortInfo {
                id: port_id(PortDirection::Output, &name, *occurrence),
                name,
                direction: PortDirection::Output,
            };
            *occurrence += 1;
            Ok(info)
        })
        .collect()
}

pub(crate) fn enumerate_input_ports(input: &MidiInput) -> Result<Vec<PortInfo>, MidiError> {
    let mut occurrences = BTreeMap::<String, usize>::new();
    input
        .ports()
        .into_iter()
        .map(|port| {
            let name = input
                .port_name(&port)
                .map_err(|error| MidiError::Access(error.to_string()))?;
            let occurrence = occurrences.entry(name.clone()).or_default();
            let info = PortInfo {
                id: port_id(PortDirection::Input, &name, *occurrence),
                name,
                direction: PortDirection::Input,
            };
            *occurrence += 1;
            Ok(info)
        })
        .collect()
}

pub trait MidiSink: Send {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError>;
}

enum MidiOutputBackend {
    Native(MidiOutputConnection),
    Managed(ManagedVirtualMidiSink),
}

pub struct NativeMidiSink {
    connection: MidiOutputBackend,
}

impl NativeMidiSink {
    pub fn connect(port_id_to_open: &str) -> Result<Self, MidiError> {
        if is_managed_virtual_output(port_id_to_open) {
            return ManagedVirtualMidiSink::connect().map(|connection| Self {
                connection: MidiOutputBackend::Managed(connection),
            });
        }
        let output = MidiOutput::new("LIMINAL output")
            .map_err(|error| MidiError::Access(error.to_string()))?;
        let ports = output.ports();
        let infos = enumerate_output_ports(&output)?;
        let Some((port, info)) = ports
            .into_iter()
            .zip(infos)
            .find(|(_, info)| info.id == port_id_to_open)
        else {
            return Err(MidiError::PortUnavailable(port_id_to_open.to_owned()));
        };
        let connection = output
            .connect(&port, &format!("LIMINAL -> {}", info.name))
            .map_err(|error| MidiError::Connection(error.to_string()))?;
        Ok(Self {
            connection: MidiOutputBackend::Native(connection),
        })
    }
}

impl MidiSink for NativeMidiSink {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiError> {
        match &mut self.connection {
            MidiOutputBackend::Native(connection) => connection
                .send(message)
                .map_err(|error| MidiError::Send(error.to_string())),
            MidiOutputBackend::Managed(connection) => connection.send(message),
        }
    }
}
