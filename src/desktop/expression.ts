import type { ExpressionKind } from './contracts';

export const expressionKinds: ExpressionKind[] = [
  'control_change',
  'pitch_bend',
  'channel_pressure',
  'poly_pressure',
  'program_change',
];

export const expressionMeta: Record<ExpressionKind, {
  label: string;
  primary: string;
  primaryMax: number;
  secondary: string | null;
  defaults: [number, number];
}> = {
  control_change: {
    label: 'CC', primary: 'Controller', primaryMax: 127, secondary: 'Value', defaults: [1, 64],
  },
  pitch_bend: {
    label: 'Pitch bend', primary: '14-bit value', primaryMax: 16383, secondary: null, defaults: [8192, 0],
  },
  channel_pressure: {
    label: 'Channel pressure', primary: 'Pressure', primaryMax: 127, secondary: null, defaults: [64, 0],
  },
  poly_pressure: {
    label: 'Poly pressure', primary: 'Note', primaryMax: 127, secondary: 'Pressure', defaults: [60, 64],
  },
  program_change: {
    label: 'Program change', primary: 'Program', primaryMax: 127, secondary: null, defaults: [0, 0],
  },
};
