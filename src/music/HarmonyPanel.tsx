import { useEffect, useState } from 'react';

import type {
  HarmonyChord, HarmonyCycle, HarmonyLane, HarmonyLaneRequest, HarmonyTransition, ProjectTrack,
  VoiceLeadingSettings,
} from '../desktop/contracts';

type Draft = {
  lane_id: number | null; name: string; enabled: boolean; chords: string;
  transitions: string; initial_chord: number; steps_per_cycle: number;
  tension_curve: string; recent_history_capacity: number;
  feedback_source_track_id: number | null; feedback_influence_milli: number;
  recent_history_penalty: number; seed_offset: string; velocity: number;
  channel: number; gate_milli: number; lock_to_project_key: boolean;
  voice_leading: VoiceLeadingSettings;
};

const defaultVoiceLeading: VoiceLeadingSettings = {
  voice_count: 4, lowest_note: 45, highest_note: 88, minimum_spacing: 3,
  maximum_spacing: 14, maximum_voice_leap: 8, movement_weight: 100,
  leap_penalty: 240, common_tone_reward: 180, parallel_motion_penalty: 320,
  root_doubling_reward: 70, bass_movement_weight: 140,
  pinned_voices: [null, null, null, null],
};

const defaultChords = [
  '1|Cmaj9|0|2197|-|180',
  '2|Dm11|2|693|-|420',
  '3|Am9|9|2705|-|580',
  '4|G13sus|7|693|-|680',
].join('\n');

const defaultTransitions = [
  '1>2|7|0|1000', '1>3|4|0|1000', '1>4|5|0|1000',
  '2>1|3|0|1000', '2>3|8|0|1000', '3>2|4|0|1000',
  '3>4|7|0|1000', '4>1|8|0|1000', '4>3|3|0|1000',
].join('\n');

function chordText(chords: HarmonyChord[]) {
  return chords.map(chord => [
    chord.id, chord.symbol, chord.root_pitch_class, chord.pitch_class_mask,
    chord.bass_pitch_class ?? '-', chord.tension_milli,
  ].join('|')).join('\n');
}

function transitionText(transitions: HarmonyTransition[]) {
  return transitions.map(transition =>
    String(transition.from) + '>' + transition.to + '|' + transition.weight
      + '|' + transition.minimum_tension_milli + '|' + transition.maximum_tension_milli,
  ).join('\n');
}

function draftFor(lane: HarmonyLane | null): Draft {
  if (!lane) {
    return {
      lane_id: null, name: 'Liminal diatonic field', enabled: true,
      chords: defaultChords, transitions: defaultTransitions, initial_chord: 1,
      steps_per_cycle: 4, tension_curve: '180, 420, 580, 680',
      feedback_source_track_id: null, feedback_influence_milli: 500,
      recent_history_capacity: 12, recent_history_penalty: 320, seed_offset: '0',
      velocity: 82, channel: 0, gate_milli: 900, lock_to_project_key: true,
      voice_leading: defaultVoiceLeading,
    };
  }
  return {
    lane_id: lane.id, name: lane.name, enabled: lane.enabled,
    chords: chordText(lane.chords), transitions: transitionText(lane.transitions),
    initial_chord: lane.initial_chord, steps_per_cycle: lane.steps_per_cycle,
    tension_curve: lane.tension_curve.join(', '),
    feedback_source_track_id: lane.feedback_source_track_id,
    feedback_influence_milli: lane.feedback_influence_milli,
    recent_history_capacity: lane.recent_history_capacity,
    recent_history_penalty: lane.recent_history_penalty, seed_offset: lane.seed_offset,
    velocity: lane.velocity, channel: lane.channel, gate_milli: lane.gate_milli,
    lock_to_project_key: lane.lock_to_project_key,
    voice_leading: lane.voice_leading,
  };
}

function integer(value: string, label: string) {
  const parsed = Number(value.trim());
  if (!Number.isInteger(parsed)) throw new Error(label + ' must be an integer');
  return parsed;
}

function parseChords(source: string): HarmonyChord[] {
  return source.split(/\r?\n/).filter(line => line.trim()).map((line, index) => {
    const parts = line.split('|').map(part => part.trim());
    if (parts.length !== 6 || !parts[1]) {
      throw new Error('Chord row ' + (index + 1)
        + ': expected id|symbol|root|mask|bass|tension');
    }
    return {
      id: integer(parts[0], 'chord id'), symbol: parts[1],
      root_pitch_class: integer(parts[2], 'root'),
      pitch_class_mask: integer(parts[3], 'mask'),
      bass_pitch_class: parts[4] === '-' ? null : integer(parts[4], 'bass'),
      tension_milli: integer(parts[5], 'tension'),
    };
  });
}

