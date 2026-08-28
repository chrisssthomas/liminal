import type {
  CrossTrackRelationship, CrossTrackRelationshipRequest, CrossTrackRule, Time,
} from '../desktop/contracts';

export type RelationshipKind = CrossTrackRule['kind'];
export const relationshipKinds: RelationshipKind[] = [
  'align_attacks', 'fill_gaps', 'avoid_attacks', 'answer', 'density_control',
  'near_miss_ghosts',
];

export const relationshipDescription: Record<RelationshipKind, string> = {
  align_attacks: 'Pull nearby target attacks onto source attacks while preserving note duration.',
  fill_gaps: 'Remove target collisions so the target occupies the spaces around source attacks.',
  avoid_attacks: 'Keep the target clear of source attacks by a precise rational clearance.',
  answer: 'Generate delayed, transposed responses from eligible source notes.',
  density_control: 'Convert source attack density into a sampled target CC stream.',
  near_miss_ghosts: 'Place quiet source-relative ghosts just ahead of or behind attacks.',
};

export type RelationshipDraft = {
  id: number | null;
  name: string;
  sourceTrackIds: number[];
  kind: RelationshipKind;
  sourcePitches: string;
  primaryTime: string;
  duration: string;
  probabilityMilli: number;
  transpose: number;
  maximumAnswers: number;
  channel: number;
  controller: number;
  minimum: number;
  maximum: number;
  referenceAttacks: number;
  pitch: number;
  velocity: number;
  seedOffset: string;
  enabled: boolean;
};

export function defaultRelationshipDraft(): RelationshipDraft {
  return {
    id: null, name: 'Kick / bass negotiation', sourceTrackIds: [], kind: 'avoid_attacks',
    sourcePitches: '36', primaryTime: '1/16', duration: '1/16', probabilityMilli: 1000,
    transpose: 12, maximumAnswers: 8, channel: 0, controller: 74, minimum: 16,
    maximum: 112, referenceAttacks: 4, pitch: 38, velocity: 42, seedOffset: '0', enabled: true,
  };
}

function timeText(time: Time): string {
  return `${time.numerator}/${time.denominator}`;
}

export function draftFromRelationship(item: CrossTrackRelationship | null): RelationshipDraft {
  if (!item) return defaultRelationshipDraft();
  const draft = { ...defaultRelationshipDraft(), id: item.id, name: item.name,
    sourceTrackIds: [...item.source_track_ids], kind: item.rule.kind,
    seedOffset: item.seed_offset, enabled: item.enabled };
  const rule = item.rule;
  if ('source_pitches' in rule) draft.sourcePitches = rule.source_pitches.join(', ');
  if ('probability_milli' in rule) draft.probabilityMilli = rule.probability_milli;
  if ('channel' in rule) draft.channel = rule.channel;
  switch (rule.kind) {
    case 'align_attacks': draft.primaryTime = timeText(rule.maximum_distance); break;
    case 'fill_gaps': case 'avoid_attacks': draft.primaryTime = timeText(rule.clearance); break;
    case 'answer':
      draft.primaryTime = timeText(rule.delay); draft.transpose = rule.transpose;
      draft.maximumAnswers = rule.maximum_answers; break;
    case 'density_control':
      draft.primaryTime = timeText(rule.sample_step); draft.controller = rule.controller;
      draft.minimum = rule.minimum; draft.maximum = rule.maximum;
      draft.referenceAttacks = rule.reference_attacks; break;
    case 'near_miss_ghosts':
      draft.primaryTime = timeText(rule.offset); draft.duration = timeText(rule.duration);
      draft.pitch = rule.pitch; draft.velocity = rule.velocity; break;
  }
  return draft;
}

function parseTime(value: string, label: string): Time {
  const match = value.trim().match(/^(-?\d+)\s*\/\s*(\d+)$/);
  if (!match || Number(match[2]) === 0) throw new Error(`${label} must be an exact fraction such as 1/16`);
  return { numerator: Number(match[1]), denominator: Number(match[2]) };
}

function pitches(value: string): number[] {
  const parsed = value.split(/[\s,]+/).filter(Boolean).map(Number);
  if (parsed.some(value => !Number.isInteger(value) || value < 0 || value > 127)) {
    throw new Error('source pitches must be MIDI integers from 0 to 127');
  }
  return [...new Set(parsed)].sort((a, b) => a - b);
}

export function requestFromRelationshipDraft(
  draft: RelationshipDraft, targetTrackId: number,
): CrossTrackRelationshipRequest {
  if (!draft.name.trim()) throw new Error('relationship name is required');
  if (!draft.sourceTrackIds.length) throw new Error('select at least one source track');
  if (draft.sourceTrackIds.includes(targetTrackId)) throw new Error('a target cannot source itself');
  const source_pitches = pitches(draft.sourcePitches);
  const primary = parseTime(draft.primaryTime, 'relationship time');
  let rule: CrossTrackRule;
  switch (draft.kind) {
    case 'align_attacks': rule = { kind: draft.kind, source_pitches, maximum_distance: primary,
      probability_milli: draft.probabilityMilli }; break;
    case 'fill_gaps': case 'avoid_attacks': rule = { kind: draft.kind, source_pitches,
      clearance: primary }; break;
    case 'answer': rule = { kind: draft.kind, source_pitches, delay: primary,
      transpose: draft.transpose, probability_milli: draft.probabilityMilli,
      maximum_answers: draft.maximumAnswers, channel: draft.channel }; break;
    case 'density_control': rule = { kind: draft.kind, controller: draft.controller,
      minimum: draft.minimum, maximum: draft.maximum, reference_attacks: draft.referenceAttacks,
      sample_step: primary, channel: draft.channel }; break;
    case 'near_miss_ghosts': rule = { kind: draft.kind, source_pitches, offset: primary,
      pitch: draft.pitch, velocity: draft.velocity,
      duration: parseTime(draft.duration, 'ghost duration'), probability_milli: draft.probabilityMilli,
      channel: draft.channel }; break;
  }
  return { relationship_id: draft.id, name: draft.name.trim(),
    source_track_ids: [...draft.sourceTrackIds].sort((a, b) => a - b),
    target_track_id: targetTrackId, rule, seed_offset: draft.seedOffset, enabled: draft.enabled };
}