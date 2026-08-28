import { useEffect, useState } from 'react';

import type { TensionFeature, TensionReport, TensionSettings } from '../desktop/contracts';

const weightFields: { key: keyof TensionSettings; label: string }[] = [
  { key: 'density_weight', label: 'Density' },
  { key: 'syncopation_weight', label: 'Syncopation' },
  { key: 'average_velocity_weight', label: 'Velocity' },
  { key: 'register_weight', label: 'Register' },
  { key: 'dissonance_weight', label: 'Dissonance' },
  { key: 'chromatic_alteration_weight', label: 'Chromatic' },
  { key: 'interval_size_weight', label: 'Interval size' },
  { key: 'event_rate_acceleration_weight', label: 'Rate acceleration' },
  { key: 'phrase_instability_weight', label: 'Phrase instability' },
  { key: 'controller_intensity_weight', label: 'Controller intensity' },
];

const featureLabels: Record<TensionFeature, string> = {
  density: 'DENSITY',
  syncopation: 'SYNCOPATION',
  average_velocity: 'VELOCITY',
  register: 'REGISTER',
  dissonance: 'DISSONANCE',
  chromatic_alteration: 'CHROMATIC',
  interval_size: 'INTERVAL SIZE',
  event_rate_acceleration: 'RATE ACCELERATION',
  phrase_instability: 'PHRASE INSTABILITY',
  controller_intensity: 'CONTROLLER INTENSITY',
};

function percent(value: number) {
  return `${(value / 10).toFixed(1)}%`;
}

export function TensionPanel(props: {
  settings: TensionSettings | null;
  report: TensionReport | null;
  cycle: number;
  error: string;
  disabled: boolean;
  canAnalyze: boolean;
  onApply: (settings: TensionSettings) => void;
  onAnalyze: () => void;
}) {
  const [draft, setDraft] = useState<TensionSettings | null>(props.settings);

  useEffect(() => setDraft(props.settings), [props.settings]);

  const field = (key: keyof TensionSettings, value: number | boolean) => {
    setDraft(current => current ? ({ ...current, [key]: value } as TensionSettings) : current);
  };
  const weightsValid = draft !== null
    && weightFields.some(({ key }) => Number(draft[key]) > 0)
    && weightFields.every(({ key }) => Number(draft[key]) >= 0 && Number(draft[key]) <= 1_000);
  const configurationValid = draft !== null
    && draft.harmony_root >= 0 && draft.harmony_root <= 11
    && draft.harmony_pitch_class_mask >= 1 && draft.harmony_pitch_class_mask <= 0x0fff
    && draft.density_reference >= 1 && draft.density_reference <= 256
    && draft.phrase_cycles >= 1 && draft.phrase_cycles <= 256
    && weightsValid;

  return <section className="tension-panel">
    <div className="tension-heading">
      <div>
        <h3>TRANSPARENT TENSION</h3>
        <small>PROJECT KEY CONTEXT / TRANSPARENT ANALYSIS</small>
      </div>
      {props.report && <strong>{percent(props.report.score_milli)}</strong>}
    </div>
    {draft && <>
      <div className="tension-settings">
        <label className="tension-enabled">
          <input
            type="checkbox"
            checked={draft.enabled}
            disabled={props.disabled}
            onChange={event => field('enabled', event.target.checked)}
          /> ENABLE MODEL
        </label>
        <label>HARMONY ROOT 0-11
          <input type="number" min="0" max="11" value={draft.harmony_root}
            disabled={props.disabled}
            onChange={event => field('harmony_root', Number(event.target.value))}/>
        </label>
        <label>PITCH-CLASS MASK
          <input type="number" min="1" max="4095" value={draft.harmony_pitch_class_mask}
            disabled={props.disabled}
            onChange={event => field('harmony_pitch_class_mask', Number(event.target.value))}/>
          <small>{draft.harmony_pitch_class_mask.toString(2).padStart(12, '0')}</small>
        </label>
        <label>DENSITY SATURATION
          <input type="number" min="1" max="256" value={draft.density_reference}
            disabled={props.disabled}
            onChange={event => field('density_reference', Number(event.target.value))}/>
        </label>
        <label>PHRASE CYCLES
          <input type="number" min="1" max="256" value={draft.phrase_cycles}
            disabled={props.disabled}
            onChange={event => field('phrase_cycles', Number(event.target.value))}/>
        </label>
      </div>
      <div className="tension-weights">
        {weightFields.map(({ key, label }) => <label key={key}>{label}
          <input type="number" min="0" max="1000" value={Number(draft[key])}
            disabled={props.disabled}
            onChange={event => field(key, Number(event.target.value))}/>
        </label>)}
      </div>
      <div className="generator-actions">
        <button disabled={props.disabled || !configurationValid} onClick={() => props.onApply(draft)}>
          APPLY WEIGHTS
        </button>
        <button disabled={!props.canAnalyze} onClick={props.onAnalyze}>
          ANALYZE CYCLE {props.cycle}
        </button>
      </div>
    </>}
    {props.error && <pre className="tension-error" role="alert">{props.error}</pre>}
    {props.report && !props.error && <div className="tension-features">
      {props.report.features.map(feature => <div key={feature.feature} className="tension-feature">
        <div>
          <b>{featureLabels[feature.feature]}</b>
          <span>{percent(feature.value_milli)} x {feature.weight_milli} = {percent(feature.contribution_milli)}</span>
        </div>
        <meter min="0" max="1000" value={feature.value_milli}/>
        <small>{feature.detail} / {feature.sample_count} samples</small>
      </div>)}
    </div>}
  </section>;
}
