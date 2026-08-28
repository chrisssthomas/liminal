import type {
  MotifLane, MotifLaneRequest, MotifVariation, MotifVariationKind,
  MotifVariationRequest, MotifVariationRequestKind, Time,
} from '../desktop/contracts';

export type MotifVariationDraft = {
  id: number;
  name: string;
  weight: number;
  kind: MotifVariationKind;
  arguments: string;
};

export type MotifDraft = {
  laneId: number | null;
  name: string;
  anchorPitch: number;
  intervals: string;
  rhythm: string;
  durations: string;
  accents: string;
  scaleRoot: number;
  scalePitchClassMask: number;
  lowestNote: number;
  highestNote: number;
  maximumLeap: number;
  variations: MotifVariationDraft[];
  minimumIdentityMilli: number;
  recentHistoryCapacity: number;
  recentHistoryPenalty: number;
  seedOffset: string;
  channel: number;
  enabled: boolean;
};

const fraction = (time: Time) => `${time.numerator}/${time.denominator}`;

export function parseTime(value: string): Time {
  const [numeratorText, denominatorText, ...rest] = value.trim().split('/');
  const numerator = Number(numeratorText);
  const denominator = Number(denominatorText ?? '1');
  if (rest.length || !Number.isInteger(numerator) || !Number.isInteger(denominator) || denominator <= 0) {
    throw new Error(`Invalid musical time "${value}"; use numerator/denominator.`);
  }
  return { numerator, denominator };
}

export function parseIntegerList(value: string, label: string): number[] {
  const parsed = value.split(',').map(part => Number(part.trim()));
  if (!parsed.length || parsed.some(item => !Number.isInteger(item))) {
    throw new Error(`${label} must be a comma-separated integer list.`);
  }
  return parsed;
}

function parseTimeList(value: string, label: string): Time[] {
  const parts = value.split(',').map(part => part.trim()).filter(Boolean);
  if (!parts.length) throw new Error(`${label} cannot be empty.`);
  return parts.map(parseTime);
}

function variationArguments(variation: MotifVariation): string {
  switch (variation.kind) {
    case 'exact_repeat': return '';
    case 'transpose': return String(variation.semitones ?? 0);
    case 'rhythmic_displacement': return fraction(variation.offset ?? { numerator: 0, denominator: 1 });
    case 'interval_scale': return `${variation.numerator ?? 1}/${variation.denominator ?? 1}`;
    case 'contour_remap': return String(variation.span_semitones ?? 7);
    case 'fragment': return `${variation.start_attack ?? 0}, ${variation.attack_count ?? 2}`;
    case 'completion': return String(variation.attack_count ?? 2);
    case 'answer': return `${variation.transpose ?? 0}, ${variation.invert_contour ?? false}`;
    case 'ornament_insertion': return `${variation.every_attacks ?? 2}, ${variation.interval ?? 1}`;
    case 'cadence_adjustment': return String(variation.target_pitch_class ?? 0);
  }
}

function defaultVariations(): MotifVariationDraft[] {
  const rows: Array<[MotifVariationKind, string, number, string]> = [
    ['exact_repeat', 'Statement', 12, ''],
    ['transpose', 'Fifth above', 5, '7'],
    ['rhythmic_displacement', 'Late shadow', 4, '1/8'],
    ['interval_scale', 'Expanded contour', 3, '3/2'],
    ['contour_remap', 'Narrow contour', 4, '7'],
    ['fragment', 'Middle fragment', 5, '1, 2'],
    ['completion', 'Completion', 3, '3'],
    ['answer', 'Inverted answer', 7, '5, true'],
    ['ornament_insertion', 'Passing ornaments', 4, '2, 1'],
    ['cadence_adjustment', 'Cadence home', 5, '2'],
  ];
  return rows.map(([kind, name, weight, argumentsText], index) => ({
    id: index + 1, name, weight, kind, arguments: argumentsText,
  }));
}

