import { useEffect, useState } from 'react';
import type {
  DrumRoleCycle, DrumRoleLane, DrumRoleLaneRequest, DrumRoleProfile,
} from '../desktop/contracts';
import {
  applyRoleProfile, defaultDrumRoleDraft, draftFromDrumRoleLane, drumRoleProfiles,
  requestFromDrumRoleDraft, roleDescription, type DrumRoleDraft,
} from './drumRoleModel';

type Props = {
  lanes: DrumRoleLane[];
  lane: DrumRoleLane | null;
  selectedLaneId: number | null;
  trackId: number | null;
  patternId: number | null;
  cycle: number;
  disabled: boolean;
  preview: DrumRoleCycle | null;
  error: string;
  onSelectLane: (id: number | null) => void;
  onApply: (request: DrumRoleLaneRequest) => void;
  onPreview: () => void;
  onFreeze: () => void;
};

const numericFields = [
  ['pitch', 'MIDI PITCH', 0, 127],
  ['channel', 'CHANNEL', 0, 15],
  ['minimumOnsets', 'MIN ONSETS', 1, 128],
  ['maximumOnsets', 'MAX ONSETS', 1, 128],
  ['desiredDensityMilli', 'DENSITY', 0, 1000],
  ['syncopationMilli', 'SYNCOPATION', 0, 1000],
  ['regularityMilli', 'REGULARITY', 0, 1000],
  ['burstinessMilli', 'BURSTINESS', 0, 1000],
  ['restPreferenceMilli', 'REST PREFERENCE', 0, 1000],
  ['phraseCycles', 'PHRASE CYCLES', 1, 256],
  ['minimumVelocity', 'MIN VELOCITY', 1, 127],
  ['maximumVelocity', 'MAX VELOCITY', 1, 127],
  ['ratchetMaximum', 'MAX RATCHET', 1, 8],
] as const;

type NumericField = typeof numericFields[number][0];

