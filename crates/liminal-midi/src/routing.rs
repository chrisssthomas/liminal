use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use liminal_core::Project;
use liminal_engine::{MessageKind, RenderedEvent};

use crate::panic;
use crate::port::MidiSink;
use crate::reconnect::{MidiSinkConnector, NativeSinkConnector, ReconnectManager, ReconnectResult};
use crate::{MidiError, PanicReport, RouteConnectionState, RouteStatus};

const NATIVE_RECONNECT_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) trait MidiRouter: Send {
    fn send_track(&mut self, track_index: usize, message: &[u8]) -> Result<(), MidiError>;
    fn send_clock(&mut self, message: &[u8]) -> Result<(), MidiError>;

    fn panic(&mut self) -> PanicReport {
        PanicReport::default()
    }

    fn poll_reconnect(&mut self) -> Vec<ReconnectedRoute> {
        Vec::new()
    }

    fn route_statuses(&self) -> Vec<RouteStatus> {
        Vec::new()
    }

    fn send_reconnected_clock(
        &mut self,
        _route: &ReconnectedRoute,
        message: &[u8],
    ) -> Result<(), MidiError> {
        self.send_clock(message)
    }
}

pub(crate) struct SingleSinkRouter {
    pub(crate) sink: Box<dyn MidiSink>,
}

impl MidiRouter for SingleSinkRouter {
    fn send_track(&mut self, _track_index: usize, message: &[u8]) -> Result<(), MidiError> {
        self.sink.send(message)
    }

    fn send_clock(&mut self, message: &[u8]) -> Result<(), MidiError> {
        self.sink.send(message)
    }

