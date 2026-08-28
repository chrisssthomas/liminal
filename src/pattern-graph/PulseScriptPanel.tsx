import type { PulseScriptCompilation } from '../desktop/contracts';

export function PulseScriptPanel(props: {
  source: string;
  compilation: PulseScriptCompilation | null;
  error: string;
  disabled: boolean;
  canCompile: boolean;
  onSource: (source: string) => void;
  onCompile: () => void;
  onApply: () => void;
}) {
  return <section className="pulse-script">
    <div className="pulse-script-heading">
      <h3>PULSESCRIPT</h3>
      <span>SAFE TEXT -&gt; VISUAL GRAPH IR</span>
    </div>
    <textarea
      aria-label="PulseScript source"
      spellCheck={false}
      value={props.source}
      disabled={props.disabled}
      onChange={event => props.onSource(event.target.value)}
    />
    <div className="generator-actions">
      <button disabled={!props.canCompile} onClick={props.onCompile}>CHECK</button>
      <button disabled={!props.canCompile || props.disabled} onClick={props.onApply}>
        REPLACE GRAPH FROM SCRIPT
      </button>
    </div>
    {props.compilation && !props.error && <code className="pulse-script-result">
      {props.compilation.node_count} NODES / {props.compilation.definition_count} DEFINITIONS
      {' / '}{props.compilation.instruction_count} INSTRUCTIONS
      {' / '}{props.compilation.node_kinds.join(' -> ')}
    </code>}
    {props.error && <pre className="pulse-script-error" role="alert">{props.error}</pre>}
    <small>
      Compilation is bounded and deterministic. Applying replaces only the selected pattern graph;
      the generated nodes remain editable in the visual inspector.
    </small>
  </section>;
}
