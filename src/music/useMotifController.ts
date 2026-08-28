import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type {
  MotifCycle, MotifLaneRequest, ProjectSummary,
} from '../desktop/contracts';

type Options = {
  project: ProjectSummary | null;
  setProject: Dispatch<SetStateAction<ProjectSummary | null>>;
  trackId: number | null;
  patternId: number | null;
  cycle: number;
  refreshHistory: () => void;
  refreshSelectedTrack: () => void;
  setStatus: Dispatch<SetStateAction<string>>;
};

function commandRequest(request: MotifLaneRequest) {
  return {
    laneId: request.lane_id,
    name: request.name,
    trackId: request.track_id,
    patternId: request.pattern_id,
    anchorPitch: request.anchor_pitch,
    intervals: request.intervals,
    rhythm: request.rhythm,
    durations: request.durations,
    accents: request.accents,
    scaleRoot: request.scale_root,
    scalePitchClassMask: request.scale_pitch_class_mask,
    lowestNote: request.lowest_note,
    highestNote: request.highest_note,
    maximumLeap: request.maximum_leap,
    variations: request.variations,
    minimumIdentityMilli: request.minimum_identity_milli,
    recentHistoryCapacity: request.recent_history_capacity,
    recentHistoryPenalty: request.recent_history_penalty,
    seedOffset: request.seed_offset,
    channel: request.channel,
    enabled: request.enabled,
  };
}

export function useMotifController(options: Options) {
  const [preview, setPreview] = useState<MotifCycle | null>(null);
  const [error, setError] = useState('');
  const lane = useMemo(() => options.project?.motif_lanes.find(candidate =>
    candidate.track_id === options.trackId && candidate.pattern_id === options.patternId) ?? null,
  [options.project?.motif_lanes, options.trackId, options.patternId]);

  useEffect(() => {
    setPreview(null);
    setError('');
  }, [options.trackId, options.patternId, options.cycle]);

  const apply = async (request: MotifLaneRequest) => {
    try {
      const summary = await invoke<ProjectSummary>('upsert_motif_lane', {
        request: commandRequest(request),
      });
      options.setProject(summary);
      setPreview(null);
      setError('');
      options.refreshHistory();
      options.setStatus('motif identity and variation grammar updated');
    } catch (caught) {
      setError(String(caught));
      options.setStatus('motif configuration error');
    }
  };

  const resolvePreview = async () => {
    if (!lane) return;
    try {
      const result = await invoke<MotifCycle>('preview_motif_cycle', {
        laneId: lane.id,
        cycle: options.cycle,
      });
      setPreview(result);
      setError('');
      options.setStatus(`motif cycle ${options.cycle} resolved with identity diagnostics`);
    } catch (caught) {
      setPreview(null);
      setError(String(caught));
      options.setStatus('motif preview error');
    }
  };

  const freeze = async () => {
    if (!lane) return;
    try {
      const summary = await invoke<ProjectSummary>('freeze_motif_cycle', {
        laneId: lane.id,
        cycle: options.cycle,
      });
      options.setProject(summary);
      setPreview(null);
      setError('');
      options.refreshHistory();
      options.refreshSelectedTrack();
      options.setStatus('motif cycle frozen to editable notes; live lane disabled');
    } catch (caught) {
      setError(String(caught));
      options.setStatus('motif freeze error');
    }
  };

  return { lane, preview, error, apply, resolvePreview, freeze };
}