import { useEffect, useState } from 'react';
import type {
  CrossTrackRelationship, CrossTrackRelationshipRequest, ProjectTrack, RelationshipDiagnostic,
} from '../desktop/contracts';
import {
  defaultRelationshipDraft, draftFromRelationship, relationshipDescription, relationshipKinds,
  requestFromRelationshipDraft, type RelationshipDraft,
} from './relationshipModel';

type Props = {
  tracks: ProjectTrack[];
  relationships: CrossTrackRelationship[];
  relationship: CrossTrackRelationship | null;
  selectedId: number | null;
  targetTrackId: number | null;
  diagnostics: RelationshipDiagnostic[];
  previewBars: number;
  error: string;
  disabled: boolean;
  onSelect: (id: number | null) => void;
  onApply: (request: CrossTrackRelationshipRequest) => void;
  onPreview: () => void;
  onPreviewBars: (bars: number) => void;
};

const numberFields = [
  ['probabilityMilli', 'PROBABILITY', 0, 1000], ['transpose', 'TRANSPOSE', -127, 127],
  ['maximumAnswers', 'MAX ANSWERS', 1, 256], ['channel', 'CHANNEL', 0, 15],
  ['controller', 'CC', 0, 127], ['minimum', 'CC MIN', 0, 127],
  ['maximum', 'CC MAX', 0, 127], ['referenceAttacks', 'REFERENCE ATTACKS', 1, 256],
  ['pitch', 'GHOST PITCH', 0, 127], ['velocity', 'GHOST VELOCITY', 1, 127],
] as const;
type NumberField = typeof numberFields[number][0];

function visibleField(kind: RelationshipDraft['kind'], field: NumberField) {
  if (field === 'probabilityMilli') return ['align_attacks', 'answer', 'near_miss_ghosts'].includes(kind);
  if (field === 'transpose' || field === 'maximumAnswers') return kind === 'answer';
  if (field === 'controller' || field === 'minimum' || field === 'maximum' || field === 'referenceAttacks') return kind === 'density_control';
  if (field === 'pitch' || field === 'velocity') return kind === 'near_miss_ghosts';
  return ['answer', 'density_control', 'near_miss_ghosts'].includes(kind);
}

