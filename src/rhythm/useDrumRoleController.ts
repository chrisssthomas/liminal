import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type {
  DrumRoleCycle, DrumRoleLaneRequest, ProjectSummary,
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

function commandRequest(request: DrumRoleLaneRequest) {
  return {
    laneId: request.lane_id,
    name: request.name,
    trackId: request.track_id,
    patternId: request.pattern_id,
    role: request.role,
    pitch: request.pitch,
    channel: request.channel,
    allowedSubdivisions: request.allowed_subdivisions,
    metricalAccents: request.metrical_accents.map(accent => ({
      position: accent.position,
      strengthMilli: accent.strength_milli,
    })),
    allowTuplets: request.allow_tuplets,
    minimumOnsets: request.minimum_onsets,
    maximumOnsets: request.maximum_onsets,
    desiredDensityMilli: request.desired_density_milli,
    syncopationMilli: request.syncopation_milli,
    regularityMilli: request.regularity_milli,
    burstinessMilli: request.burstiness_milli,
    restPreferenceMilli: request.rest_preference_milli,
    phraseCycles: request.phrase_cycles,
    minimumVelocity: request.minimum_velocity,
    maximumVelocity: request.maximum_velocity,
    duration: request.duration,
    ratchetMaximum: request.ratchet_maximum,
    seedOffset: request.seed_offset,
    enabled: request.enabled,
  };
}

export function useDrumRoleController(options: Options) {
  const [selectedLaneId, setSelectedLaneId] = useState<number | null>(null);
  const [preview, setPreview] = useState<DrumRoleCycle | null>(null);
  const [error, setError] = useState('');
  const lanes = useMemo(() => options.project?.drum_role_lanes.filter(lane =>
    lane.track_id === options.trackId && lane.pattern_id === options.patternId) ?? [],
  [options.project?.drum_role_lanes, options.trackId, options.patternId]);
  const lane = lanes.find(candidate => candidate.id === selectedLaneId) ?? null;

  useEffect(() => {
    setSelectedLaneId(current => lanes.some(candidate => candidate.id === current)
      ? current : (lanes[0]?.id ?? null));
  }, [lanes]);

  useEffect(() => {
    setPreview(null);
    setError('');
  }, [options.trackId, options.patternId, options.cycle, selectedLaneId]);

  const apply = async (request: DrumRoleLaneRequest) => {
    try {
      const summary = await invoke<ProjectSummary>('upsert_drum_role_lane', {
        request: commandRequest(request),
      });
      options.setProject(summary);
      const matching = summary.drum_role_lanes.filter(candidate =>
        candidate.track_id === request.track_id && candidate.pattern_id === request.pattern_id);
      setSelectedLaneId(request.lane_id ?? matching.at(-1)?.id ?? null);
      setPreview(null);
      setError('');
      options.refreshHistory();
      options.setStatus('role-aware rhythm constraints updated');
    } catch (caught) {
      setError(String(caught));
      options.setStatus('drum-role configuration error');
    }
  };

  const resolvePreview = async () => {
    if (!lane) return;
    try {
      const result = await invoke<DrumRoleCycle>('preview_drum_role_cycle', {
        laneId: lane.id,
        cycle: options.cycle,
      });
      setPreview(result);
      setError('');
      options.setStatus(`drum-role cycle ${options.cycle} resolved with candidate diagnostics`);
    } catch (caught) {
      setPreview(null);
      setError(String(caught));
      options.setStatus('drum-role preview error');
    }
  };

  const freeze = async () => {
    if (!lane) return;
    try {
      const summary = await invoke<ProjectSummary>('freeze_drum_role_cycle', {
        laneId: lane.id,
        cycle: options.cycle,
      });
      options.setProject(summary);
      setPreview(null);
      setError('');
      options.refreshHistory();
      options.refreshSelectedTrack();
      options.setStatus('drum-role cycle frozen to editable notes; live lane disabled');
    } catch (caught) {
      setError(String(caught));
      options.setStatus('drum-role freeze error');
    }
  };

  const selectLane = (laneId: number | null) => {
    setSelectedLaneId(laneId);
    setPreview(null);
    setError('');
  };

  return { lanes, lane, selectedLaneId, preview, error, apply, resolvePreview, freeze, selectLane };
}