import type { RouteStatus } from '../desktop/contracts';

type Props = {
  routes: RouteStatus[];
};

const outputName = (destination: string) =>
  destination.startsWith('output:') ? destination.slice('output:'.length) : destination;

export function RouteHealth({ routes }: Props) {
  if (routes.length === 0) return null;

  return <div className="route-health" aria-label="MIDI route health">
    <h3>OUTPUT HEALTH</h3>
    {routes.map(route => <div
      className={`route-health-row ${route.state}`}
      key={route.destination}
      title={route.last_error ?? undefined}
    >
      <span className="route-health-state">{route.state === 'connected' ? 'ONLINE' : 'RECONNECTING'}</span>
      <span className="route-health-name">{outputName(route.destination)}</span>
      <small>
        {route.recoveries} recovered / {route.dropped_messages} dropped
        {route.reconnect_attempts > 0 ? ` / ${route.reconnect_attempts} attempts` : ''}
      </small>
    </div>)}
  </div>;
}
