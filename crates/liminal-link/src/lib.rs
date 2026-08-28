use std::sync::Mutex;

use rusty_link::{AblLink, SessionState};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum LinkError {
    #[error("Link tempo must be finite and positive")]
    InvalidTempo,
    #[error("Link quantum must be finite and positive")]
    InvalidQuantum,
    #[error("Link session state is unavailable: {0}")]
    State(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinkSnapshot {
    pub enabled: bool,
    pub start_stop_sync: bool,
    pub peers: u64,
    pub tempo_bpm: f64,
    pub beat: f64,
    pub phase: f64,
    pub quantum: f64,
    pub is_playing: bool,
    pub clock_micros: i64,
    pub transport_change_micros: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LinkStartPlan {
    pub tempo_bpm: f64,
    pub delay_micros: u64,
    pub peers: u64,
    pub quantum: f64,
}

pub struct LinkController {
    link: AblLink,
    session: Mutex<SessionState>,
}

impl LinkController {
    pub fn new(initial_tempo_bpm: f64) -> Result<Self, LinkError> {
        validate_tempo(initial_tempo_bpm)?;
        Ok(Self {
            link: AblLink::new(initial_tempo_bpm),
            session: Mutex::new(SessionState::new()),
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.link.enable(enabled);
    }

    pub fn set_start_stop_sync(&self, enabled: bool) {
        self.link.enable_start_stop_sync(enabled);
    }

    pub fn snapshot(&self, quantum: f64) -> Result<LinkSnapshot, LinkError> {
        validate_quantum(quantum)?;
        let now = self.link.clock_micros();
        let mut session = self
            .session
            .lock()
            .map_err(|error| LinkError::State(error.to_string()))?;
        self.link.capture_app_session_state(&mut session);
        Ok(LinkSnapshot {
            enabled: self.link.is_enabled(),
            start_stop_sync: self.link.is_start_stop_sync_enabled(),
            peers: self.link.num_peers(),
            tempo_bpm: session.tempo(),
            beat: session.beat_at_time(now, quantum),
            phase: session.phase_at_time(now, quantum),
            quantum,
            is_playing: session.is_playing(),
            clock_micros: now,
            transport_change_micros: session.time_for_is_playing(),
        })
    }

    pub fn propose_tempo(&self, tempo_bpm: f64) -> Result<(), LinkError> {
        validate_tempo(tempo_bpm)?;
        let now = self.link.clock_micros();
        let mut session = self
            .session
            .lock()
            .map_err(|error| LinkError::State(error.to_string()))?;
        self.link.capture_app_session_state(&mut session);
        session.set_tempo(tempo_bpm, now);
        self.link.commit_app_session_state(&session);
        Ok(())
    }

    pub fn plan_quantized_start(&self, quantum: f64) -> Result<LinkStartPlan, LinkError> {
        validate_quantum(quantum)?;
        let now = self.link.clock_micros();
        let mut session = self
            .session
            .lock()
            .map_err(|error| LinkError::State(error.to_string()))?;
        self.link.capture_app_session_state(&mut session);
        session.request_beat_at_time(0.0, now, quantum);
        self.link.commit_app_session_state(&session);
        self.link.capture_app_session_state(&mut session);
        let target = session.time_at_beat(0.0, quantum);
        Ok(LinkStartPlan {
            tempo_bpm: session.tempo(),
            delay_micros: target.saturating_sub(now).max(0) as u64,
            peers: self.link.num_peers(),
            quantum,
        })
    }
    pub fn request_start(&self, quantum: f64) -> Result<LinkStartPlan, LinkError> {
        validate_quantum(quantum)?;
        let now = self.link.clock_micros();
        let mut session = self
            .session
            .lock()
            .map_err(|error| LinkError::State(error.to_string()))?;
        self.link.capture_app_session_state(&mut session);
        session.set_is_playing_and_request_beat_at_time(true, now, 0.0, quantum);
        self.link.commit_app_session_state(&session);
        self.link.capture_app_session_state(&mut session);
        let target = session.time_at_beat(0.0, quantum);
        Ok(LinkStartPlan {
            tempo_bpm: session.tempo(),
            delay_micros: target.saturating_sub(now).max(0) as u64,
            peers: self.link.num_peers(),
            quantum,
        })
    }

    pub fn request_stop(&self) -> Result<(), LinkError> {
        let now = self.link.clock_micros();
        let mut session = self
            .session
            .lock()
            .map_err(|error| LinkError::State(error.to_string()))?;
        self.link.capture_app_session_state(&mut session);
        session.set_is_playing(false, now);
        self.link.commit_app_session_state(&session);
        Ok(())
    }
}

fn validate_tempo(tempo_bpm: f64) -> Result<(), LinkError> {
    if tempo_bpm.is_finite() && tempo_bpm > 0.0 {
        Ok(())
    } else {
        Err(LinkError::InvalidTempo)
    }
}

fn validate_quantum(quantum: f64) -> Result<(), LinkError> {
    if quantum.is_finite() && quantum > 0.0 {
        Ok(())
    } else {
        Err(LinkError::InvalidQuantum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_local_session_exposes_tempo_phase_and_transport() {
        let controller = LinkController::new(123.0).unwrap();
        let snapshot = controller.snapshot(4.0).unwrap();
        assert!(!snapshot.enabled);
        assert_eq!(snapshot.peers, 0);
        assert!((snapshot.tempo_bpm - 123.0).abs() < f64::EPSILON);
        assert!((0.0..4.0).contains(&snapshot.phase));
        assert!(!snapshot.is_playing);
    }

    #[test]
    fn local_tempo_and_start_stop_intent_round_trip() {
        let controller = LinkController::new(120.0).unwrap();
        controller.propose_tempo(97.5).unwrap();
        assert!((controller.snapshot(4.0).unwrap().tempo_bpm - 97.5).abs() < f64::EPSILON);
        let plan = controller.request_start(4.0).unwrap();
        assert!((plan.tempo_bpm - 97.5).abs() < f64::EPSILON);
        assert!(controller.snapshot(4.0).unwrap().is_playing);
        controller.request_stop().unwrap();
        assert!(!controller.snapshot(4.0).unwrap().is_playing);
    }

    #[test]
    fn rejects_invalid_tempo_and_quantum() {
        assert!(matches!(
            LinkController::new(0.0),
            Err(LinkError::InvalidTempo)
        ));
        let controller = LinkController::new(120.0).unwrap();
        assert_eq!(controller.snapshot(0.0), Err(LinkError::InvalidQuantum));
    }
}
