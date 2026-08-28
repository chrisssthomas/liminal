import { useState } from 'react';
import type { Note, Time } from '../desktop/contracts';
import { StepGridEditor } from './StepGridEditor';

const fixture: Note[] = [
  { id: '1', start: { numerator: 0, denominator: 1 }, duration: { numerator: 1, denominator: 4 }, pitch: 60, velocity: 112, channel: 0, timing_offset_micros: 0 },
  { id: '2', start: { numerator: 3, denominator: 4 }, duration: { numerator: 1, denominator: 4 }, pitch: 64, velocity: 96, channel: 0, timing_offset_micros: 0 },
  { id: '3', start: { numerator: 7, denominator: 4 }, duration: { numerator: 1, denominator: 4 }, pitch: 67, velocity: 104, channel: 0, timing_offset_micros: 0 },
];

export function StepGridPreview() {
  const [notes, setNotes] = useState(fixture);
  const [nextId, setNextId] = useState(4);

  const add = (start: Time, duration: Time, pitch: number, velocity: number) => {
    setNotes(current => [...current, {
      id: String(nextId),
      start,
      duration,
      pitch,
      velocity,
      channel: 0,
      timing_offset_micros: 0,
    }]);
    setNextId(value => value + 1);
  };

  return <div className="step-grid-preview">
    <h1>LIMINAL GRID DEVELOPMENT PREVIEW</h1>
    <p>15-step pattern, exact length 15/4 beats. Every edit uses the production grid component.</p>
    <StepGridEditor
      notes={notes}
      patternLength={{ numerator: 15, denominator: 4 }}
      onAdd={add}
      onDelete={id => setNotes(current => current.filter(note => note.id !== id))}
    />
  </div>;
}
