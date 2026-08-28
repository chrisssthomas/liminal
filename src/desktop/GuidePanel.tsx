type GuideStepProps = {
  number: string;
  title: string;
  children: React.ReactNode;
};

function GuideStep({ number, title, children }: GuideStepProps) {
  return <article className="guide-step">
    <span className="guide-step-number">{number}</span>
    <div>
      <h3>{title}</h3>
      {children}
    </div>
  </article>;
}

export function GuidePanel() {
  return <div className="guide-panel">
    <div className="guide-intro">
      <div>
        <span className="eyebrow">QUICK START</span>
        <h2>LIMINAL + ABLETON LIVE</h2>
        <p>Use LIMINAL as the sequencer, its app-owned MIDI port for notes, and Ableton Link for tempo and transport.</p>
      </div>
      <div className="integration-verdict">
        <strong>STANDALONE IS THE RIGHT MODE</strong>
        <span>A VST is not required and would limit LIMINAL's independent tracks, MIDI channels, and hardware outputs.</span>
      </div>
    </div>
    <div className="guide-steps">
      <GuideStep number="01" title="Bring the built-in MIDI port online">
        <p>LIMINAL creates <code>LIMINAL To Live</code> for its own lifetime through Windows MIDI Services. If Routing says Runtime Required, install Microsoft's RC4 x64 App SDK Runtime from the displayed release page, then restart LIMINAL.</p>
      </GuideStep>
      <GuideStep number="02" title="Enable the cable in Live">
        <p>Live Settings → Link, Tempo & MIDI → enable <b>Track</b> for the cable input. Leave <b>Sync</b> off when using Link.</p>
      </GuideStep>
      <GuideStep number="03" title="Build the receiving tracks">
        <p>Create Live MIDI tracks with instruments. Choose the cable under MIDI From, select each LIMINAL channel, and use Monitor In.</p>
      </GuideStep>
      <GuideStep number="04" title="Route LIMINAL">
        <p>Select the cable under MIDI Routing, then use Route All Tracks Here. Each LIMINAL track keeps its own MIDI channel.</p>
      </GuideStep>
      <GuideStep number="05" title="Synchronize with Link">
        <p>Enable Link in Live and in LIMINAL's Perform tab. Link carries tempo and phase; LIMINAL To Live carries the notes.</p>
      </GuideStep>
      <GuideStep number="06" title="Make and perform a variation">
        <p>Edit notes in Tracker or Grid, shape them in the tool dock, capture scenes, press Start, and use Panic if a receiver ever holds a note.</p>
      </GuideStep>
    </div>
    <div className="guide-notes">
      <p><b>No MIDI?</b> Confirm Live's Track input is enabled, Monitor is In, and LIMINAL's route says ONLINE.</p>
      <p><b>Start times out?</b> A MIDI driver did not answer. LIMINAL remains usable: refresh MIDI ports or select another output, then press Start again.</p>
      <p><b>Wrong tempo?</b> Use Link or MIDI Clock, never both. Link is recommended for Live on the same computer.</p>
      <p><b>Updating?</b> Close LIMINAL and run the newer installer over the existing version. Projects and settings remain in place.</p>
    </div>
  </div>;
}
