import { useEffect, useState } from 'react';
import type {
  MotifCycle, MotifLane, MotifLaneRequest, MotifVariationKind,
} from '../desktop/contracts';
import {
  draftFromLane, motifVariationKinds, requestFromDraft, variationArgumentHint,
  type MotifDraft,
} from './motifModel';

type Props = {
  lane: MotifLane | null;
  trackId: number | null;
  patternId: number | null;
  cycle: number;
  disabled: boolean;
  preview: MotifCycle | null;
  error: string;
  onApply: (request: MotifLaneRequest) => void;
  onPreview: () => void;
  onFreeze: () => void;
};

const numericFields = [
  ['anchorPitch', 'ANCHOR MIDI', 0, 127],
  ['scaleRoot', 'SCALE ROOT', 0, 11],
  ['scalePitchClassMask', 'SCALE MASK', 1, 4095],
  ['lowestNote', 'LOWEST MIDI', 0, 127],
  ['highestNote', 'HIGHEST MIDI', 0, 127],
  ['maximumLeap', 'MAX LEAP', 0, 48],
  ['minimumIdentityMilli', 'MIN IDENTITY', 100, 1000],
  ['recentHistoryCapacity', 'MEMORY', 1, 32],
  ['recentHistoryPenalty', 'REPEAT PENALTY', 0, 1000],
  ['channel', 'MIDI CHANNEL', 0, 15],
] as const;

type NumericField = typeof numericFields[number][0];

