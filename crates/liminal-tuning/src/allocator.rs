use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

use crate::TuningOutputMode;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChannelAllocationError {
    #[error("tuning output mode has no valid MIDI channels")]
    NoChannels,
    #[error("voice {0} is already allocated")]
    DuplicateVoice(u64),
    #[error("all {capacity} tuning channels are active")]
    CapacityExceeded { capacity: usize },
}

#[derive(Debug, Clone)]
pub struct ChannelAllocator {
    channels: Vec<u8>,
    free: BTreeSet<u8>,
    active: BTreeMap<u64, u8>,
}

impl ChannelAllocator {
    pub fn new(
        mode: &TuningOutputMode,
        fallback_channel: u8,
    ) -> Result<Self, ChannelAllocationError> {
        let channels = mode.channels(fallback_channel);
        if channels.is_empty() {
            return Err(ChannelAllocationError::NoChannels);
        }
        let free = channels.iter().copied().collect();
        Ok(Self {
            channels,
            free,
            active: BTreeMap::new(),
        })
    }

    pub fn allocate(&mut self, voice_id: u64) -> Result<u8, ChannelAllocationError> {
        if self.active.contains_key(&voice_id) {
            return Err(ChannelAllocationError::DuplicateVoice(voice_id));
        }
        let channel = self
            .channels
            .iter()
            .copied()
            .find(|channel| self.free.contains(channel))
            .ok_or(ChannelAllocationError::CapacityExceeded {
                capacity: self.channels.len(),
            })?;
        self.free.remove(&channel);
        self.active.insert(voice_id, channel);
        Ok(channel)
    }

    pub fn release(&mut self, voice_id: u64) -> Option<u8> {
        let channel = self.active.remove(&voice_id)?;
        self.free.insert(channel);
        Some(channel)
    }

    pub fn channel_for(&self, voice_id: u64) -> Option<u8> {
        self.active.get(&voice_id).copied()
    }

    pub fn capacity(&self) -> usize {
        self.channels.len()
    }

    pub fn active_voice_count(&self) -> usize {
        self.active.len()
    }
}
