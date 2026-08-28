import { useEffect, useState } from 'react';
import './tuning.css';

export type TuningOutputMode =
  | 'twelve_tet'
  | 'monophonic_pitch_bend'
  | 'channel_per_note'
  | 'mpe_lower'
  | 'mpe_upper';

export type TuningTrackSummary = {
  id: number;
  name: string;
  tuning_description: string;
  tuning_pitch_count: number;
  tuning_output_mode: TuningOutputMode;
  tuning_bend_range_semitones: number | null;
  tuning_channel_count: number;
  has_tuning_override: boolean;
};

export type TuningProjectSummary = {
  tuning_description: string;
  tuning_pitch_count: number;
  tuning_keyboard_map_size: number;
};

export type TuningPitch = {
  input_note: number;
  mapped: boolean;
  scale_degree: number | null;
  target_frequency_microhertz: number | null;
  midi_note: number | null;
  pitch_bend: number | null;
  error_microcents: number | null;
};

export type TuningOutputConfig = {
  mode: TuningOutputMode;
  bendRangeSemitones: number;
  memberChannels: number;
  firstChannel: number;
  lastChannel: number;
};

type ImportScope = 'project' | 'track';

type Props = {
  project: TuningProjectSummary | null;
  track: TuningTrackSummary | null;
  disabled: boolean;
  onImport: (sclPath: string, kbmPath: string, scope: ImportScope) => Promise<void>;
  onReset: (scope: ImportScope) => Promise<void>;
  onConfigureOutput: (config: TuningOutputConfig) => Promise<void>;
  onPreview: (firstNote: number, lastNote: number) => Promise<TuningPitch[]>;
};

