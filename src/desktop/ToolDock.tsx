export type ToolDockId =
  | 'transform'
  | 'rhythm'
  | 'harmony'
  | 'motif'
  | 'relationships'
  | 'evolve'
  | 'perform'
  | 'project'
  | 'guide';

const tools: ReadonlyArray<{ id: ToolDockId; label: string; hint: string }> = [
  { id: 'transform', label: 'Transform', hint: 'Pattern graph and PulseScript' },
  { id: 'rhythm', label: 'Rhythm', hint: 'Role-aware drums and generation' },
  { id: 'harmony', label: 'Harmony', hint: 'Voice leading and tension' },
  { id: 'motif', label: 'Motif', hint: 'Develop melodic identity' },
  { id: 'relationships', label: 'Relations', hint: 'Inter-track behaviour' },
  { id: 'evolve', label: 'Evolve', hint: 'Long-form change' },
  { id: 'perform', label: 'Perform', hint: 'Takes and Link sync' },
  { id: 'project', label: 'Project', hint: 'Save, load, import, export' },
  { id: 'guide', label: 'Guide', hint: 'First run and Ableton setup' },
];

type Props = {
  active: ToolDockId;
  onChange: (tool: ToolDockId) => void;
};

export function ToolDock({ active, onChange }: Props) {
  const activeTool = tools.find(tool => tool.id === active) ?? tools[0];

  return <div className="tool-dock-header">
    <div className="tool-dock-tabs" role="tablist" aria-label="Musical tools">
      {tools.map(tool => <button
        key={tool.id}
        role="tab"
        aria-selected={tool.id === active}
        className={tool.id === active ? 'active' : ''}
        title={tool.hint}
        onClick={() => onChange(tool.id)}
      >{tool.label}</button>)}
    </div>
    <span className="tool-dock-context">{activeTool.hint}</span>
  </div>;
}