export function DrumRolePanel(props: Props) {
  const [draft, setDraft] = useState<DrumRoleDraft>(() => draftFromDrumRoleLane(props.lane));
  const [parseError, setParseError] = useState('');

  useEffect(() => {
    setDraft(draftFromDrumRoleLane(props.lane));
    setParseError('');
  }, [props.lane, props.trackId, props.patternId]);

  const setNumber = (field: NumericField, value: number) =>
    setDraft(current => ({ ...current, [field]: value }));

  const loadRole = (role: DrumRoleProfile) =>
    setDraft(current => applyRoleProfile(current, role));

  const createNew = () => {
    props.onSelectLane(null);
    setDraft(defaultDrumRoleDraft());
    setParseError('');
  };

  const apply = () => {
    if (props.trackId === null || props.patternId === null) return;
    try {
      const request = requestFromDrumRoleDraft(draft, props.trackId, props.patternId);
      setParseError('');
      props.onApply(request);
    } catch (error) {
      setParseError(String(error));
    }
  };

  return <section className="harmony-panel drum-role-panel">
    <div className="harmony-heading">
      <div>
        <h3>ROLE-AWARE RHYTHM</h3>
        <small>metrical negotiation · mixed subdivisions · phrase fills · transparent scoring</small>
      </div>
      <label className="enabled-toggle"><input type="checkbox" checked={draft.enabled}
        disabled={props.disabled} onChange={event =>
          setDraft(current => ({ ...current, enabled: event.target.checked }))}/> ENABLED</label>
    </div>
    <div className="drum-role-selector">
      <label>LANE<select value={props.selectedLaneId ?? ''} disabled={props.disabled}
        onChange={event => props.onSelectLane(event.target.value ? Number(event.target.value) : null)}>
        <option value="">NEW ROLE LANE</option>
        {props.lanes.map(lane => <option value={lane.id} key={lane.id}>{lane.name} · {lane.role}</option>)}
      </select></label>
      <button disabled={props.disabled} onClick={createNew}>NEW LANE</button>
      <label>ROLE<select value={draft.role} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, role: event.target.value as DrumRoleProfile }))}>
        {drumRoleProfiles.map(role => <option value={role} key={role}>{role.replaceAll('_', ' ')}</option>)}
      </select></label>
      <button disabled={props.disabled} onClick={() => loadRole(draft.role)}>LOAD ROLE PROFILE</button>
    </div>
    <p className="drum-role-description">{roleDescription[draft.role]}</p>
    <div className="harmony-basics drum-role-basics">
      <label>NAME<input value={draft.name} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, name: event.target.value }))}/></label>
      {numericFields.map(([field, label, min, max]) => <label key={field}>{label}
        <input type="number" min={min} max={max} value={draft[field]} disabled={props.disabled}
          onChange={event => setNumber(field, Number(event.target.value))}/></label>)}
      <label>DURATION<input value={draft.duration} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, duration: event.target.value }))}/></label>
      <label>SEED OFFSET<input value={draft.seedOffset} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, seedOffset: event.target.value }))}/></label>
      <label className="enabled-toggle"><input type="checkbox" checked={draft.allowTuplets}
        disabled={props.disabled} onChange={event =>
          setDraft(current => ({ ...current, allowTuplets: event.target.checked }))}/> ALLOW TUPLETS</label>
    </div>
    <div className="harmony-source drum-role-source">
      <label>ALLOWED SUBDIVISIONS <small>candidate counts per pattern; sorted ascending</small>
        <textarea rows={3} value={draft.allowedSubdivisions} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, allowedSubdivisions: event.target.value }))}/></label>
      <label>METRICAL ACCENTS <small>one exact time | strength (1–1000) per row</small>
        <textarea rows={5} value={draft.metricalAccents} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, metricalAccents: event.target.value }))}/></label>
    </div>
    <div className="generator-actions">
      <button disabled={props.disabled || props.trackId === null} onClick={apply}>
        {props.lane ? 'UPDATE ROLE' : 'CREATE ROLE'}
      </button>
      <button disabled={!props.lane} onClick={props.onPreview}>PREVIEW CYCLE {props.cycle}</button>
      <button disabled={props.disabled || !props.lane?.enabled} onClick={props.onFreeze}>FREEZE TO NOTES</button>
    </div>
    {(parseError || props.error) && <pre className="tension-error" role="alert">{parseError || props.error}</pre>}
    {props.preview && <div className="harmony-preview drum-role-preview">
      <div className="harmony-step drum-role-summary">
        <div><b>{props.preview.role.replaceAll('_', ' ')}</b><span>
          {props.preview.actual_onsets}/{props.preview.candidates.length} ONSETS · DENSITY {props.preview.actual_density_milli}
          {' · '}CONFIDENCE {props.preview.confidence_milli} · PHRASE {props.preview.phrase_position + 1}
        </span></div>
        <small>{props.preview.hits.map(hit =>
          `${hit.start.numerator}/${hit.start.denominator}:v${hit.velocity}${hit.ratchet_count > 1 ? `×${hit.ratchet_count}` : ''}`
        ).join(' · ')}</small>
      </div>
      <div className="drum-candidate-strip" aria-label="Candidate rhythm positions">
        {props.preview.candidates.map(candidate => <span key={`${candidate.position.numerator}/${candidate.position.denominator}`}
          className={candidate.selected ? 'selected' : ''}
          title={`meter ${candidate.metrical_strength_milli}; sync ${candidate.syncopation_fit_milli}; role ${candidate.role_fit_milli}; score ${candidate.total_score}`}/>) }
      </div>
      <details><summary>CANDIDATE DIAGNOSTICS</summary>
        <div className="drum-candidate-table">
          {props.preview.candidates.map(candidate => <code key={`${candidate.position.numerator}/${candidate.position.denominator}`}>
            {candidate.selected ? '●' : '○'} {candidate.position.numerator}/{candidate.position.denominator}
            {' '}M{candidate.metrical_strength_milli} S{candidate.syncopation_fit_milli}
            {' '}R{candidate.role_fit_milli} G{candidate.spacing_fit_milli} B{candidate.burst_fit_milli}
          </code>)}
        </div>
      </details>
    </div>}
  </section>;
}