import type {
  DrumRoleLane, DrumRoleLaneRequest, DrumRoleProfile, MetricalAccent, Time,
} from '../desktop/contracts';

export type DrumRoleDraft = {
  laneId: number | null;
  name: string;
  role: DrumRoleProfile;
  pitch: number;
  channel: number;
  allowedSubdivisions: string;
  metricalAccents: string;
  allowTuplets: boolean;
  minimumOnsets: number;
  maximumOnsets: number;
  desiredDensityMilli: number;
  syncopationMilli: number;
  regularityMilli: number;
  burstinessMilli: number;
  restPreferenceMilli: number;
  phraseCycles: number;
  minimumVelocity: number;
  maximumVelocity: number;
  duration: string;
  ratchetMaximum: number;
  seedOffset: string;
  enabled: boolean;
};

export const drumRoleProfiles: DrumRoleProfile[] = [
  'anchor', 'backbeat', 'subdivision', 'ghost',
  'ornament', 'fill', 'counter_rhythm', 'texture',
];

export const roleDescription: Record<DrumRoleProfile, string> = {
  anchor: 'Strong metrical support for kick, floor tom, or low percussion.',
  backbeat: 'Second/fourth-quarter emphasis for snares and claps.',
  subdivision: 'Even connective motion for hats, rides, or shakers.',
  ghost: 'Quiet near-misses around the backbeat.',
  ornament: 'Short approach gestures around structural accents.',
  fill: 'Sparse normally, then denser toward phrase endings.',
  counter_rhythm: 'Prefers weak metrical spaces and syncopated answers.',
  texture: 'Seeded, low-obligation colour with controlled clustering.',
};

const roleDefaults: Record<DrumRoleProfile, Partial<DrumRoleDraft>> = {
  anchor: { pitch: 36, minimumOnsets: 2, maximumOnsets: 8, desiredDensityMilli: 300,
    syncopationMilli: 150, regularityMilli: 760, burstinessMilli: 100,
    restPreferenceMilli: 320, minimumVelocity: 74, maximumVelocity: 120, ratchetMaximum: 1 },
  backbeat: { pitch: 38, minimumOnsets: 2, maximumOnsets: 6, desiredDensityMilli: 260,
    syncopationMilli: 100, regularityMilli: 820, burstinessMilli: 80,
    restPreferenceMilli: 380, minimumVelocity: 76, maximumVelocity: 118, ratchetMaximum: 1 },
  subdivision: { pitch: 42, minimumOnsets: 6, maximumOnsets: 16, desiredDensityMilli: 720,
    syncopationMilli: 350, regularityMilli: 900, burstinessMilli: 80,
    restPreferenceMilli: 100, minimumVelocity: 48, maximumVelocity: 96, ratchetMaximum: 2 },
  ghost: { pitch: 40, minimumOnsets: 1, maximumOnsets: 7, desiredDensityMilli: 280,
    syncopationMilli: 720, regularityMilli: 300, burstinessMilli: 460,
    restPreferenceMilli: 480, minimumVelocity: 28, maximumVelocity: 70, ratchetMaximum: 2 },
  ornament: { pitch: 46, minimumOnsets: 1, maximumOnsets: 8, desiredDensityMilli: 340,
    syncopationMilli: 620, regularityMilli: 260, burstinessMilli: 610,
    restPreferenceMilli: 400, minimumVelocity: 42, maximumVelocity: 92, ratchetMaximum: 3 },
  fill: { pitch: 45, minimumOnsets: 1, maximumOnsets: 12, desiredDensityMilli: 300,
    syncopationMilli: 540, regularityMilli: 240, burstinessMilli: 760,
    restPreferenceMilli: 440, minimumVelocity: 56, maximumVelocity: 118, ratchetMaximum: 4 },
  counter_rhythm: { pitch: 37, minimumOnsets: 2, maximumOnsets: 9, desiredDensityMilli: 400,
    syncopationMilli: 820, regularityMilli: 340, burstinessMilli: 420,
    restPreferenceMilli: 260, minimumVelocity: 48, maximumVelocity: 104, ratchetMaximum: 2 },
  texture: { pitch: 51, minimumOnsets: 1, maximumOnsets: 10, desiredDensityMilli: 360,
    syncopationMilli: 500, regularityMilli: 120, burstinessMilli: 680,
    restPreferenceMilli: 520, minimumVelocity: 30, maximumVelocity: 88, ratchetMaximum: 3 },
};

export function parseTime(value: string): Time {
  const [numeratorText, denominatorText, ...rest] = value.trim().split('/');
  const numerator = Number(numeratorText);
  const denominator = Number(denominatorText ?? '1');
  if (rest.length || !Number.isInteger(numerator) || !Number.isInteger(denominator) || denominator <= 0) {
    throw new Error(`Invalid musical time "${value}"; use numerator/denominator.`);
  }
  return { numerator, denominator };
}

