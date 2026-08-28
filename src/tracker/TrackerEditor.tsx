import { expressionKinds, expressionMeta } from '../desktop/expression';
import { TimeEditor } from '../desktop/TimeEditor';
import type {
  EventExplanation,
  ExpressionEvent,
  ExpressionKind,
  Note,
  ProjectPattern,
} from '../desktop/contracts';

type Props = {
  notes: Note[];
  expressionEvents: ExpressionEvent[];
  newExpressionKind: ExpressionKind;
  patterns: ProjectPattern[];
  activePattern: number;
  hasTransforms: boolean;
  selectedExplanationId: string | null;
  selectedExplanation: EventExplanation | null;
  selectedExplanationIsRemoved: boolean;
  onNewExpressionKind: (kind: ExpressionKind) => void;
  onCreateNote: () => void | Promise<void>;
  onCreateExpression: () => void | Promise<void>;
  onDuplicatePattern: () => void | Promise<void>;
  onChoosePattern: (patternId: number) => void | Promise<void>;
  onUpdateNote: (id: string, patch: Partial<Note>) => void;
  onDeleteEvent: (id: string) => void | Promise<void>;
  onSelectExplanation: (id: string) => void;
  onChangeExpressionKind: (expression: ExpressionEvent, kind: ExpressionKind) => void;
  onUpdateExpression: (id: string, patch: Partial<ExpressionEvent>) => void;
};

