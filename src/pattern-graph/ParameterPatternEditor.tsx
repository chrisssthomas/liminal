export type ParameterMode =
  | 'constant'
  | 'sequence'
  | 'seeded_range'
  | 'shuffled_bag'
  | 'weighted_choice'
  | 'linear_ramp'
  | 'triangle_lfo';

export type ParameterPatternState = {
  mode: ParameterMode;
  values: number[];
  weights: number[];
  minimum: number;
  maximum: number;
  cycles: number;
  looped: boolean;
  seedOffset: number;
  phase: number;
};

export function ParameterPatternEditor(props: {
  label: string;
  ariaPrefix: string;
  baseValue: number;
  seedFallback: number;
  pattern: ParameterPatternState;
  disabled: boolean;
  onChange: (pattern: ParameterPatternState) => void;
}) {
  const update = (patch: Partial<ParameterPatternState>) => {
    props.onChange({ ...props.pattern, ...patch });
  };

  return <div className="parameter-pattern">
    <span>{props.label}</span>
    <select
      aria-label={props.ariaPrefix + ' pattern'}
      value={props.pattern.mode}
      disabled={props.disabled}
      onChange={event => {
        const mode = event.target.value as ParameterMode;
        const isValueList = mode === 'sequence' || mode === 'shuffled_bag' || mode === 'weighted_choice';
        props.onChange({
          ...props.pattern,
          mode,
          values: isValueList
            ? [props.baseValue, props.baseValue + 1]
            : props.pattern.values,
          weights: mode === 'weighted_choice' ? [1, 1] : props.pattern.weights,
          minimum: props.baseValue,
          maximum: props.baseValue,
          cycles: mode === 'triangle_lfo' ? 4 : 8,
          looped: mode === 'sequence',
          seedOffset: props.seedFallback,
          phase: 0,
        });
      }}
    >
      <option value="constant">Constant</option>
      <option value="sequence">Sequence</option>
      <option value="seeded_range">Seeded Range</option>
      <option value="shuffled_bag">Shuffled Bag / No Repeat</option>
      <option value="weighted_choice">Seeded Weighted Choice</option>
      <option value="linear_ramp">Linear Ramp</option>
      <option value="triangle_lfo">Triangle LFO</option>
    </select>
    {(props.pattern.mode === 'sequence' || props.pattern.mode === 'shuffled_bag'
      || props.pattern.mode === 'weighted_choice') && <input
      key={props.ariaPrefix + ':' + props.pattern.mode + ':' + props.pattern.values.join(',')}
      aria-label={props.ariaPrefix + ' values'}
      defaultValue={props.pattern.values.join(',')}
      disabled={props.disabled}
      onBlur={event => {
        const values = event.currentTarget.value
          .split(',')
          .map(value => Number(value.trim()))
          .filter(Number.isSafeInteger);
        if (values.length) update({ values });
      }}
    />}
    {props.pattern.mode === 'shuffled_bag' && <small>
      Unique values; every eligible cycle consumes one deterministic bag entry without an immediate repeat.
    </small>}
    {props.pattern.mode === 'weighted_choice' && <>
      <input
        key={props.ariaPrefix + ':weights:' + props.pattern.weights.join(',')}
        aria-label={props.ariaPrefix + ' weights'}
        defaultValue={props.pattern.weights.join(',')}
        disabled={props.disabled}
        onBlur={event => {
          const weights = event.currentTarget.value
            .split(',')
            .map(value => Number(value.trim()))
            .filter(value => Number.isSafeInteger(value) && value > 0 && value <= 65_535);
          if (weights.length) update({ weights });
        }}
      />
      <small>One positive weight per value. Selection is stable for project, graph, node, and cycle.</small>
    </>}
    {(props.pattern.mode === 'seeded_range'
      || props.pattern.mode === 'linear_ramp'
      || props.pattern.mode === 'triangle_lfo') && <>
      <input
        aria-label={props.ariaPrefix + ' minimum'}
        type="number"
        value={props.pattern.minimum}
        disabled={props.disabled}
        onChange={event => update({ minimum: Number(event.target.value) })}
      />
      <input
        aria-label={props.ariaPrefix + ' maximum'}
        type="number"
        value={props.pattern.maximum}
        disabled={props.disabled}
        onChange={event => update({ maximum: Number(event.target.value) })}
      />
    </>}
    {(props.pattern.mode === 'linear_ramp'
      || props.pattern.mode === 'triangle_lfo') && <input
      aria-label={props.ariaPrefix + ' cycles'}
      type="number"
      min="1"
      value={props.pattern.cycles}
      disabled={props.disabled}
      onChange={event => update({ cycles: Number(event.target.value) })}
    />}
    {(props.pattern.mode === 'sequence'
      || props.pattern.mode === 'linear_ramp') && <label className="parameter-loop">
      <input
        type="checkbox"
        checked={props.pattern.looped}
        disabled={props.disabled}
        onChange={event => update({ looped: event.target.checked })}
      /> LOOP
    </label>}
    {(props.pattern.mode === 'seeded_range'
      || props.pattern.mode === 'shuffled_bag'
      || props.pattern.mode === 'weighted_choice') && <input
      aria-label={props.ariaPrefix + ' seed offset'}
      type="number"
      min="0"
      value={props.pattern.seedOffset}
      disabled={props.disabled}
      onChange={event => update({ seedOffset: Number(event.target.value) })}
    />}
    {props.pattern.mode === 'triangle_lfo' && <input
      aria-label={props.ariaPrefix + ' phase'}
      type="number"
      min="0"
      max={Math.max(0, props.pattern.cycles - 1)}
      value={props.pattern.phase}
      disabled={props.disabled}
      onChange={event => update({ phase: Number(event.target.value) })}
    />}
  </div>;
}