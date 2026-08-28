# Troubleshooting stuck notes

LIMINAL tracks active notes by MIDI channel and pitch.

On normal Stop it:

1. stops scheduling new events;
2. sends an explicit note-off for every active note;
3. sends CC 123 on each active channel;
4. records every failed recovery send;
5. reports any notes that remain unresolved.

## If a note remains

- Press the red **PANIC** button. It works while playing or stopped and targets every configured native output.
- Check the route status and playback report.
- Confirm the virtual or hardware port is connected.
- Stop Live and disable then re-enable the affected MIDI input.
- If LIMINAL reports a route failure, reconnect that output and press **PANIC** again. Use the instrument panic function too if it has one.
- Avoid reconnecting by numeric port index. LIMINAL uses a name and duplicate
  occurrence and does not silently select another device.

## Automatic output recovery

During playback, every native output has an **ONLINE** or **RECONNECTING** state in MIDI Routing. A send failure disconnects only that route. LIMINAL keeps healthy outputs running and retries the failed endpoint on a background worker; connection work never runs on the scheduler thread.

When the endpoint returns, LIMINAL sends exact note-offs for the affected track ledger followed by CC 123, then resumes delivery. A recovered Clock route is resynchronized with Stop, Song Position Pointer, and Start or Continue. The readout retains attempt, recovery, and dropped-message counts, and Stop includes final route diagnostics in its report.

A route that is missing before Start appears as **RECONNECTING** and is retried without stopping healthy routes; transport may arm even when every configured output is absent. Native inputs also retain their exact stable ID and show **INPUT RECONNECTING** while the shared UI/recording, Clock, and controller queues remain armed. Route loss never counts as a successful send. Application Panic isolates failures: it continues across healthy destinations and reports every route it could not clear.
