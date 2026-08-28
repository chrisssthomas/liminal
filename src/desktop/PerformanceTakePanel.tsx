import { useState } from 'react';

import { TimeEditor } from './TimeEditor';
import type {
  PerformanceActionKind,
  PerformanceQuantizationKind,
  ProjectPerformanceEvent,
  ProjectSummary,
  Time,
} from './contracts';

export type PerformanceEventDraft = Omit<ProjectPerformanceEvent, 'index' | 'description'>;

type Props = {
  project: ProjectSummary | null;
  playing: boolean;
  takeBars: number;
  onTakeBars: (bars: number) => void;
  onReplay: (enabled: boolean) => void;
  onFreeze: () => void;
  onClear: () => void;
  onCreate: (draft: PerformanceEventDraft) => void;
  onUpdate: (index: number, draft: PerformanceEventDraft) => void;
  onDelete: (index: number) => void;
};

const eventDraft = (event: ProjectPerformanceEvent): PerformanceEventDraft => ({
  time: event.time,
  action_kind: event.action_kind,
  target_id: event.target_id,
  probability_milli: event.probability_milli,
  muted: event.muted,
  quantization_kind: event.quantization_kind,
  quantization_bars: event.quantization_bars,
  custom_quantization: event.custom_quantization,
});

function firstTarget(project: ProjectSummary, kind: PerformanceActionKind): number {
  if (kind === 'scene_launch') return project.scenes[0]?.id ?? 0;
  if (kind === 'macro_movement') return project.procedural_lanes[0]?.id ?? 0;
  return project.tracks[0]?.id ?? 0;
}

function defaultDraft(
  project: ProjectSummary,
  kind: PerformanceActionKind,
  time: Time,
): PerformanceEventDraft {
  return {
    time,
    action_kind: kind,
    target_id: firstTarget(project, kind),
    probability_milli: kind === 'macro_movement' ? 1_000 : null,
    muted: kind === 'track_mute' ? true : null,
    quantization_kind: kind === 'scene_launch' ? 'bar' : null,
    quantization_bars: null,
    custom_quantization: null,
  };
}

type RowProps = {
  event: ProjectPerformanceEvent;
  project: ProjectSummary;
  disabled: boolean;
  onUpdate: (index: number, draft: PerformanceEventDraft) => void;
  onDelete: (index: number) => void;
};