export function MotifPanel(props: Props) {
  const [draft, setDraft] = useState<MotifDraft>(() => draftFromLane(props.lane));
  const [parseError, setParseError] = useState('');

  useEffect(() => {
    setDraft(draftFromLane(props.lane));
    setParseError('');
  }, [props.lane, props.trackId, props.patternId]);

  const setNumber = (field: NumericField, value: number) =>
    setDraft(current => ({ ...current, [field]: value }));

  const updateVariation = (
    index: number,
    change: Partial<MotifDraft['variations'][number]>,
  ) => setDraft(current => ({
    ...current,
    variations: current.variations.map((variation, row) =>
      row === index ? { ...variation, ...change } : variation),
  }));

  const addVariation = () => setDraft(current => ({
    ...current,
    variations: [...current.variations, {
      id: Math.max(0, ...current.variations.map(variation => variation.id)) + 1,
      name: 'Variation',
      weight: 1,
      kind: 'transpose',
      arguments: '0',
    }],
  }));

  const removeVariation = (index: number) => setDraft(current => ({
    ...current,
    variations: current.variations.filter((_, row) => row !== index),
  }));

  const apply = () => {
    if (props.trackId === null || props.patternId === null) return;
    try {
      const request = requestFromDraft(draft, props.trackId, props.patternId);
      setParseError('');
      props.onApply(request);
    } catch (error) {
      setParseError(String(error));
    }
  };

  return <section className="harmony-panel motif-panel">
    <div className="harmony-heading">
      <div>
        <h3>MOTIF ENGINE</h3>
        <small>2–8 attack identity · constrained variation · deterministic memory</small>
      </div>
      <label className="enabled-toggle">
        <input type="checkbox" checked={draft.enabled} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, enabled: event.target.checked }))}/>
        ENABLED
      </label>
    </div>
    <div className="harmony-basics motif-basics">
      <label>NAME<input value={draft.name} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, name: event.target.value }))}/></label>
      {numericFields.map(([field, label, min, max]) => <label key={field}>{label}
        <input type="number" min={min} max={max} value={draft[field]}
          disabled={props.disabled} onChange={event => setNumber(field, Number(event.target.value))}/>
      </label>)}
      <label>SEED OFFSET<input value={draft.seedOffset} disabled={props.disabled}
        onChange={event => setDraft(current => ({ ...current, seedOffset: event.target.value }))}/></label>
    </div>
    <div className="harmony-source motif-source">
      <label>INTERVALS <small>semitones after anchor; 1–7 values</small>
        <textarea rows={2} value={draft.intervals} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, intervals: event.target.value }))}/></label>
      <label>RHYTHM <small>one time per attack</small>
        <textarea rows={2} value={draft.rhythm} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, rhythm: event.target.value }))}/></label>
      <label>DURATIONS <small>one value or one per attack</small>
        <textarea rows={2} value={draft.durations} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, durations: event.target.value }))}/></label>
      <label>ACCENTS <small>velocity per attack</small>
        <textarea rows={2} value={draft.accents} disabled={props.disabled}
          onChange={event => setDraft(current => ({ ...current, accents: event.target.value }))}/></label>
    </div>
    <details open>
      <summary>VARIATION GRAMMAR · {draft.variations.length} OPERATIONS</summary>
      <div className="motif-variations">
        <div className="motif-variation motif-variation-head">
          <span>ID</span><span>NAME</span><span>WEIGHT</span><span>OPERATION</span><span>ARGUMENTS</span><span />
        </div>
        {draft.variations.map((variation, index) => <div className="motif-variation" key={`${variation.id}-${index}`}>
          <input type="number" min="1" value={variation.id} disabled={props.disabled}
            aria-label="Variation ID" onChange={event => updateVariation(index, { id: Number(event.target.value) })}/>
          <input value={variation.name} disabled={props.disabled} aria-label="Variation name"
            onChange={event => updateVariation(index, { name: event.target.value })}/>
          <input type="number" min="1" max="1000" value={variation.weight}
            disabled={props.disabled} aria-label="Variation weight"
            onChange={event => updateVariation(index, { weight: Number(event.target.value) })}/>
          <select value={variation.kind} disabled={props.disabled} aria-label="Variation operation"
            onChange={event => updateVariation(index, { kind: event.target.value as MotifVariationKind })}>
            {motifVariationKinds.map(kind => <option value={kind} key={kind}>{kind.replaceAll('_', ' ')}</option>)}
          </select>
          <input value={variation.arguments} disabled={props.disabled || variation.kind === 'exact_repeat'}
            placeholder={variationArgumentHint[variation.kind]} aria-label="Variation arguments"
            onChange={event => updateVariation(index, { arguments: event.target.value })}/>
          <button className="danger-button" disabled={props.disabled || variation.kind === 'exact_repeat'}
            onClick={() => removeVariation(index)} aria-label={`Remove ${variation.name}`}>×</button>
        </div>)}
        <button disabled={props.disabled || draft.variations.length >= 32} onClick={addVariation}>
          ADD VARIATION
        </button>
      </div>
    </details>
    <div className="generator-actions">
      <button disabled={props.disabled || props.trackId === null} onClick={apply}>
        {props.lane ? 'UPDATE MOTIF' : 'CREATE MOTIF'}
      </button>
      <button disabled={!props.lane} onClick={props.onPreview}>PREVIEW CYCLE {props.cycle}</button>
      <button disabled={props.disabled || !props.lane?.enabled} onClick={props.onFreeze}>FREEZE TO NOTES</button>
    </div>
    {(parseError || props.error) && <pre className="tension-error" role="alert">{parseError || props.error}</pre>}
    {props.preview && <div className="harmony-preview motif-preview">
      <div className="harmony-step">
        <div><b>{props.preview.selected_name}</b>
          <span>IDENTITY {props.preview.identity_milli} / ATTACKS {props.preview.attacks.length}</span>
        </div>
        <small>{props.preview.attacks.map(attack =>
          `${attack.pitch}@${attack.start.numerator}/${attack.start.denominator}${attack.ornamental ? '*' : ''}`
        ).join(' · ')}</small>
      </div>
      {props.preview.candidates.map(candidate => <div className="harmony-step" key={candidate.variation_id}>
        <div><b>{candidate.name}</b><span>{candidate.kind.replaceAll('_', ' ')} · ID {candidate.identity_milli}</span></div>
        <small>weight {candidate.base_weight} → {candidate.effective_weight} · recent {candidate.recent_occurrences} · MIDI {candidate.pitches.join(' ')}</small>
      </div>)}
    </div>}
  </section>;
}