import type { PatternTransformKind } from '../desktop/contracts';

export type TransformCatalogEntry = {
  kind: PatternTransformKind;
  label: string;
  primaryLabel?: string;
  secondaryLabel?: string;
};

export type TransformCatalogGroup = {
  label: string;
  entries: TransformCatalogEntry[];
};

export const transformCatalog: TransformCatalogGroup[] = [
  {
    label: 'Structural',
    entries: [
      { kind: 'rotate', label: 'Rational Rotate', primaryLabel: 'OFFSET' },
      { kind: 'reverse', label: 'Reverse Onsets' },
      { kind: 'mirror_time', label: 'Mirror Note Bodies' },
      { kind: 'stretch', label: 'Time Stretch', primaryLabel: 'FACTOR /1000' },
      { kind: 'compress', label: 'Time Compress', primaryLabel: 'FACTOR /1000' },
      { kind: 'repeat', label: 'Repeat', primaryLabel: 'TIMES' },
      { kind: 'stutter', label: 'Slice Stutter', primaryLabel: 'SLICES', secondaryLabel: 'SOURCE INDEX' },
      { kind: 'mask', label: 'Step Mask', primaryLabel: 'STEPS', secondaryLabel: 'BIT MASK' },
      { kind: 'fragment', label: 'Fragment', primaryLabel: 'PARTS', secondaryLabel: 'INDEX' },
      { kind: 'crop', label: 'Crop Region', primaryLabel: 'PARTS', secondaryLabel: 'INDEX' },
      {
        kind: 'polymetric_remap',
        label: 'Polymetric Remap',
        primaryLabel: 'SOURCE STEPS',
        secondaryLabel: 'TARGET STEPS',
      },
      { kind: 'event_redistribute', label: 'Event Redistribution' },
      {
        kind: 'interlocking_complement',
        label: 'Interlocking Complement',
        primaryLabel: 'STEPS',
        secondaryLabel: 'BIT MASK',
      },
    ],
  },
  {
    label: 'Rhythm and dynamics',
    entries: [
      {
        kind: 'euclidean_redistribute',
        label: 'Euclidean Redistribute',
        primaryLabel: 'PULSES',
        secondaryLabel: 'STEPS',
      },
      {
        kind: 'euclidean_accent',
        label: 'Euclidean Accent',
        primaryLabel: 'PULSES',
        secondaryLabel: 'STEPS',
      },
      {
        kind: 'tuplet_subdivision',
        label: 'Tuplet Subdivision',
        primaryLabel: 'NOTES',
        secondaryLabel: 'IN SPACE OF',
      },
      {
        kind: 'phrase_boundary_fill',
        label: 'Phrase-Boundary Fill',
        primaryLabel: 'STEPS',
        secondaryLabel: 'ENDING CELLS',
      },      {
        kind: 'accent_map',
        label: 'Accent Map',
        primaryLabel: 'STEPS',
        secondaryLabel: 'BIT MASK',
      },
      {
        kind: 'ghost_derive',
        label: 'Ghost-Note Derive',
        primaryLabel: 'PROBABILITY /1000',
        secondaryLabel: 'VELOCITY /1000',
      },
      { kind: 'tie_adjacent', label: 'Tie Adjacent', primaryLabel: 'MAX GAP /1000' },
      { kind: 'release_shape', label: 'Release Shape', primaryLabel: 'VELOCITY /1000' },
      {
        kind: 'velocity_articulation',
        label: 'Velocity Articulation',
        primaryLabel: 'THRESHOLD',
        secondaryLabel: 'GATE /1000',
      },      { kind: 'ratchet', label: 'Ratchet', primaryLabel: 'COUNT', secondaryLabel: 'GATE /1000' },
      { kind: 'swing', label: 'Exact Swing', primaryLabel: 'STEPS', secondaryLabel: 'AMOUNT /1000' },
      { kind: 'density_fill', label: 'Density Fill', primaryLabel: 'STEPS', secondaryLabel: 'PROBABILITY /1000' },
      { kind: 'duration_gate', label: 'Duration Gate', primaryLabel: 'GATE /1000' },
      { kind: 'timing_nudge', label: 'Timing Nudge', primaryLabel: 'MICROSECONDS' },
      { kind: 'flam', label: 'Flam', primaryLabel: 'DELAY US', secondaryLabel: 'VELOCITY /1000' },
      { kind: 'velocity_scale', label: 'Velocity Scale', primaryLabel: 'SCALE /1000' },
      { kind: 'velocity_curve', label: 'Velocity Curve', primaryLabel: 'MIDPOINT OUTPUT' },
      { kind: 'legato', label: 'Per-Pitch Legato', primaryLabel: 'OVERLAP /1000' },
      { kind: 'repetition_velocity', label: 'Repetition Velocity', primaryLabel: 'RATIO /1000' },
      { kind: 'seeded_thin', label: 'Seeded Thin', primaryLabel: 'PROBABILITY /1000' },
      {
        kind: 'phrase_density',
        label: 'Phrase Density Rise',
        primaryLabel: 'PROBABILITY /1000',
        secondaryLabel: 'PHRASE CYCLES',
      },
    ],
  },
  {
    label: 'Pitch',
    entries: [
      { kind: 'transpose', label: 'Transpose', primaryLabel: 'SEMITONES' },
      { kind: 'invert_pitch', label: 'Invert Around Axis', primaryLabel: 'AXIS NOTE' },
      { kind: 'octave_displace', label: 'Octave Displace', primaryLabel: 'OCTAVES' },
      { kind: 'pedal_tone', label: 'Pedal Tone', primaryLabel: 'MIDI NOTE' },
      {
        kind: 'pitch_class_mask',
        label: 'Pitch-Class Mask',
        primaryLabel: 'ROOT CLASS',
        secondaryLabel: '12-BIT MASK',
      },
      {
        kind: 'scale_quantize',
        label: 'Scale Quantize',
        primaryLabel: 'ROOT CLASS',
        secondaryLabel: '12-BIT MASK',
      },
      { kind: 'register_fold', label: 'Register Fold', primaryLabel: 'LOW NOTE', secondaryLabel: 'HIGH NOTE' },
      { kind: 'limit_leap', label: 'Maximum Leap', primaryLabel: 'SEMITONES' },
      { kind: 'interval_remap', label: 'Interval Remap', primaryLabel: 'SOURCE INTERVAL', secondaryLabel: 'TARGET INTERVAL' },
    ],
  },
];

const entriesByKind = new Map(
  transformCatalog.flatMap(group => group.entries).map(entry => [entry.kind, entry]),
);

export function transformCatalogEntry(kind: PatternTransformKind): TransformCatalogEntry {
  return entriesByKind.get(kind) ?? { kind, label: kind.replaceAll('_', ' ') };
}
