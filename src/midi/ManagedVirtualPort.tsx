import type { ManagedVirtualPortStatus } from '../desktop/contracts';

type ManagedVirtualPortProps = {
  status: ManagedVirtualPortStatus | null;
};

const stateLabel: Record<ManagedVirtualPortStatus['state'], string> = {
  ready: 'ONLINE',
  unsupported_platform: 'WINDOWS BUILD ONLY',
  runtime_missing: 'RUNTIME REQUIRED',
  service_unavailable: 'SERVICE OFFLINE',
  transport_unavailable: 'TRANSPORT UNAVAILABLE',
  creation_failed: 'CREATION FAILED',
  connection_failed: 'CONNECTION FAILED',
  send_failed: 'SEND FAILED',
};

export function ManagedVirtualPort({ status }: ManagedVirtualPortProps) {
  if (!status) {
    return <section className="managed-midi pending">
      <span>BUILT-IN MIDI PORT</span>
      <strong>CHECKING...</strong>
    </section>;
  }

  const ready = status.state === 'ready';
  return <section className={`managed-midi ${ready ? 'ready' : 'unavailable'}`}>
    <div>
      <span>BUILT-IN MIDI PORT</span>
      <strong>{stateLabel[status.state]}</strong>
    </div>
    <b>{status.name}</b>
    <p>{status.detail}</p>
    {!ready && status.state !== 'unsupported_platform' && <p className="managed-midi-runtime">
      Install Microsoft Windows MIDI Services RC4, then restart LIMINAL.<br />
      <code>{status.runtime_download_url}</code>
    </p>}
  </section>;
}