export function TrackerEditor({
  notes,
  expressionEvents,
  newExpressionKind,
  patterns,
  activePattern,
  hasTransforms,
  selectedExplanationId,
  selectedExplanation,
  selectedExplanationIsRemoved,
  onNewExpressionKind,
  onCreateNote,
  onCreateExpression,
  onDuplicatePattern,
  onChoosePattern,
  onUpdateNote,
  onDeleteEvent,
  onSelectExplanation,
  onChangeExpressionKind,
  onUpdateExpression,
}: Props) {
  return <>
    <div className="tracker">
      <div className="tracker-tools">
        <button disabled={hasTransforms} onClick={() => void onCreateNote()}>+ ADD NOTE</button>
        <select
          aria-label="New expression event type"
          value={newExpressionKind}
          onChange={event => onNewExpressionKind(event.target.value as ExpressionKind)}
        >
          {expressionKinds.map(kind =>
            <option key={kind} value={kind}>{expressionMeta[kind].label}</option>)}
        </select>
        <button onClick={() => void onCreateExpression()}>+ ADD EXPRESSION</button>
        <button onClick={() => void onDuplicatePattern()}>DUPLICATE VARIATION</button>
        <label>PATTERN
          <select value={activePattern} onChange={event => void onChoosePattern(Number(event.target.value))}>
            {patterns.map(pattern =>
              <option key={pattern.id} value={pattern.id}>{pattern.name}</option>)}
          </select>
        </label>
        <span>Exact rational time: numerator/denominator</span>
      </div>

      <div className="row heading">
        <span>ID</span><span>START</span><span>NOTE</span><span>VEL</span>
        <span>LEN</span><span>us</span><span></span>
      </div>
      {notes.map(note => <div
        className={note.id === selectedExplanationId ? 'row explanation-selected' : 'row'}
        key={note.id}
      >
        <span>{String(note.id).padStart(3, '0')}</span>
        <TimeEditor
          label="Start time"
          value={note.start}
          disabled={hasTransforms}
          onCommit={value => onUpdateNote(note.id, { start: value })}
        />
        <input
          aria-label="MIDI note"
          type="number"
          min="0"
          max="127"
          value={note.pitch}
          disabled={hasTransforms}
          onChange={event => onUpdateNote(note.id, { pitch: Number(event.target.value) })}
        />
        <input
          aria-label="Velocity"
          type="number"
          min="1"
          max="127"
          value={note.velocity}
          disabled={hasTransforms}
          onChange={event => onUpdateNote(note.id, { velocity: Number(event.target.value) })}
        />
        <TimeEditor
          label="Duration"
          value={note.duration}
          disabled={hasTransforms}
          onCommit={value => onUpdateNote(note.id, { duration: value })}
        />
        <input
          aria-label="Microtiming"
          type="number"
          value={note.timing_offset_micros}
          disabled={hasTransforms}
          onChange={event => onUpdateNote(note.id, {
            timing_offset_micros: Number(event.target.value),
          })}
        />
        {hasTransforms
          ? <button
              className="explain-note"
              aria-label={`Explain note ${note.id}`}
              onClick={() => onSelectExplanation(note.id)}
            >WHY</button>
          : <button
              className="delete-note"
              aria-label={`Delete note ${note.id}`}
              onClick={() => void onDeleteEvent(note.id)}
            >×</button>}
      </div>)}

      <div className="row heading expression-heading">
        <span>TYPE / ID</span><span>START</span><span>PARAMETER</span><span>VALUE</span>
        <span>CH</span><span>us</span><span></span>
      </div>
      {expressionEvents.map(expression => {
        const meta = expressionMeta[expression.kind];
        return <div className="row expression-row" key={expression.id}>
          <label className="expression-kind">
            <small>#{expression.id}</small>
            <select
              aria-label={`Expression type ${expression.id}`}
              value={expression.kind}
              onChange={event => onChangeExpressionKind(
                expression,
                event.target.value as ExpressionKind,
              )}
            >
              {expressionKinds.map(kind =>
                <option key={kind} value={kind}>{expressionMeta[kind].label}</option>)}
            </select>
          </label>
          <TimeEditor
            label={`${meta.label} start time`}
            value={expression.start}
            onCommit={value => onUpdateExpression(expression.id, { start: value })}
          />
          <input
            aria-label={meta.primary}
            title={meta.primary}
            type="number"
            min="0"
            max={meta.primaryMax}
            value={expression.primary}
            onChange={event => onUpdateExpression(expression.id, {
              primary: Number(event.target.value),
            })}
          />
          {meta.secondary
            ? <input
                aria-label={meta.secondary}
                title={meta.secondary}
                type="number"
                min="0"
                max="127"
                value={expression.secondary}
                onChange={event => onUpdateExpression(expression.id, {
                  secondary: Number(event.target.value),
                })}
              />
            : <span className="expression-unused" title="This message has one data value">—</span>}
          <input
            aria-label={`${meta.label} channel`}
            type="number"
            min="1"
            max="16"
            value={expression.channel + 1}
            onChange={event => onUpdateExpression(expression.id, {
              channel: Math.max(0, Math.min(15, Number(event.target.value) - 1)),
            })}
          />
          <input
            aria-label={`${meta.label} microtiming`}
            type="number"
            value={expression.timing_offset_micros}
            onChange={event => onUpdateExpression(expression.id, {
              timing_offset_micros: Number(event.target.value),
            })}
          />
          <button
            className="delete-note"
            aria-label={`Delete expression event ${expression.id}`}
            onClick={() => void onDeleteEvent(expression.id)}
          >×</button>
        </div>;
      })}
    </div>

    {hasTransforms && selectedExplanation && <div className="event-explanation">
      <div className="event-explanation-heading">
        <b>WHY {selectedExplanationIsRemoved ? 'REMOVED ' : 'EVENT '}
          {selectedExplanation.event_id}</b>
        <span>SOURCE {selectedExplanation.source_event_id}</span>
      </div>
      {selectedExplanation.steps.length
        ? <ol>
            {selectedExplanation.steps.map((step, index) => <li key={`${step.node_id}:${index}`}>
              <b>NODE {step.node_id} / {step.kind.replaceAll('_', ' ').toUpperCase()}</b>
              <span>{step.changes.join(', ').toUpperCase()}</span>
              <code>{step.input_event_id} → {step.output_event_id}</code>
              {step.resolved_parameter !== null && <span>VALUE {step.resolved_parameter}</span>}
              {step.resolved_secondary_parameter !== null
                && <span>SECONDARY {step.resolved_secondary_parameter}</span>}
            </li>)}
          </ol>
        : <p>Authored event reached this cycle unchanged.</p>}
    </div>}
  </>;
}