const timeText = (time: Time) => `${time.numerator}/${time.denominator}`;

function accentsText(accents: MetricalAccent[]) {
  return accents.map(accent => `${timeText(accent.position)} | ${accent.strength_milli}`).join('\n');
}

function parseAccents(value: string): MetricalAccent[] {
  const rows = value.split(/\r?\n/).map(row => row.trim()).filter(Boolean);
  if (!rows.length) throw new Error('At least one metrical accent is required.');
  return rows.map((row, index) => {
    const [position, strengthText, ...rest] = row.split('|').map(part => part.trim());
    const strength = Number(strengthText);
    if (rest.length || !position || !Number.isInteger(strength)) {
      throw new Error(`Accent row ${index + 1} must be time | strength.`);
    }
    return { position: parseTime(position), strength_milli: strength };
  });
}

function parseSubdivisions(value: string): number[] {
  const subdivisions = value.split(',').map(part => Number(part.trim()));
  if (!subdivisions.length || subdivisions.some(item => !Number.isInteger(item))) {
    throw new Error('Subdivisions must be a comma-separated integer list.');
  }
  return subdivisions;
}

export function defaultDrumRoleDraft(): DrumRoleDraft {
  return {
    laneId: null,
    name: 'Broken anchor',
    role: 'anchor',
    pitch: 36,
    channel: 9,
    allowedSubdivisions: '8, 12, 16',
    metricalAccents: '0/1 | 1000\n1/1 | 700\n2/1 | 850\n3/1 | 700',
    allowTuplets: true,
    minimumOnsets: 2,
    maximumOnsets: 8,
    desiredDensityMilli: 300,
    syncopationMilli: 150,
    regularityMilli: 760,
    burstinessMilli: 100,
    restPreferenceMilli: 320,
    phraseCycles: 4,
    minimumVelocity: 74,
    maximumVelocity: 120,
    duration: '1/8',
    ratchetMaximum: 1,
    seedOffset: '29',
    enabled: true,
  };
}

export function draftFromDrumRoleLane(lane: DrumRoleLane | null): DrumRoleDraft {
  if (!lane) return defaultDrumRoleDraft();
  return {
    laneId: lane.id,
    name: lane.name,
    role: lane.role,
    pitch: lane.pitch,
    channel: lane.channel,
    allowedSubdivisions: lane.allowed_subdivisions.join(', '),
    metricalAccents: accentsText(lane.metrical_accents),
    allowTuplets: lane.allow_tuplets,
    minimumOnsets: lane.minimum_onsets,
    maximumOnsets: lane.maximum_onsets,
    desiredDensityMilli: lane.desired_density_milli,
    syncopationMilli: lane.syncopation_milli,
    regularityMilli: lane.regularity_milli,
    burstinessMilli: lane.burstiness_milli,
    restPreferenceMilli: lane.rest_preference_milli,
    phraseCycles: lane.phrase_cycles,
    minimumVelocity: lane.minimum_velocity,
    maximumVelocity: lane.maximum_velocity,
    duration: timeText(lane.duration),
    ratchetMaximum: lane.ratchet_maximum,
    seedOffset: lane.seed_offset,
    enabled: lane.enabled,
  };
}

export function applyRoleProfile(draft: DrumRoleDraft, role: DrumRoleProfile): DrumRoleDraft {
  return { ...draft, ...roleDefaults[role], role, name: role.replace('_', ' ') };
}

export function requestFromDrumRoleDraft(
  draft: DrumRoleDraft,
  trackId: number,
  patternId: number,
): DrumRoleLaneRequest {
  return {
    lane_id: draft.laneId,
    name: draft.name,
    track_id: trackId,
    pattern_id: patternId,
    role: draft.role,
    pitch: draft.pitch,
    channel: draft.channel,
    allowed_subdivisions: parseSubdivisions(draft.allowedSubdivisions),
    metrical_accents: parseAccents(draft.metricalAccents),
    allow_tuplets: draft.allowTuplets,
    minimum_onsets: draft.minimumOnsets,
    maximum_onsets: draft.maximumOnsets,
    desired_density_milli: draft.desiredDensityMilli,
    syncopation_milli: draft.syncopationMilli,
    regularity_milli: draft.regularityMilli,
    burstiness_milli: draft.burstinessMilli,
    rest_preference_milli: draft.restPreferenceMilli,
    phrase_cycles: draft.phraseCycles,
    minimum_velocity: draft.minimumVelocity,
    maximum_velocity: draft.maximumVelocity,
    duration: parseTime(draft.duration),
    ratchet_maximum: draft.ratchetMaximum,
    seed_offset: draft.seedOffset,
    enabled: draft.enabled,
  };
}