import type { EvolutionLane, EvolutionState, ProceduralLane } from './contracts';

export type GeneratorDraft = {
  pulses: number;
  steps: number;
  rotation: number;
  pitch: number;
  velocity: number;
  probability_milli: number;
  ratchet_base: number;
  ratchet_increment: number;
  ratchet_every_cycles: number;
  ratchet_maximum: number;
};

export type EvolutionDraft = {
  increment: number;
  every_cycles: number;
  maximum_pulses: number;
  high_threshold: number;
  high_cycles: number;
  sparse_pulses: number;
  sparse_cycles: number;
  history_capacity: number;
};
export type WeightedUrnDraft = {
  values: string;
  weights: string;
  fatigue_milli: number;
  recovery_milli: number;
  seed_offset: string;
  history_capacity: number;
};
export const trajectoryModes = [
  'approach_target',
  'retreat_from_target',
  'oscillate',
  'rise_then_reset',
] as const;
export type TrajectoryMode = typeof trajectoryModes[number];
export const isTrajectoryMode = (mode: string): mode is TrajectoryMode =>
  trajectoryModes.some(candidate => candidate === mode);
export type TrajectoryDraft = {
  mode: TrajectoryMode;
  initial_value: number;
  target_value: number;
  amount: number;
  every_cycles: number;
  lower: number;
  upper: number;
  reset_at: number;
  reset_to: number;
  history_capacity: number;
};

type GeneratorProps = {
  draft: GeneratorDraft;
  selectedLane: ProceduralLane | null;
  playing: boolean;
  onDraft: (draft: GeneratorDraft) => void;
  onApply: () => void;
  onFreeze: () => void;
  onProbability: (probabilityMilli: number) => void;
};

export function GeneratorPanel({
  draft,
  selectedLane,
  playing,
  onDraft,
  onApply,
  onFreeze,
  onProbability,
}: GeneratorProps) {
  const field = (key: keyof GeneratorDraft, value: number) => onDraft({ ...draft, [key]: value });
  return <>
    <h2>PROCEDURAL LANE</h2>
    <div className="generator-grid">
      <label>PULSES<input type="number" min="0" max={draft.steps} value={draft.pulses} onChange={event => field('pulses', Number(event.target.value))}/></label>
      <label>STEPS<input type="number" min="1" max="256" value={draft.steps} onChange={event => field('steps', Number(event.target.value))}/></label>
      <label>ROTATE<input type="number" value={draft.rotation} onChange={event => field('rotation', Number(event.target.value))}/></label>
      <label>NOTE<input type="number" min="0" max="127" value={draft.pitch} onChange={event => field('pitch', Number(event.target.value))}/></label>
      <label>VELOCITY<input type="number" min="1" max="127" value={draft.velocity} onChange={event => field('velocity', Number(event.target.value))}/></label>
      <label>RATCHET MAX<input type="number" min="1" max="32" value={draft.ratchet_maximum} onChange={event => field('ratchet_maximum', Number(event.target.value))}/></label>
      <label>+ RATCHET<input type="number" min="0" max="8" value={draft.ratchet_increment} onChange={event => field('ratchet_increment', Number(event.target.value))}/></label>
      <label>EVERY CYCLES<input type="number" min="1" max="256" value={draft.ratchet_every_cycles} onChange={event => field('ratchet_every_cycles', Number(event.target.value))}/></label>
    </div>
    <div className="generator-actions">
      <button onClick={onApply}>{selectedLane ? 'UPDATE GENERATOR' : 'ADD GENERATOR'}</button>
      <button disabled={!selectedLane?.enabled || playing} onClick={onFreeze}>FREEZE TO NOTES</button>
    </div>
    <label className="macro">PROBABILITY MACRO {(draft.probability_milli / 10).toFixed(1)}%
      <input
        type="range"
        min="0"
        max="1000"
        value={draft.probability_milli}
        disabled={!selectedLane}
        onChange={event => onProbability(Number(event.target.value))}
      />
    </label>
    <p>Seeded decisions stay stable. Ratchets accumulate by completed pattern cycles and stop at the configured maximum.</p>
  </>;
}