    fn panic(&mut self) -> PanicReport {
        panic::send_to_sink(self.sink.as_mut())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeRoutingPlan {
    pub(crate) destinations: Vec<String>,
    pub(crate) track_sinks: Vec<Option<usize>>,
    pub(crate) clock_sinks: Vec<usize>,
}

pub(crate) fn native_routing_plan(project: &Project) -> Result<NativeRoutingPlan, MidiError> {
    let active_destinations: BTreeSet<_> = project
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .map(|track| track.route.destination.clone())
        .collect();
    if active_destinations.is_empty() {
        return Err(MidiError::Render("no active track is available".into()));
    }
    if active_destinations
        .iter()
        .any(|destination| !destination.starts_with("output:"))
        || project
            .midi_clock_destination
            .as_ref()
            .is_some_and(|destination| !destination.starts_with("output:"))
    {
        return Err(MidiError::Render(
            "route every active track and MIDI Clock to native outputs before playback".into(),
        ));
    }
    let mut destinations: BTreeSet<_> = project
        .tracks
        .iter()
        .filter(|track| track.route.destination.starts_with("output:"))
        .map(|track| track.route.destination.clone())
        .collect();
    if let Some(clock_destination) = &project.midi_clock_destination {
        destinations.insert(clock_destination.clone());
    }
    let destinations: Vec<_> = destinations.into_iter().collect();
    let indices: BTreeMap<_, _> = destinations
        .iter()
        .enumerate()
        .map(|(index, destination)| (destination.clone(), index))
        .collect();
    let track_sinks: Vec<_> = project
        .tracks
        .iter()
        .map(|track| {
            if track.muted {
                None
            } else {
                indices.get(&track.route.destination).copied()
            }
        })
        .collect();
    let clock_sinks = match &project.midi_clock_destination {
        Some(destination) => vec![
            *indices
                .get(destination)
                .ok_or_else(|| MidiError::Render("MIDI Clock route is unavailable".into()))?,
        ],
        None => track_sinks
            .iter()
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
    };
    Ok(NativeRoutingPlan {
        destinations,
        track_sinks,
        clock_sinks,
    })
}

struct RoutedSink {
    sink: Option<Box<dyn MidiSink>>,
    status: RouteStatus,
    reconnect_requested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReconnectedRoute {
    sink_index: usize,
    pub(crate) destination: String,
    pub(crate) track_indices: Vec<usize>,
    pub(crate) carries_clock: bool,
}

pub(crate) struct NativeMidiRouter {
    sinks: Vec<RoutedSink>,
    pub(crate) track_sinks: Vec<Option<usize>>,
    pub(crate) clock_sinks: Vec<usize>,
    reconnect: ReconnectManager,
}

impl NativeMidiRouter {
    pub(crate) fn connect(project: &Project) -> Result<Self, MidiError> {
        Self::connect_with_connector(
            project,
            Arc::new(NativeSinkConnector),
            NATIVE_RECONNECT_INTERVAL,
        )
    }

    pub(crate) fn connect_with_connector(
        project: &Project,
        connector: Arc<dyn MidiSinkConnector>,
        retry_interval: Duration,
    ) -> Result<Self, MidiError> {
        let plan = native_routing_plan(project)?;
        let reconnect = ReconnectManager::start(Arc::clone(&connector), retry_interval)?;
        let mut sinks = Vec::with_capacity(plan.destinations.len());
        for (sink_index, destination) in plan.destinations.iter().enumerate() {
            match connector.connect(destination) {
                Ok(sink) => sinks.push(RoutedSink {
                    sink: Some(sink),
                    status: RouteStatus::connected(destination.clone()),
                    reconnect_requested: false,
                }),
                Err(error) => {
                    reconnect.request(sink_index, destination)?;
                    sinks.push(RoutedSink {
                        sink: None,
                        status: RouteStatus::reconnecting(destination.clone(), &error),
                        reconnect_requested: true,
                    });
                }
            }
        }
        Ok(Self {
            sinks,
            track_sinks: plan.track_sinks,
            clock_sinks: plan.clock_sinks,
            reconnect,
        })
    }

    fn send_sink(&mut self, sink_index: usize, message: &[u8]) -> Result<(), MidiError> {
        let Some(slot) = self.sinks.get_mut(sink_index) else {
            return Err(MidiError::Render(
                "MIDI routing plan is inconsistent".into(),
            ));
        };
        let Some(sink) = slot.sink.as_mut() else {
            slot.status.dropped_messages = slot.status.dropped_messages.saturating_add(1);
            return Err(MidiError::RouteDisconnected(
                slot.status.destination.clone(),
            ));
        };
        if let Err(error) = sink.send(message) {
            slot.sink = None;
            slot.status.state = RouteConnectionState::Reconnecting;
            slot.status.disconnects = slot.status.disconnects.saturating_add(1);
            slot.status.dropped_messages = slot.status.dropped_messages.saturating_add(1);
            slot.status.last_error = Some(error.to_string());
            if !slot.reconnect_requested {
                match self.reconnect.request(sink_index, &slot.status.destination) {
                    Ok(()) => slot.reconnect_requested = true,
                    Err(request_error) => {
                        slot.status.last_error = Some(request_error.to_string());
                        return Err(request_error);
                    }
                }
            }
            return Err(error);
        }
        Ok(())
    }

    fn apply_reconnect_results(&mut self) -> Vec<usize> {
        let mut reconnected = Vec::new();
        for result in self.reconnect.drain() {
            match result {
                ReconnectResult::Failed { sink_index, error } => {
                    if let Some(slot) = self.sinks.get_mut(sink_index) {
                        slot.status.reconnect_attempts =
                            slot.status.reconnect_attempts.saturating_add(1);
                        slot.status.last_error = Some(error.to_string());
                    }
                }
                ReconnectResult::Connected { sink_index, sink } => {
                    if let Some(slot) = self.sinks.get_mut(sink_index) {
                        slot.sink = Some(sink);
                        slot.reconnect_requested = false;
                        slot.status.state = RouteConnectionState::Connected;
                        slot.status.reconnect_attempts =
                            slot.status.reconnect_attempts.saturating_add(1);
                        slot.status.recoveries = slot.status.recoveries.saturating_add(1);
                        slot.status.last_error = None;
                        reconnected.push(sink_index);
                    }
                }
            }
        }
        reconnected
    }
}

impl MidiRouter for NativeMidiRouter {
    fn send_track(&mut self, track_index: usize, message: &[u8]) -> Result<(), MidiError> {
        let sink_index = self
            .track_sinks
            .get(track_index)
            .and_then(|index| *index)
            .ok_or_else(|| {
                MidiError::Render(format!(
                    "track index {track_index} has no active MIDI route"
                ))
            })?;
        self.send_sink(sink_index, message)
    }

    fn send_clock(&mut self, message: &[u8]) -> Result<(), MidiError> {
        let mut first_error = None;
        for index in 0..self.clock_sinks.len() {
            let sink_index = self.clock_sinks[index];
            if let Err(error) = self.send_sink(sink_index, message)
                && first_error.is_none()
            {
                first_error = Some(error);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn panic(&mut self) -> PanicReport {
        let mut combined = PanicReport::default();
        for sink_index in 0..self.sinks.len() {
            let mut route = PanicReport {
                routes_attempted: 1,
                ..PanicReport::default()
            };
            for message in panic::messages() {
                match self.send_sink(sink_index, &message) {
                    Ok(()) => {
                        route.messages_sent = route.messages_sent.saturating_add(1);
                    }
                    Err(error) => {
                        route.failures.push(error);
                        break;
                    }
                }
            }
            if route.failures.is_empty() {
                route.routes_reached = 1;
            }
            panic::merge(&mut combined, route);
        }
        combined
    }

    fn poll_reconnect(&mut self) -> Vec<ReconnectedRoute> {
        self.apply_reconnect_results()
            .into_iter()
            .filter_map(|sink_index| {
                self.sinks.get(sink_index).map(|slot| ReconnectedRoute {
                    sink_index,
                    destination: slot.status.destination.clone(),
                    track_indices: self
                        .track_sinks
                        .iter()
                        .enumerate()
                        .filter_map(|(track_index, route)| {
                            (*route == Some(sink_index)).then_some(track_index)
                        })
                        .collect(),
                    carries_clock: self.clock_sinks.contains(&sink_index),
                })
            })
            .collect()
    }

    fn route_statuses(&self) -> Vec<RouteStatus> {
        self.sinks.iter().map(|slot| slot.status.clone()).collect()
    }

    fn send_reconnected_clock(
        &mut self,
        route: &ReconnectedRoute,
        message: &[u8],
    ) -> Result<(), MidiError> {
        self.send_sink(route.sink_index, message)
    }
}

#[derive(Debug, Default)]
pub(crate) struct ActiveNoteTracker {
    pub(crate) active: BTreeSet<(usize, u8, u8)>,
}

impl ActiveNoteTracker {
    pub(crate) fn dispatch(
        &mut self,
        router: &mut dyn MidiRouter,
        event: &RenderedEvent,
    ) -> Result<(), MidiError> {
        let message = event_message(event);
        router.send_track(event.track_index, message.as_slice())?;
        match event.kind {
            MessageKind::NoteOn if event.data2 > 0 => {
                self.active
                    .insert((event.track_index, event.channel, event.data1));
            }
            MessageKind::NoteOn | MessageKind::NoteOff => {
                self.active
                    .remove(&(event.track_index, event.channel, event.data1));
            }
            MessageKind::PolyPressure
            | MessageKind::ControlChange
            | MessageKind::ProgramChange
            | MessageKind::ChannelPressure
            | MessageKind::PitchBend => {}
        }
        Ok(())
    }

    pub(crate) fn recover(&mut self, router: &mut dyn MidiRouter) -> Vec<MidiError> {
        self.recover_matching(router, |_| true)
    }

    pub(crate) fn recover_tracks(
        &mut self,
        router: &mut dyn MidiRouter,
        track_indices: &[usize],
    ) -> Vec<MidiError> {
        let tracks = track_indices.iter().copied().collect::<BTreeSet<_>>();
        self.recover_matching(router, |track_index| tracks.contains(&track_index))
    }

    pub(crate) fn has_active_tracks(&self, track_indices: &[usize]) -> bool {
        self.active
            .iter()
            .any(|(track_index, _, _)| track_indices.contains(track_index))
    }

    fn recover_matching(
        &mut self,
        router: &mut dyn MidiRouter,
        include_track: impl Fn(usize) -> bool,
    ) -> Vec<MidiError> {
        let active = self
            .active
            .iter()
            .copied()
            .filter(|(track_index, _, _)| include_track(*track_index))
            .collect::<Vec<_>>();
        let routes_and_channels = active
            .iter()
            .map(|(track_index, channel, _)| (*track_index, *channel))
            .collect::<BTreeSet<_>>();
        let mut failures = Vec::new();

        for (track_index, channel, pitch) in active {
            match router.send_track(track_index, &[0x80 | channel, pitch, 0]) {
                Ok(()) => {
                    self.active.remove(&(track_index, channel, pitch));
                }
                Err(error) => failures.push(error),
            }
        }
        for (track_index, channel) in routes_and_channels {
            if let Err(error) = router.send_track(track_index, &[0xB0 | channel, 123, 0]) {
                failures.push(error);
            }
        }
        failures
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EncodedMessage {
    pub(crate) bytes: [u8; 3],
    pub(crate) len: u8,
}

impl EncodedMessage {
    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len)]
    }
}

pub(crate) fn event_message(event: &RenderedEvent) -> EncodedMessage {
    let (status, len) = match event.kind {
        MessageKind::NoteOff => (0x80, 3),
        MessageKind::NoteOn => (0x90, 3),
        MessageKind::PolyPressure => (0xA0, 3),
        MessageKind::ControlChange => (0xB0, 3),
        MessageKind::ProgramChange => (0xC0, 2),
        MessageKind::ChannelPressure => (0xD0, 2),
        MessageKind::PitchBend => (0xE0, 3),
    };
    EncodedMessage {
        bytes: [status | event.channel, event.data1, event.data2],
        len,
    }
}