export function TuningPanel({
  project,
  track,
  disabled,
  onImport,
  onReset,
  onConfigureOutput,
  onPreview,
}: Props) {
  const [sclPath, setSclPath] = useState('tuning.scl');
  const [kbmPath, setKbmPath] = useState('');
  const [scope, setScope] = useState<ImportScope>('project');
  const [mode, setMode] = useState<TuningOutputMode>('twelve_tet');
  const [bendRangeSemitones, setBendRangeSemitones] = useState(2);
  const [memberChannels, setMemberChannels] = useState(8);
  const [firstChannel, setFirstChannel] = useState(1);
  const [lastChannel, setLastChannel] = useState(16);
  const [firstPreviewNote, setFirstPreviewNote] = useState(48);
  const [lastPreviewNote, setLastPreviewNote] = useState(72);
  const [pitches, setPitches] = useState<TuningPitch[]>([]);

  useEffect(() => {
    if (!track) return;
    setMode(track.tuning_output_mode);
    setBendRangeSemitones(track.tuning_bend_range_semitones ?? 2);
    if (track.tuning_output_mode === 'mpe_lower' || track.tuning_output_mode === 'mpe_upper') {
      setMemberChannels(Math.max(1, track.tuning_channel_count));
    }
  }, [track]);

  const preview = async () => {
    const first = Math.max(0, Math.min(127, firstPreviewNote));
    const last = Math.max(first, Math.min(127, lastPreviewNote));
    setPitches(await onPreview(first, last));
  };

  const effectiveDescription = track?.tuning_description ?? project?.tuning_description ?? 'No tuning';
  const effectivePitchCount = track?.tuning_pitch_count ?? project?.tuning_pitch_count ?? 0;

  return <section className="tuning-panel">
    <header>
      <div>
        <h2>SCALA / MPE TUNING</h2>
        <strong>{effectiveDescription}</strong>
      </div>
      <span>{effectivePitchCount} DEGREES{track?.has_tuning_override ? ' / TRACK OVERRIDE' : ''}</span>
    </header>

    <div className="tuning-import-grid">
      <label>SCL PATH
        <input value={sclPath} disabled={disabled} onChange={event => setSclPath(event.target.value)}/>
      </label>
      <label>KBM PATH (OPTIONAL)
        <input value={kbmPath} disabled={disabled} onChange={event => setKbmPath(event.target.value)}/>
      </label>
      <label>APPLY TO
        <select value={scope} disabled={disabled} onChange={event => setScope(event.target.value as ImportScope)}>
          <option value="project">Project tuning</option>
          <option value="track" disabled={!track}>Selected track override</option>
        </select>
      </label>
      <div className="tuning-actions">
        <button disabled={disabled || !sclPath.trim()} onClick={() => void onImport(sclPath, kbmPath, scope)}>
          IMPORT SCL{kbmPath.trim() ? ' + KBM' : ''}
        </button>
        <button disabled={disabled} onClick={() => void onReset(scope)}>RESET</button>
      </div>
    </div>

    <div className="tuning-output-grid">
      <label>OUTPUT MODE
        <select value={mode} disabled={disabled || !track} onChange={event => setMode(event.target.value as TuningOutputMode)}>
          <option value="twelve_tet">12-TET / no bend</option>
          <option value="monophonic_pitch_bend">Monophonic pitch bend</option>
          <option value="channel_per_note">Channel per note</option>
          <option value="mpe_lower">MPE lower zone</option>
          <option value="mpe_upper">MPE upper zone</option>
        </select>
      </label>
      {mode !== 'twelve_tet' && <label>BEND RANGE (SEMITONES)
        <input type="number" min="1" max="96" value={bendRangeSemitones} disabled={disabled || !track}
          onChange={event => setBendRangeSemitones(Number(event.target.value))}/>
      </label>}
      {(mode === 'mpe_lower' || mode === 'mpe_upper') && <label>MEMBER CHANNELS
        <input type="number" min="1" max="15" value={memberChannels} disabled={disabled || !track}
          onChange={event => setMemberChannels(Number(event.target.value))}/>
      </label>}
      {mode === 'channel_per_note' && <>
        <label>FIRST CHANNEL
          <input type="number" min="1" max="16" value={firstChannel} disabled={disabled || !track}
            onChange={event => setFirstChannel(Number(event.target.value))}/>
        </label>
        <label>LAST CHANNEL
          <input type="number" min="1" max="16" value={lastChannel} disabled={disabled || !track}
            onChange={event => setLastChannel(Number(event.target.value))}/>
        </label>
      </>}
      <button disabled={disabled || !track} onClick={() => void onConfigureOutput({
        mode,
        bendRangeSemitones,
        memberChannels,
        firstChannel,
        lastChannel,
      })}>APPLY OUTPUT</button>
    </div>

    <div className="tuning-preview-controls">
      <label>PREVIEW MIDI NOTE
        <input type="number" min="0" max="127" value={firstPreviewNote}
          onChange={event => setFirstPreviewNote(Number(event.target.value))}/>
      </label>
      <span>TO</span>
      <input aria-label="Last preview MIDI note" type="number" min="0" max="127" value={lastPreviewNote}
        onChange={event => setLastPreviewNote(Number(event.target.value))}/>
      <button disabled={!track} onClick={() => void preview()}>CALCULATE PITCH ERRORS</button>
    </div>

    {pitches.length > 0 && <div className="tuning-diagnostics">
      <table>
        <thead><tr>
          <th>IN</th><th>DEGREE</th><th>TARGET Hz</th><th>MIDI OUT</th><th>BEND</th><th>ERROR cents</th>
        </tr></thead>
        <tbody>{pitches.map(pitch => <tr key={pitch.input_note} className={pitch.mapped ? '' : 'disabled-key'}>
          <td>{pitch.input_note}</td>
          <td>{pitch.scale_degree ?? 'x'}</td>
          <td>{pitch.target_frequency_microhertz === null ? 'disabled' : (pitch.target_frequency_microhertz / 1_000_000).toFixed(5)}</td>
          <td>{pitch.midi_note ?? '-'}</td>
          <td>{pitch.pitch_bend ?? '-'}</td>
          <td>{pitch.error_microcents === null ? '-' : (pitch.error_microcents / 1_000_000).toFixed(6)}</td>
        </tr>)}</tbody>
      </table>
    </div>}
    <p>Configure the receiving synth to the same bend range. MPE zones allocate one stable member channel per active note and fail explicitly if the chord exceeds capacity.</p>
  </section>;
}