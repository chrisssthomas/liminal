import type { InputConnectionStatus } from '../desktop/contracts';

type Props = {
  status: InputConnectionStatus | null;
};

const inputName = (portId: string) =>
  portId.startsWith('input:') ? portId.slice('input:'.length) : portId;

export function InputHealth({ status }: Props) {
  if (!status) return null;
  const connected = status.state === 'connected';
  return <p
    className={connected ? 'clock-readout active' : 'clock-readout error'}
    title={status.last_error ?? undefined}
  >
    INPUT {connected ? 'ONLINE' : 'RECONNECTING'} / {inputName(status.port_id)}
    {status.recoveries > 0 ? ` / ${status.recoveries} recovered` : ''}
    {status.reconnect_attempts > 0 ? ` / ${status.reconnect_attempts} attempts` : ''}
  </p>;
}
