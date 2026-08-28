import type { LinkStatus, ProjectSummary } from './contracts';

export type LinkConfiguration = {
  enabled?: boolean;
  start_stop_sync?: boolean;
  quantum?: number;
};

type Props = {
  project: ProjectSummary | null;
  playing: boolean;
  status: LinkStatus | null;
  onConfigure: (configuration: LinkConfiguration) => void;
};

export function LinkPanel({ project, playing, status, onConfigure }: Props) {
  return <>
    <h2>ABLETON LINK</h2>
    <div className="link-controls">
      <label className="link-toggle">
        <input
          type="checkbox"
          checked={project?.link_enabled ?? false}
          disabled={playing}
          onChange={event => onConfigure({ enabled: event.target.checked })}
        /> ENABLE LINK
      </label>
      <label className="link-toggle">
        <input
          type="checkbox"
          checked={project?.link_start_stop_sync ?? true}
          disabled={playing || !project?.link_enabled}
          onChange={event => onConfigure({ start_stop_sync: event.target.checked })}
        /> START / STOP SYNC
      </label>
      <label>QUANTUM (BEATS)
        <input
          type="number"
          min="1"
          max="64"
          value={project?.link_quantum ?? 4}
          disabled={playing || !project?.link_enabled}
          onChange={event => onConfigure({ quantum: Number(event.target.value) })}
        />
      </label>
    </div>
    <p className={status?.peers ? 'link-readout active' : 'link-readout'}>
      {project?.link_enabled
        ? 'LINK ' + (status?.peers ?? 0) + ' PEER' + (status?.peers === 1 ? '' : 'S') + ' / '
          + (status?.tempo_bpm ?? project.tempo_bpm).toFixed(2) + ' BPM / PHASE '
          + (status?.phase ?? 0).toFixed(2)
        : 'Link is off. Enable Link in Ableton Live and here to share tempo, phase, and optionally transport.'}
    </p>
  </>;
}