function PerformanceEventRow({ event, project, disabled, onUpdate, onDelete }: RowProps) {
  const [draft, setDraft] = useState(() => eventDraft(event));
  const changeKind = (kind: PerformanceActionKind) => {
    setDraft(defaultDraft(project, kind, draft.time));
  };
  const targets = draft.action_kind === 'scene_launch'
    ? project.scenes.map(scene => ({ id: scene.id, name: scene.name }))
    : draft.action_kind === 'macro_movement'
      ? project.procedural_lanes.map(lane => ({ id: lane.id, name: lane.name }))
      : project.tracks.map(track => ({ id: track.id, name: track.name }));

  return <div className="take-event-editor">
    <TimeEditor
      label={`Performance event ${event.index + 1} time`}
      value={draft.time}
      disabled={disabled}
      onCommit={time => setDraft(current => ({ ...current, time }))}
    />
    <select
      aria-label={`Performance event ${event.index + 1} action`}
      value={draft.action_kind}
      disabled={disabled}
      onChange={change => changeKind(change.target.value as PerformanceActionKind)}
    >
      <option value="scene_launch">Scene launch</option>
      <option value="macro_movement">Probability</option>
      <option value="track_mute">Track mute</option>
    </select>
    <select
      aria-label={`Performance event ${event.index + 1} target`}
      value={draft.target_id}
      disabled={disabled}
      onChange={change => setDraft(current => ({
        ...current,
        target_id: Number(change.target.value),
      }))}
    >
      {targets.map(target => <option key={target.id} value={target.id}>{target.name}</option>)}
    </select>
    {draft.action_kind === 'macro_movement' && <label>PROBABILITY
      <input
        type="number"
        min="0"
        max="1000"
        value={draft.probability_milli ?? 1000}
        disabled={disabled}
        onChange={change => setDraft(current => ({
          ...current,
          probability_milli: Math.max(0, Math.min(1000, Number(change.target.value))),
        }))}
      />
    </label>}
    {draft.action_kind === 'track_mute' && <label className="link-toggle">
      <input
        type="checkbox"
        checked={draft.muted ?? false}
        disabled={disabled}
        onChange={change => setDraft(current => ({ ...current, muted: change.target.checked }))}
      /> MUTE
    </label>}
    {draft.action_kind === 'scene_launch' && <>
      <select
        aria-label={`Performance event ${event.index + 1} quantization`}
        value={draft.quantization_kind ?? 'bar'}
        disabled={disabled}
        onChange={change => setDraft(current => ({
          ...current,
          quantization_kind: change.target.value as PerformanceQuantizationKind,
        }))}
      >
        <option value="immediate">Immediate</option>
        <option value="step">Step</option>
        <option value="beat">Beat</option>
        <option value="bar">Bar</option>
        <option value="bars">n Bars</option>
        <option value="common_pattern">Common boundary</option>
        <option value="custom">Custom</option>
      </select>
      {draft.quantization_kind === 'bars' && <label>BARS
        <input
          type="number"
          min="1"
          max="255"
          value={draft.quantization_bars ?? 2}
          disabled={disabled}
          onChange={change => setDraft(current => ({
            ...current,
            quantization_bars: Math.max(1, Math.min(255, Number(change.target.value))),
          }))}
        />
      </label>}
      {draft.quantization_kind === 'custom' && <TimeEditor
        label={`Performance event ${event.index + 1} custom quantum`}
        value={draft.custom_quantization ?? { numerator: 1, denominator: 1 }}
        disabled={disabled}
        onCommit={custom => setDraft(current => ({ ...current, custom_quantization: custom }))}
      />}
    </>}
    <span title={event.description}>{event.description}</span>
    <button disabled={disabled || targets.length === 0} onClick={() => onUpdate(event.index, draft)}>
      SAVE
    </button>
    <button disabled={disabled} onClick={() => onDelete(event.index)}>DELETE</button>
  </div>;
}

export function PerformanceTakePanel({
  project,
  playing,
  takeBars,
  onTakeBars,
  onReplay,
  onFreeze,
  onClear,
  onCreate,
  onUpdate,
  onDelete,
}: Props) {
  const hasEvents = (project?.performance_events.length ?? 0) > 0;
  const insertionTime = project?.performance_events.at(-1)?.time ?? { numerator: 0, denominator: 1 };
  return <>
    <h2>PERFORMANCE TIMELINE</h2>
    <div className="take-controls">
      <label className="link-toggle">
        <input
          type="checkbox"
          checked={project?.performance_replay_enabled ?? false}
          disabled={playing || !hasEvents}
          onChange={event => onReplay(event.target.checked)}
        /> REPLAY CAPTURED ACTIONS
      </label>
      <label>TAKE BARS
        <input
          type="number"
          min="1"
          value={takeBars}
          disabled={playing}
          onChange={event => onTakeBars(Math.max(1, Number(event.target.value)))}
        />
      </label>
      <button disabled={playing || !hasEvents} onClick={onFreeze}>FREEZE TAKE</button>
      <button disabled={playing || !hasEvents} onClick={onClear}>CLEAR TAKE</button>
    </div>
    <div className="take-create-actions">
      <button
        disabled={playing || !project?.scenes.length}
        onClick={() => project && onCreate(defaultDraft(project, 'scene_launch', insertionTime))}
      >+ SCENE</button>
      <button
        disabled={playing || !project?.procedural_lanes.length}
        onClick={() => project && onCreate(defaultDraft(project, 'macro_movement', insertionTime))}
      >+ PROBABILITY</button>
      <button
        disabled={playing || !project?.tracks.length}
        onClick={() => project && onCreate(defaultDraft(project, 'track_mute', insertionTime))}
      >+ MUTE</button>
    </div>
    <div className="take-events">
      {project && hasEvents
        ? project.performance_events.map(event => <PerformanceEventRow
          key={`${event.index}:${event.time.numerator}/${event.time.denominator}:${event.action_kind}:${event.description}`}
          event={event}
          project={project}
          disabled={playing}
          onUpdate={onUpdate}
          onDelete={onDelete}
        />)
        : <p>No captured actions. Start playback, launch scenes or move the probability macro, then Stop.</p>}
    </div>
  </>;
}