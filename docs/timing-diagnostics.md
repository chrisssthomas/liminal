# Timing diagnostics

Every scheduled native note send records intended offset, actual send offset, absolute error, and MIDI bytes in a bounded 4,096-entry ring. Clock messages are counted separately.

On Stop, LIMINAL reports:

- sample count;
- median absolute error;
- p95, p99, and p99.9 absolute error;
- maximum absolute error;
- send and recovery failures;
- active notes remaining;
- input drops;
- MIDI Clock message count.

Automated tests verify percentile calculation, deterministic ordering, safe stop, failed-note retry, live scene and macro timing, Start/Clock/Stop framing, cross-boundary note-offs, and exact export of tuplets.

## Hardware acceptance procedure

1. Create a dedicated bidirectional MIDI 1.0 loopback endpoint.
2. Verify it with the CLI note-free CC probe.
3. Play a dense fixture for at least five minutes and retain the JSON report.
4. Repeat idle, under CPU load, and with the UI continuously repainting.
5. Record local scheduled-to-send percentiles and loopback receive percentiles separately.
6. Confirm dropped messages and active notes remaining are zero.

The target is 99.9% of local sends within ±1 ms. No hardware timing claim is made until a real endpoint is installed and these runs are recorded. The existing Midinous Clock pair did not pass the general loopback probe.