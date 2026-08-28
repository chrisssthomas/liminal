import { openUrl } from '@tauri-apps/plugin-opener';
import { useState } from 'react';
import type { ManagedVirtualPortStatus } from '../desktop/contracts';

type ManagedVirtualPortProps = {
  status: ManagedVirtualPortStatus | null;
};

const stateLabel: Record<ManagedVirtualPortStatus['state'], string> = {
  ready: 'ONLINE',
  initializing: 'STARTING IN BACKGROUND',
  unsupported_platform: 'WINDOWS BUILD ONLY',
  runtime_missing: 'RUNTIME REQUIRED',
  service_unavailable: 'SERVICE OFFLINE',
  transport_unavailable: 'TRANSPORT UNAVAILABLE',
  creation_failed: 'CREATION FAILED',
  connection_failed: 'CONNECTION FAILED',
  send_failed: 'SEND FAILED',
};

export function ManagedVirtualPort({ status }: ManagedVirtualPortProps) {
  const [openError, setOpenError] = useState<string | null>(null);

  if (!status) {
    return <section className="managed-midi pending">
      <span>BUILT-IN MIDI PORT</span>
      <strong>CHECKING...</strong>
    </section>;
  }

  const ready = status.state === 'ready';
  const openRuntimePage = async () => {
    try {
      await openUrl(status.runtime_download_url);
      setOpenError(null);
    } catch (error) {
      setOpenError(String(error));
    }
  };

  return <section className={`managed-midi ${ready ? 'ready' : 'unavailable'}`}>
    <div>
      <span>BUILT-IN MIDI PORT</span>
      <strong>{stateLabel[status.state]}</strong>
    </div>
    <b>{status.name}</b>
    <p>{status.detail}</p>
    {!ready && !['initializing', 'unsupported_platform'].includes(status.state)
      && <div className="managed-midi-runtime">
      <p>Install Microsoft's matching Windows MIDI Services runtime, then refresh MIDI.</p>
      <button type="button" onClick={() => void openRuntimePage()}>
        OPEN MICROSOFT DOWNLOAD
      </button>
      <p>Or select any installed virtual MIDI output below.</p>
      {openError && <p className="managed-midi-open-error">Could not open the browser: {openError}</p>}
    </div>}
  </section>;
}
