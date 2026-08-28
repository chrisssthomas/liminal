type Props = {
  projectPath: string;
  importPath: string;
  exportPath: string;
  playing: boolean;
  recording: boolean;
  onProjectPath: (path: string) => void;
  onImportPath: (path: string) => void;
  onExportPath: (path: string) => void;
  onSave: () => void;
  onLoad: () => void;
  onImport: () => void;
  onExport: () => void;
};

export function ProjectFilesPanel({
  projectPath,
  importPath,
  exportPath,
  playing,
  recording,
  onProjectPath,
  onImportPath,
  onExportPath,
  onSave,
  onLoad,
  onImport,
  onExport,
}: Props) {
  return <>
    <h2>PROJECT FILES</h2>
    <label>PROJECT PATH
      <input value={projectPath} onChange={event => onProjectPath(event.target.value)}/>
    </label>
    <div className="file-actions">
      <button onClick={onSave}>SAVE</button>
      <button onClick={onLoad}>LOAD</button>
    </div>
    <label>MIDI IMPORT PATH
      <input value={importPath} onChange={event => onImportPath(event.target.value)}/>
    </label>
    <button disabled={playing || recording} onClick={onImport}>IMPORT MIDI AS PROJECT</button>
    <label>MIDI EXPORT PATH
      <input value={exportPath} onChange={event => onExportPath(event.target.value)}/>
    </label>
    <button onClick={onExport}>EXPORT 16 BARS</button>
    <p>Paths may be absolute or relative to the app's working directory.</p>
  </>;
}