function parseTransitions(source: string): HarmonyTransition[] {
  return source.split(/\r?\n/).filter(line => line.trim()).map((line, index) => {
    const parts = line.split('|').map(part => part.trim());
    const edge = parts[0]?.split('>').map(part => part.trim()) ?? [];
    if (parts.length !== 4 || edge.length !== 2) {
      throw new Error('Transition row ' + (index + 1)
        + ': expected from>to|weight|min|max');
    }
    return {
      from: integer(edge[0], 'transition source'),
      to: integer(edge[1], 'transition target'),
      weight: integer(parts[1], 'transition weight'),
      minimum_tension_milli: integer(parts[2], 'minimum tension'),
      maximum_tension_milli: integer(parts[3], 'maximum tension'),
    };
  });
}

function parseCurve(source: string) {
  return source.split(',').map((value, index) =>
    integer(value, 'tension curve value ' + (index + 1)));
}

export function HarmonyPanel(props: {
  lane: HarmonyLane | null; trackId: number | null; patternId: number | null; tracks: ProjectTrack[];
  cycle: number; preview: HarmonyCycle | null; error: string; disabled: boolean;
  onApply: (request: HarmonyLaneRequest) => void;
  onPreview: () => void; onFreeze: () => void;
}) {
  const [draft, setDraft] = useState<Draft>(() => draftFor(props.lane));
  const [parseError, setParseError] = useState('');

  useEffect(() => {
    setDraft(draftFor(props.lane));
    setParseError('');
  }, [props.lane, props.trackId, props.patternId]);

  const numberField = (key: keyof Draft, value: number) =>
    setDraft(current => ({ ...current, [key]: value }));
  const voiceField = (key: keyof VoiceLeadingSettings, value: number) =>
    setDraft(current => ({
      ...current, voice_leading: { ...current.voice_leading, [key]: value },
    }));

  const apply = () => {
    if (props.trackId === null || props.patternId === null) return;
    try {
      const voiceCount = draft.voice_leading.voice_count;
      const request: HarmonyLaneRequest = {
        lane_id: draft.lane_id, name: draft.name, track_id: props.trackId,
        pattern_id: props.patternId, initial_chord: draft.initial_chord,
        chords: parseChords(draft.chords),
        transitions: parseTransitions(draft.transitions),
        steps_per_cycle: draft.steps_per_cycle,
        tension_curve: parseCurve(draft.tension_curve),
        feedback_source_track_id: draft.feedback_source_track_id,
        feedback_influence_milli: draft.feedback_influence_milli,
        recent_history_capacity: draft.recent_history_capacity,
        recent_history_penalty: draft.recent_history_penalty,
        seed_offset: draft.seed_offset, velocity: draft.velocity,
        channel: draft.channel, gate_milli: draft.gate_milli,
        lock_to_project_key: draft.lock_to_project_key,
        voice_leading: {
          ...draft.voice_leading,
          pinned_voices: Array.from({ length: voiceCount }, (_, index) =>
            draft.voice_leading.pinned_voices[index] ?? null),
        },
        enabled: draft.enabled,
      };
      setParseError('');
      props.onApply(request);
    } catch (error) {
      setParseError(String(error));
    }
  };

  const voiceFields = [
    ['voice_count', 'VOICES', 1, 8],
    ['lowest_note', 'LOWEST MIDI', 0, 127],
    ['highest_note', 'HIGHEST MIDI', 0, 127],
    ['minimum_spacing', 'MIN SPACING', 1, 24],
    ['maximum_spacing', 'MAX SPACING', 1, 36],
    ['maximum_voice_leap', 'MAX LEAP', 0, 36],
    ['movement_weight', 'MOVE COST', 0, 1000],
    ['leap_penalty', 'LEAP PENALTY', 0, 1000],
    ['common_tone_reward', 'COMMON REWARD', 0, 1000],
    ['parallel_motion_penalty', 'PARALLEL PENALTY', 0, 1000],
    ['root_doubling_reward', 'ROOT REWARD', 0, 1000],
    ['bass_movement_weight', 'BASS COST', 0, 1000],
  ] as const;

  return <section className="harmony-panel">
    <div className="harmony-heading">
      <div>
        <h3>EVOLVING HARMONY</h3>
        <small>WEIGHTED GRAPH / VOICE-LEADING BEAM SEARCH / DETERMINISTIC</small>
      </div>
      <label><input type="checkbox" checked={draft.enabled} disabled={props.disabled}
        onChange={event => setDraft(current =>
          ({ ...current, enabled: event.target.checked }))}/> LIVE</label>
    </div>
    <div className="harmony-basics">
      <label>LANE NAME<input value={draft.name} disabled={props.disabled}
        onChange={event => setDraft(current =>
          ({ ...current, name: event.target.value }))}/></label>
      <label>INITIAL CHORD ID<input type="number" min="1" value={draft.initial_chord}
        disabled={props.disabled}
        onChange={event => numberField('initial_chord', Number(event.target.value))}/></label>
      <label>CHANGES / CYCLE<input type="number" min="1" max="16"
        value={draft.steps_per_cycle} disabled={props.disabled}
        onChange={event => numberField('steps_per_cycle', Number(event.target.value))}/></label>
      <label>TENSION CURVE 0-1000<input value={draft.tension_curve}
        disabled={props.disabled}
        onChange={event => setDraft(current =>
          ({ ...current, tension_curve: event.target.value }))}/></label>
      <label>TENSION FEEDBACK SOURCE<select value={draft.feedback_source_track_id ?? ''}
        disabled={props.disabled} onChange={event => setDraft(current => ({ ...current,
          feedback_source_track_id: event.target.value ? Number(event.target.value) : null }))}>
        <option value="">OFF · USE CURVE ONLY</option>
        {props.tracks.filter(track => track.id !== props.trackId).map(track =>
          <option key={track.id} value={track.id}>{track.name}</option>)}
      </select></label>
      <label>FEEDBACK INFLUENCE 1-1000<input type="number" min="1" max="1000"
        value={draft.feedback_influence_milli} disabled={props.disabled || draft.feedback_source_track_id === null}
        onChange={event => numberField('feedback_influence_milli', Number(event.target.value))}/></label>      <label>VELOCITY<input type="number" min="1" max="127" value={draft.velocity}
        disabled={props.disabled}
        onChange={event => numberField('velocity', Number(event.target.value))}/></label>
      <label>CHANNEL 0-15<input type="number" min="0" max="15" value={draft.channel}
        disabled={props.disabled}
        onChange={event => numberField('channel', Number(event.target.value))}/></label>
      <label>GATE 1-2000<input type="number" min="1" max="2000" value={draft.gate_milli}
        disabled={props.disabled}
        onChange={event => numberField('gate_milli', Number(event.target.value))}/></label>
      <label><input type="checkbox" checked={draft.lock_to_project_key}
        disabled={props.disabled}
        onChange={event => setDraft(current =>
          ({ ...current, lock_to_project_key: event.target.checked }))}/>
        LOCK TO PROJECT KEY</label>
      <label>SEED OFFSET<input value={draft.seed_offset} disabled={props.disabled}
        onChange={event => setDraft(current =>
          ({ ...current, seed_offset: event.target.value }))}/></label>
      <label>MEMORY<input type="number" min="1" max="32"
        value={draft.recent_history_capacity} disabled={props.disabled}
        onChange={event =>
          numberField('recent_history_capacity', Number(event.target.value))}/></label>
      <label>REPEAT PENALTY<input type="number" min="0" max="1000"
        value={draft.recent_history_penalty} disabled={props.disabled}
        onChange={event =>
          numberField('recent_history_penalty', Number(event.target.value))}/></label>
    </div>
    <div className="harmony-source">
      <label>CHORDS <small>id|symbol|root|12-bit mask|bass or -|tension</small>
        <textarea rows={5} value={draft.chords} disabled={props.disabled}
          onChange={event => setDraft(current =>
            ({ ...current, chords: event.target.value }))}/></label>
      <label>TRANSITIONS <small>from&gt;to|weight|min tension|max tension</small>
        <textarea rows={5} value={draft.transitions} disabled={props.disabled}
          onChange={event => setDraft(current =>
            ({ ...current, transitions: event.target.value }))}/></label>
    </div>
    <details>
      <summary>VOICE-LEADING COST MODEL</summary>
      <div className="voice-leading-grid">
        {voiceFields.map(([key, label, min, max]) => <label key={key}>{label}
          <input type="number" min={min} max={max}
            value={Number(draft.voice_leading[key])} disabled={props.disabled}
            onChange={event => voiceField(key, Number(event.target.value))}/></label>)}
      </div>
    </details>
    <div className="generator-actions">
      <button disabled={props.disabled || props.trackId === null} onClick={apply}>
        {props.lane ? 'UPDATE HARMONY' : 'CREATE HARMONY'}
      </button>
      <button disabled={!props.lane} onClick={props.onPreview}>
        PREVIEW CYCLE {props.cycle}
      </button>
      <button disabled={props.disabled || !props.lane?.enabled} onClick={props.onFreeze}>
        FREEZE TO NOTES
      </button>
    </div>
    {(parseError || props.error) && <pre className="tension-error" role="alert">
      {parseError || props.error}
    </pre>}
    {props.preview && <div className="harmony-preview">
      {props.preview.steps.map(step => <div key={step.global_step} className="harmony-step">
        <div><b>{step.step + 1}. {step.selected_symbol}</b>
          <span>TENSION {step.desired_tension_milli} / MIDI {step.pitches.join(' ')}</span>
        </div>
        <small>{step.candidates.map(candidate =>
          candidate.symbol + ': w' + candidate.effective_weight
            + ' cost' + candidate.voice_leading_cost).join(' | ')}</small>
      </div>)}
    </div>}
  </section>;
}