export function RelationshipPanel(props: Props) {
  const [draft, setDraft] = useState(() => draftFromRelationship(props.relationship));
  const [parseError, setParseError] = useState('');
  useEffect(() => { setDraft(draftFromRelationship(props.relationship)); setParseError(''); },
    [props.relationship, props.targetTrackId]);

  const create = () => { props.onSelect(null); setDraft(defaultRelationshipDraft()); setParseError(''); };
  const toggleSource = (id: number) => setDraft(current => ({ ...current,
    sourceTrackIds: current.sourceTrackIds.includes(id)
      ? current.sourceTrackIds.filter(value => value !== id) : [...current.sourceTrackIds, id],
  }));
  const apply = () => {
    if (props.targetTrackId === null) return;
    try { props.onApply(requestFromRelationshipDraft(draft, props.targetTrackId)); setParseError(''); }
    catch (error) { setParseError(String(error)); }
  };
  const relevantDiagnostics = props.diagnostics.filter(item =>
    props.relationship ? item.relationship_id === props.relationship.id : item.target_track_id === props.targetTrackId);

  return <section className="harmony-panel relationship-panel">
    <div className="harmony-heading"><div><h3>CROSS-TRACK RELATIONSHIPS</h3>
      <small>multi-source negotiation · dependency-safe evaluation · decision traces</small></div>
      <label className="enabled-toggle"><input type="checkbox" checked={draft.enabled}
        disabled={props.disabled} onChange={event => setDraft(current => ({ ...current, enabled: event.target.checked }))}/>
        ENABLED</label></div>
    <div className="drum-role-selector">
      <label>RELATIONSHIP<select value={props.selectedId ?? ''} disabled={props.disabled}
        onChange={event => props.onSelect(event.target.value ? Number(event.target.value) : null)}>
        <option value="">NEW RELATIONSHIP</option>
        {props.relationships.map(item => <option key={item.id} value={item.id}>{item.name} · {item.rule.kind}</option>)}
      </select></label>
      <button disabled={props.disabled || props.targetTrackId === null} onClick={create}>NEW</button>
      <label>RULE<select value={draft.kind} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, kind: event.target.value as RelationshipDraft['kind'] }))}>
        {relationshipKinds.map(kind => <option key={kind} value={kind}>{kind.replaceAll('_', ' ')}</option>)}
      </select></label>
    </div>
    <p className="drum-role-description">{relationshipDescription[draft.kind]}</p>
    <div className="harmony-basics relationship-basics">
      <label>NAME<input value={draft.name} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, name: event.target.value }))}/></label>
      <label>{draft.kind === 'density_control' ? 'SAMPLE STEP' : draft.kind === 'answer' ? 'ANSWER DELAY' :
        draft.kind === 'near_miss_ghosts' ? 'GHOST OFFSET' : draft.kind === 'align_attacks' ? 'MAX DISTANCE' : 'CLEARANCE'}
        <input value={draft.primaryTime} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, primaryTime: event.target.value }))}/></label>
      {draft.kind !== 'density_control' && <label>SOURCE PITCHES <small>blank means all</small>
        <input value={draft.sourcePitches} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, sourcePitches: event.target.value }))}/></label>}
      {draft.kind === 'near_miss_ghosts' && <label>GHOST DURATION<input value={draft.duration}
        disabled={props.disabled} onChange={event => setDraft(current => ({ ...current, duration: event.target.value }))}/></label>}
      {numberFields.filter(([field]) => visibleField(draft.kind, field)).map(([field, label, min, max]) =>
        <label key={field}>{label}<input type="number" min={min} max={max} value={draft[field]}
          disabled={props.disabled} onChange={event => setDraft(current => ({ ...current, [field]: Number(event.target.value) }))}/></label>)}
      <label>SEED OFFSET<input value={draft.seedOffset} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, seedOffset: event.target.value }))}/></label>
    </div>
    <fieldset className="relationship-sources" disabled={props.disabled || props.targetTrackId === null}>
      <legend>SOURCE TRACKS</legend>
      {props.tracks.filter(track => track.id !== props.targetTrackId).map(track => <label key={track.id}>
        <input type="checkbox" checked={draft.sourceTrackIds.includes(track.id)} onChange={() => toggleSource(track.id)}/>
        {track.name}</label>)}
    </fieldset>
    <div className="generator-actions">
      <button disabled={props.disabled || props.targetTrackId === null} onClick={apply}>
        {props.relationship ? 'UPDATE RELATIONSHIP' : 'CREATE RELATIONSHIP'}</button>
      <label>PREVIEW BARS<input type="number" min="1" max="256" value={props.previewBars}
        onChange={event => props.onPreviewBars(Math.max(1, Math.min(256, Number(event.target.value))))}/></label>
      <button disabled={!props.relationships.length} onClick={props.onPreview}>TRACE DECISIONS</button>
    </div>
    {(parseError || props.error) && <pre className="tension-error" role="alert">{parseError || props.error}</pre>}
    {!!relevantDiagnostics.length && <div className="relationship-diagnostics">
      {relevantDiagnostics.map(report => <details key={report.relationship_id} open>
        <summary>{report.name} · {report.kind} · {report.source_attacks} source attacks · {report.aligned} aligned · {report.removed} removed · {report.generated} generated</summary>
        <div className="drum-candidate-table">{report.decisions.length ? report.decisions.map((decision, index) =>
          <code key={`${decision.target_event ?? decision.source_event}-${index}`}>{decision.action}: {decision.detail}</code>) :
          <code>No individual decisions in this preview range.</code>}</div>
      </details>)}
    </div>}
  </section>;
}