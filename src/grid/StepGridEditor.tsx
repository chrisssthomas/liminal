import { useMemo, useState } from 'react';
import type { Note, Time } from '../desktop/contracts';
import './step-grid.css';

type Props = {
  notes: Note[];
  patternLength: Time;
  disabled?: boolean;
  onAdd: (start: Time, duration: Time, pitch: number, velocity: number) => void | Promise<void>;
  onDelete: (eventId: string) => void | Promise<void>;
};

const commonStepCounts = [8, 12, 15, 16, 21, 24, 32, 48, 64];

function gcd(left: number, right: number) {
  let a = Math.abs(left);
  let b = Math.abs(right);
  while (b !== 0) [a, b] = [b, a % b];
  return a || 1;
}

function normalizeTime(numerator: number, denominator: number): Time {
  const divisor = gcd(numerator, denominator);
  return { numerator: numerator / divisor, denominator: denominator / divisor };
}

function gridTime(patternLength: Time, step: number, steps: number) {
  return normalizeTime(
    patternLength.numerator * step,
    patternLength.denominator * steps,
  );
}

const formatTime = (time: Time) => `${time.numerator}/${time.denominator}`;
const cellKey = (pitch: number, time: Time) => `${pitch}:${formatTime(time)}`;
const boundedInteger = (raw: string, minimum: number, maximum: number, fallback: number) => {
  const value = Number(raw);
  return Number.isFinite(value)
    ? Math.max(minimum, Math.min(maximum, Math.trunc(value)))
    : fallback;
};const inferredStepCount = (patternLength: Time) => {
  const sixteenths = patternLength.numerator * 4;
  if (Number.isSafeInteger(sixteenths)
    && sixteenths % patternLength.denominator === 0) {
    const steps = sixteenths / patternLength.denominator;
    if (steps >= 1 && steps <= 64) return steps;
  }
  return 16;
};const inferredLowPitch = (notes: Note[]) => {
  if (notes.length === 0) return 48;
  const minimum = Math.min(...notes.map(note => note.pitch));
  return Math.max(0, Math.min(112, minimum));
};

export function StepGridEditor({ notes, patternLength, disabled, onAdd, onDelete }: Props) {
  const [steps, setSteps] = useState(() => inferredStepCount(patternLength));
  const [lowPitch, setLowPitch] = useState(() => inferredLowPitch(notes));
  const [rowCount, setRowCount] = useState(16);
  const [velocity, setVelocity] = useState(100);
  const [busyCell, setBusyCell] = useState<string | null>(null);
  const pitches = useMemo(
    () => Array.from({ length: rowCount }, (_, index) => lowPitch + rowCount - index - 1)
      .filter(pitch => pitch <= 127),
    [lowPitch, rowCount],
  );
  const starts = useMemo(
    () => Array.from({ length: steps }, (_, index) => gridTime(patternLength, index, steps)),
    [patternLength, steps],
  );
  const duration = useMemo(() => gridTime(patternLength, 1, steps), [patternLength, steps]);
  const notesByCell = useMemo(() => new Map(
    notes.map(note => [cellKey(note.pitch, note.start), note]),
  ), [notes]);

  const toggle = async (pitch: number, step: number) => {
    const start = starts[step];
    const existing = notesByCell.get(cellKey(pitch, start));
    const key = `${pitch}:${step}`;
    setBusyCell(key);
    try {
      if (existing) await onDelete(existing.id);
      else await onAdd(start, duration, pitch, velocity);
    } finally {
      setBusyCell(null);
    }
  };

  return <div className="step-grid-editor">
    <div className="step-grid-controls">
      <label>STEPS
        <input
          type="number"
          min="1"
          max="64"
          list="liminal-step-counts"
          value={steps}
          onChange={event => setSteps(boundedInteger(event.target.value, 1, 64, steps))}
        />
        <datalist id="liminal-step-counts">
          {commonStepCounts.map(count => <option key={count} value={count}/>) }
        </datalist>
      </label>
      <label>LOW NOTE
        <input
          type="number"
          min="0"
          max="127"
          value={lowPitch}
          onChange={event => setLowPitch(boundedInteger(event.target.value, 0, 127, lowPitch))}
        />
      </label>
      <label>ROWS
        <input
          type="number"
          min="1"
          max="32"
          value={rowCount}
          onChange={event => setRowCount(boundedInteger(event.target.value, 1, 32, rowCount))}
        />
      </label>
      <label>VELOCITY
        <input
          type="number"
          min="1"
          max="127"
          value={velocity}
          onChange={event => setVelocity(boundedInteger(event.target.value, 1, 127, velocity))}
        />
      </label>
      <span>{formatTime(patternLength)} PATTERN / {formatTime(duration)} CELL</span>
    </div>
    {disabled && <p className="step-grid-readonly">
      Transform preview is read-only. Freeze the graph before editing grid cells.
    </p>}
    <div className="step-grid-scroll">
      <div
        className="step-grid"
        style={{ gridTemplateColumns: `54px repeat(${steps}, minmax(25px, 1fr))` }}
      >
        <span className="step-grid-corner">MIDI</span>
        {starts.map((start, step) => <span className="step-grid-step" key={`head:${step}`}>
          <b>{step + 1}</b>
          <small>{formatTime(start)}</small>
        </span>)}
        {pitches.map(pitch => <div className="step-grid-row" key={pitch}>
          <span className="step-grid-pitch">{pitch}</span>
          {starts.map((start, step) => {
            const note = notesByCell.get(cellKey(pitch, start));

            const key = `${pitch}:${step}`;
            return <button
              key={key}
              className={note ? 'step-grid-cell active' : 'step-grid-cell'}
              aria-label={`${note ? 'Remove' : 'Add'} MIDI note ${pitch} at ${formatTime(start)}`}
              title={note
                ? `Note ${note.id} / velocity ${note.velocity} / duration ${formatTime(note.duration)}`
                : `Add note ${pitch} at ${formatTime(start)}`}
              disabled={disabled || busyCell !== null}
              onClick={() => void toggle(pitch, step)}
            >{note ? note.velocity : ''}</button>;
          })}
        </div>)}
      </div>
    </div>
  </div>;
}