export function draftFromLane(lane: MotifLane | null): MotifDraft {
  if (!lane) {
    return {
      laneId: null,
      name: 'Question and answer',
      anchorPitch: 62,
      intervals: '2, -1, 4',
      rhythm: '0/1, 1/4, 1/2, 3/4',
      durations: '1/8',
      accents: '105, 82, 94, 112',
      scaleRoot: 2,
      scalePitchClassMask: 2741,
      lowestNote: 50,
      highestNote: 86,
      maximumLeap: 12,
      variations: defaultVariations(),
      minimumIdentityMilli: 350,
      recentHistoryCapacity: 6,
      recentHistoryPenalty: 220,
      seedOffset: '77',
      channel: 1,
      enabled: true,
    };
  }
  return {
    laneId: lane.id,
    name: lane.name,
    anchorPitch: lane.anchor_pitch,
    intervals: lane.intervals.join(', '),
    rhythm: lane.rhythm.map(fraction).join(', '),
    durations: lane.durations.map(fraction).join(', '),
    accents: lane.accents.join(', '),
    scaleRoot: lane.scale_root,
    scalePitchClassMask: lane.scale_pitch_class_mask,
    lowestNote: lane.lowest_note,
    highestNote: lane.highest_note,
    maximumLeap: lane.maximum_leap,
    variations: lane.variations.map(variation => ({
      id: variation.id,
      name: variation.name,
      weight: variation.weight,
      kind: variation.kind,
      arguments: variationArguments(variation),
    })),
    minimumIdentityMilli: lane.minimum_identity_milli,
    recentHistoryCapacity: lane.recent_history_capacity,
    recentHistoryPenalty: lane.recent_history_penalty,
    seedOffset: lane.seed_offset,
    channel: lane.channel,
    enabled: lane.enabled,
  };
}

const integer = (value: string, label: string) => {
  const parsed = Number(value.trim());
  if (!Number.isInteger(parsed)) throw new Error(`${label} must be an integer.`);
  return parsed;
};

function variationKind(draft: MotifVariationDraft): MotifVariationRequestKind {
  const parts = draft.arguments.split(',').map(part => part.trim());
  switch (draft.kind) {
    case 'exact_repeat': return { kind: 'exact_repeat' };
    case 'transpose': return { kind: 'transpose', semitones: integer(parts[0], 'Transpose') };
    case 'rhythmic_displacement': return { kind: 'rhythmic_displacement', offset: parseTime(parts[0]) };
    case 'interval_scale': {
      const value = parseTime(parts[0]);
      return { kind: 'interval_scale', numerator: value.numerator, denominator: value.denominator };
    }
    case 'contour_remap': return { kind: 'contour_remap', spanSemitones: integer(parts[0], 'Contour span') };
    case 'fragment': return {
      kind: 'fragment', startAttack: integer(parts[0], 'Fragment start'),
      attackCount: integer(parts[1], 'Fragment count'),
    };
    case 'completion': return { kind: 'completion', attackCount: integer(parts[0], 'Completion count') };
    case 'answer': return {
      kind: 'answer', transpose: integer(parts[0], 'Answer transpose'),
      invertContour: parts[1]?.toLowerCase() === 'true',
    };
    case 'ornament_insertion': return {
      kind: 'ornament_insertion', everyAttacks: integer(parts[0], 'Ornament spacing'),
      interval: integer(parts[1], 'Ornament interval'),
    };
    case 'cadence_adjustment': return {
      kind: 'cadence_adjustment', targetPitchClass: integer(parts[0], 'Cadence pitch class'),
    };
  }
}

export function requestFromDraft(
  draft: MotifDraft,
  trackId: number,
  patternId: number,
): MotifLaneRequest {
  const variations: MotifVariationRequest[] = draft.variations.map(variation => ({
    id: variation.id,
    name: variation.name,
    weight: variation.weight,
    variation: variationKind(variation),
  }));
  return {
    lane_id: draft.laneId,
    name: draft.name,
    track_id: trackId,
    pattern_id: patternId,
    anchor_pitch: draft.anchorPitch,
    intervals: parseIntegerList(draft.intervals, 'Intervals'),
    rhythm: parseTimeList(draft.rhythm, 'Rhythm'),
    durations: parseTimeList(draft.durations, 'Durations'),
    accents: parseIntegerList(draft.accents, 'Accents'),
    scale_root: draft.scaleRoot,
    scale_pitch_class_mask: draft.scalePitchClassMask,
    lowest_note: draft.lowestNote,
    highest_note: draft.highestNote,
    maximum_leap: draft.maximumLeap,
    variations,
    minimum_identity_milli: draft.minimumIdentityMilli,
    recent_history_capacity: draft.recentHistoryCapacity,
    recent_history_penalty: draft.recentHistoryPenalty,
    seed_offset: draft.seedOffset,
    channel: draft.channel,
    enabled: draft.enabled,
  };
}

export const variationArgumentHint: Record<MotifVariationKind, string> = {
  exact_repeat: '—', transpose: 'semitones', rhythmic_displacement: 'offset (1/8)',
  interval_scale: 'ratio (3/2)', contour_remap: 'span', fragment: 'start, count',
  completion: 'count', answer: 'transpose, invert', ornament_insertion: 'every, interval',
  cadence_adjustment: 'pitch class',
};

export const motifVariationKinds: MotifVariationKind[] = [
  'exact_repeat', 'transpose', 'rhythmic_displacement', 'interval_scale',
  'contour_remap', 'fragment', 'completion', 'answer', 'ornament_insertion',
  'cadence_adjustment',
];