type EvolutionProps = {
  draft: EvolutionDraft;
  urnDraft: WeightedUrnDraft;
  trajectoryDraft: TrajectoryDraft;
  generatorSteps: number;
  selectedLane: ProceduralLane | null;
  selectedEvolution: EvolutionLane | null;
  state: EvolutionState | null;
  previewCycle: number;
  playing: boolean;
  onDraft: (draft: EvolutionDraft) => void;
  onUrnDraft: (draft: WeightedUrnDraft) => void;
  onTrajectoryDraft: (draft: TrajectoryDraft) => void;
  onPreviewCycle: (cycle: number) => void;
  onApply: () => void;
  onApplyUrn: () => void;
  onApplyTrajectory: () => void;
  onToggle: (enabled: boolean) => void;
  onReset: () => void;
};

export function EvolutionPanel({
  draft,
  urnDraft,
  trajectoryDraft,
  generatorSteps,
  selectedLane,
  selectedEvolution,
  state,
  previewCycle,
  playing,
  onDraft,
  onUrnDraft,
  onTrajectoryDraft,
  onPreviewCycle,
  onApply,
  onApplyUrn,
  onApplyTrajectory,
  onToggle,
  onReset,
}: EvolutionProps) {
  const field = (key: keyof EvolutionDraft, value: number) => onDraft({ ...draft, [key]: value });
  const trajectoryField = <K extends keyof TrajectoryDraft>(key: K, value: TrajectoryDraft[K]) =>
    onTrajectoryDraft({ ...trajectoryDraft, [key]: value });
  const urnValues = urnDraft.values.split(',').map(value => Number(value.trim()));
  const urnWeights = urnDraft.weights.split(',').map(value => Number(value.trim()));
  const urnSeedValid = /^\d+$/.test(urnDraft.seed_offset)
    && BigInt(urnDraft.seed_offset) <= 18_446_744_073_709_551_615n;
  const urnValid = urnValues.length >= 2
    && urnValues.length <= 32
    && urnValues.length === urnWeights.length
    && urnValues.every((value, index) => Number.isInteger(value)
      && value >= 0 && value <= generatorSteps && !urnValues.slice(0, index).includes(value))
    && urnWeights.every(weight => Number.isInteger(weight) && weight >= 1 && weight <= 65_535)
    && urnDraft.fatigue_milli >= 1 && urnDraft.fatigue_milli <= 1_000
    && urnDraft.recovery_milli >= 1 && urnDraft.recovery_milli <= 1_000
    && urnDraft.history_capacity >= 1 && urnDraft.history_capacity <= 256
    && urnSeedValid;
  const targetMode = trajectoryDraft.mode === 'approach_target'
    || trajectoryDraft.mode === 'retreat_from_target';
  const trajectoryValid = trajectoryDraft.initial_value >= 0
    && trajectoryDraft.initial_value <= generatorSteps
    && trajectoryDraft.amount >= 1
    && trajectoryDraft.amount <= generatorSteps
    && trajectoryDraft.every_cycles >= 1
    && trajectoryDraft.every_cycles <= 65_535
    && trajectoryDraft.history_capacity >= 1
    && trajectoryDraft.history_capacity <= 256
    && (!targetMode || (trajectoryDraft.target_value >= 0
      && trajectoryDraft.target_value <= generatorSteps))
    && (trajectoryDraft.mode !== 'oscillate' || (trajectoryDraft.lower >= 0
      && trajectoryDraft.lower < trajectoryDraft.upper
      && trajectoryDraft.upper <= generatorSteps
      && trajectoryDraft.amount <= trajectoryDraft.upper - trajectoryDraft.lower))
    && (trajectoryDraft.mode !== 'rise_then_reset' || (trajectoryDraft.reset_to >= 0
      && trajectoryDraft.reset_to < trajectoryDraft.reset_at
      && trajectoryDraft.reset_at <= generatorSteps));
  return <>
    <h2>STATEFUL EVOLUTION</h2>
    <div className="generator-grid evolution-grid">
      <label>+ PULSES
        <input type="number" min="1" max="16" value={draft.increment} onChange={event => field('increment', Number(event.target.value))}/>
      </label>
      <label>EVERY CYCLES
        <input type="number" min="1" max="256" value={draft.every_cycles} onChange={event => field('every_cycles', Number(event.target.value))}/>
      </label>
      <label>MAX PULSES
        <input type="number" min="1" max={generatorSteps} value={draft.maximum_pulses} onChange={event => field('maximum_pulses', Number(event.target.value))}/>
      </label>
      <label>HIGH AT
        <input type="number" min="1" max={draft.maximum_pulses} value={draft.high_threshold} onChange={event => field('high_threshold', Number(event.target.value))}/>
      </label>
      <label>HIGH CYCLES
        <input type="number" min="1" max="256" value={draft.high_cycles} onChange={event => field('high_cycles', Number(event.target.value))}/>
      </label>
      <label>RECOVERY PULSES
        <input type="number" min="0" max={draft.maximum_pulses} value={draft.sparse_pulses} onChange={event => field('sparse_pulses', Number(event.target.value))}/>
      </label>
      <label>RECOVERY CYCLES
        <input type="number" min="1" max="256" value={draft.sparse_cycles} onChange={event => field('sparse_cycles', Number(event.target.value))}/>
      </label>
      <label>MEMORY
        <input type="number" min="1" max="256" value={draft.history_capacity} onChange={event => field('history_capacity', Number(event.target.value))}/>
      </label>
      <label>INSPECT CYCLE
        <input type="number" min="0" value={previewCycle} onChange={event => onPreviewCycle(Math.max(0, Number(event.target.value)))}/>
      </label>
    </div>
    <div className="generator-actions">
      <button disabled={!selectedLane || playing} onClick={onApply}>
        {selectedEvolution?.mode === 'density_recovery' ? 'UPDATE DENSITY RECOVERY' : 'USE DENSITY RECOVERY'}
      </button>
      <label className="link-toggle">
        <input
          type="checkbox"
          checked={selectedEvolution?.enabled ?? false}
          disabled={!selectedEvolution || playing}
          onChange={event => onToggle(event.target.checked)}
        /> PRESERVE / RUN
      </label>
      <button disabled={!selectedEvolution || playing} onClick={onReset}>RESET HERE</button>
    </div>
    <h3 className="evolution-subhead">DIRECTED TRAJECTORY</h3>
    <div className="generator-grid evolution-grid">
      <label>SHAPE
        <select value={trajectoryDraft.mode} onChange={event => trajectoryField('mode', event.target.value as TrajectoryMode)}>
          <option value="approach_target">Approach target</option>
          <option value="retreat_from_target">Retreat from target</option>
          <option value="oscillate">Oscillate between bounds</option>
          <option value="rise_then_reset">Rise then reset</option>
        </select>
      </label>
      <label>INITIAL PULSES
        <input type="number" min="0" max={generatorSteps} value={trajectoryDraft.initial_value} onChange={event => trajectoryField('initial_value', Number(event.target.value))}/>
      </label>
      <label>AMOUNT
        <input type="number" min="1" max={generatorSteps} value={trajectoryDraft.amount} onChange={event => trajectoryField('amount', Number(event.target.value))}/>
      </label>
      <label>EVERY CYCLES
        <input type="number" min="1" max="65535" value={trajectoryDraft.every_cycles} onChange={event => trajectoryField('every_cycles', Number(event.target.value))}/>
      </label>
      {targetMode && <label>TARGET PULSES
        <input type="number" min="0" max={generatorSteps} value={trajectoryDraft.target_value} onChange={event => trajectoryField('target_value', Number(event.target.value))}/>
      </label>}
      {trajectoryDraft.mode === 'oscillate' && <>
        <label>LOWER<input type="number" min="0" max={generatorSteps} value={trajectoryDraft.lower} onChange={event => trajectoryField('lower', Number(event.target.value))}/></label>
        <label>UPPER<input type="number" min="0" max={generatorSteps} value={trajectoryDraft.upper} onChange={event => trajectoryField('upper', Number(event.target.value))}/></label>
      </>}
      {trajectoryDraft.mode === 'rise_then_reset' && <>
        <label>RESET AT<input type="number" min="1" max={generatorSteps} value={trajectoryDraft.reset_at} onChange={event => trajectoryField('reset_at', Number(event.target.value))}/></label>
        <label>RESET TO<input type="number" min="0" max={generatorSteps} value={trajectoryDraft.reset_to} onChange={event => trajectoryField('reset_to', Number(event.target.value))}/></label>
      </>}
      <label>MEMORY
        <input type="number" min="1" max="256" value={trajectoryDraft.history_capacity} onChange={event => trajectoryField('history_capacity', Number(event.target.value))}/>
      </label>
    </div>
    <div className="generator-actions">
      <button disabled={!selectedLane || playing || !trajectoryValid} onClick={onApplyTrajectory}>
        {selectedEvolution && isTrajectoryMode(selectedEvolution.mode)
          ? 'UPDATE DIRECTED TRAJECTORY' : 'USE DIRECTED TRAJECTORY'}
      </button>
      <span>REPLACES THE ACTIVE PULSE EVOLUTION MODE</span>
    </div>
    <h3 className="evolution-subhead">WEIGHTED URN + FATIGUE</h3>
    <div className="generator-grid urn-grid">
      <label>PULSE CHOICES
        <input
          type="text"
          value={urnDraft.values}
          aria-invalid={!urnValid}
          onChange={event => onUrnDraft({ ...urnDraft, values: event.target.value })}
        />
      </label>
      <label>BASE WEIGHTS
        <input
          type="text"
          value={urnDraft.weights}
          aria-invalid={!urnValid}
          onChange={event => onUrnDraft({ ...urnDraft, weights: event.target.value })}
        />
      </label>
      <label>FATIGUE /1000
        <input type="number" min="1" max="1000" value={urnDraft.fatigue_milli} onChange={event => onUrnDraft({ ...urnDraft, fatigue_milli: Number(event.target.value) })}/>
      </label>
      <label>RECOVERY /1000
        <input type="number" min="1" max="1000" value={urnDraft.recovery_milli} onChange={event => onUrnDraft({ ...urnDraft, recovery_milli: Number(event.target.value) })}/>
      </label>
      <label>SEED OFFSET
        <input type="text" inputMode="numeric" value={urnDraft.seed_offset} aria-invalid={!urnSeedValid} onChange={event => onUrnDraft({ ...urnDraft, seed_offset: event.target.value })}/>
      </label>
      <label>MEMORY
        <input type="number" min="1" max="256" value={urnDraft.history_capacity} onChange={event => onUrnDraft({ ...urnDraft, history_capacity: Number(event.target.value) })}/>
      </label>
    </div>
    <div className="generator-actions">
      <button disabled={!selectedLane || playing || !urnValid} onClick={onApplyUrn}>
        {selectedEvolution?.mode === 'weighted_urn' ? 'UPDATE WEIGHTED URN' : 'USE WEIGHTED URN'}
      </button>
      <span>{selectedEvolution?.mode === 'weighted_urn' ? 'ACTIVE EVOLUTION MODE' : 'REPLACES DENSITY RECOVERY'}</span>
    </div>
    {state && <div className="evolution-state">
      <b>CYCLE {state.cycle_index} / {state.value} PULSES</b>
      <span>STEP {state.previous_step >= 0 ? '+' : ''}{state.previous_step}</span>
      <span>HIGH {state.consecutive_high_cycles}</span>
      <span>RECOVERY {state.recovery_remaining}</span>
      <code>{state.recent_values.join(' -> ')}</code>
      {selectedEvolution?.mode === 'weighted_urn' && <code>
        WEIGHTS {selectedEvolution.urn_values.map((value, index) =>
          `${value}:${((state.urn_effective_weights[index] ?? 0) / 1000).toFixed(2)}`
        ).join(' / ')}
      </code>}
    </div>}
    <p>Evolution memory is bounded and deterministic. Directed trajectories approach or retreat from a value, reflect between authored bounds, or rise and reset as a repeatable phrase shape. Density Recovery and Weighted Urn remain available for threshold memory and fatiguing choices.</p>
  </>;
}
