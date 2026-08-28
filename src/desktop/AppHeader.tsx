import type { HistoryStatus, ProjectSummary } from './contracts';
import { SeedControl } from './SeedControl';

type HistoryAction = 'undo_project' | 'redo_project';

type Props = {
  project: ProjectSummary | null;
  playing: boolean;
  transportBusy: 'starting' | 'stopping' | null;
  panicBusy: boolean;
  history: HistoryStatus;
  status: string;
  onTransport: () => void;
  onPanic: () => void;
  onNew: () => void;
  onHistory: (action: HistoryAction) => void;
  onTempo: (tempoBpm: number) => void;
  onSeed: (seed: string) => void;
  onRerollSeed: () => void;
  onMidiClock: (enabled: boolean) => void;
  onGuide: () => void;
};

export function AppHeader({
  project,
  playing,
  transportBusy,
  panicBusy,
  history,
  status,
  onTransport,
  onPanic,
  onNew,
  onHistory,
  onTempo,
  onSeed,
  onRerollSeed,
  onMidiClock,
  onGuide,
}: Props) {
  return <header className="app-header">
    <div className="brand-block">
      <strong>LIMINAL</strong>
      <span>EVOLVING MIDI</span>
    </div>
    <div className="transport-actions">
      <button disabled={!project || transportBusy !== null} onClick={onTransport}>
        {transportBusy === 'starting' ? 'STARTING…' : transportBusy === 'stopping' ? 'STOPPING…' : playing ? 'STOP' : 'START'}
      </button>
      <button className="panic" disabled={!project || panicBusy} onClick={onPanic}>
        {panicBusy ? 'PANICKING…' : 'PANIC'}
      </button>
    </div>
    <div className="history-actions">
      <button className="history" disabled={playing || transportBusy !== null} onClick={onNew}>NEW</button>
      <button className="history" disabled={!history.can_undo || playing || transportBusy !== null} onClick={() => onHistory('undo_project')}>UNDO</button>
      <button className="history" disabled={!history.can_redo || playing || transportBusy !== null} onClick={() => onHistory('redo_project')}>REDO</button>
    </div>
    <div className="project-controls">
      <label className="tempo">BPM
        <input type="number" min="20" max="400" step="0.01" value={project?.tempo_bpm ?? 120}
          disabled={transportBusy !== null}
          onChange={event => onTempo(Number(event.target.value))} />
      </label>
      <SeedControl seed={project?.root_seed ?? null}
        disabled={playing || transportBusy !== null || (project?.performance_replay_enabled ?? false)}
        onApply={onSeed} onReroll={onRerollSeed} />
      <label className="clock-toggle">
        <input type="checkbox" checked={project?.send_midi_clock ?? false}
          disabled={playing || transportBusy !== null || (project?.midi_clock_slave_enabled ?? false)}
          onChange={event => onMidiClock(event.target.checked)} /> MIDI CLOCK
      </label>
    </div>
    <div className="header-end">
      <span className="status" title={status}>{status}</span>
      <button className="guide-button" onClick={onGuide}>GUIDE</button>
    </div>
  </header>;
}
