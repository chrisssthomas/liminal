import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  TuningPanel,
  type TuningOutputConfig,
  type TuningPitch,
} from './tuning/TuningPanel';
import './midi.css';
import {
  SceneLauncher,
  type PlaybackLiveStatus,
} from './scenes/SceneLauncher';
import {
  ParameterPatternEditor,
  type ParameterPatternState,
} from './pattern-graph/ParameterPatternEditor';
import { PulseScriptPanel } from './pattern-graph/PulseScriptPanel';
import { TensionPanel } from './music/TensionPanel';
import { HarmonyPanel } from './music/HarmonyPanel';
import { MotifPanel } from './music/MotifPanel';
import { useMotifController } from './music/useMotifController';
import { DrumRolePanel } from './rhythm/DrumRolePanel';
import { useDrumRoleController } from './rhythm/useDrumRoleController';
import { RelationshipPanel } from './relationships/RelationshipPanel';
import { useRelationshipController } from './relationships/useRelationshipController';

import {
  transformCatalog,
  transformCatalogEntry,
} from './pattern-graph/transformCatalog';
import { expressionMeta } from './desktop/expression';
import { AppHeader } from './desktop/AppHeader';
import { GuidePanel } from './desktop/GuidePanel';
import { ToolDock, type ToolDockId } from './desktop/ToolDock';
import {
  PerformanceTakePanel,
  type PerformanceEventDraft,
} from './desktop/PerformanceTakePanel';
import { LinkPanel, type LinkConfiguration } from './desktop/LinkPanel';
import { ProjectFilesPanel } from './desktop/ProjectFilesPanel';
import {
  EvolutionPanel,
  GeneratorPanel,
  isTrajectoryMode,
  type EvolutionDraft,
  type GeneratorDraft,
  type TrajectoryDraft,
  type WeightedUrnDraft,
} from './desktop/GenerativePanels';
import { TrackerEditor } from './tracker/TrackerEditor';
import { StepGridEditor } from './grid/StepGridEditor';
import { RouteHealth } from './midi/RouteHealth';
import { InputHealth } from './midi/InputHealth';
import { ManagedVirtualPort } from './midi/ManagedVirtualPort';
import type {
  ControllerRuntimeStatus,
  EventExplanation,
  EvolutionState,
  ExpressionEvent,
  ExpressionKind,
  HarmonyCycle,
  HarmonyLaneRequest,
  HistoryStatus,
  InputConnectionStatus,
  InputSnapshot,
  LinkStatus,
  MidiClockSnapshot,
  MidiImportResult,
  ManagedVirtualPortStatus,
  Note,
  PatternTransform,
  PatternTransformKind,
  PanicReport,
  PlaybackReport,
  PortInfo,
  PulseScriptCompilation,
  ProjectSummary,
  ProjectTrack,
  RecordingReport,
  RouteStatus,
  SceneEvolutionPolicy,
  TensionReport,
  TensionSettings,
  Time,
  TransformPreview,
  TransformTrace,
} from './desktop/contracts';

const fallback: Note[] = [
  { id: '1', start: { numerator: 0, denominator: 1 }, duration: { numerator: 1, denominator: 4 }, pitch: 36, velocity: 112, channel: 9, timing_offset_micros: 0 },
  { id: '2', start: { numerator: 1, denominator: 2 }, duration: { numerator: 1, denominator: 4 }, pitch: 38, velocity: 104, channel: 9, timing_offset_micros: 3500 },
];

export function LiminalDesktop() {
  const [notes, setNotes] = useState<Note[]>(fallback);
  const [expressionEvents, setExpressionEvents] = useState<ExpressionEvent[]>([]);
  const [newExpressionKind, setNewExpressionKind] = useState<ExpressionKind>('control_change');
  const [editorMode, setEditorMode] = useState<'tracker' | 'grid'>('tracker');
  const [inspectorTool, setInspectorTool] = useState<ToolDockId>('transform');
  const [project, setProject] = useState<ProjectSummary | null>(null);
  const [selectedTrackId, setSelectedTrackId] = useState<number | null>(null);
  const [outputs, setOutputs] = useState<PortInfo[]>([]);
  const [managedMidi, setManagedMidi] = useState<ManagedVirtualPortStatus | null>(null);
  const [inputs, setInputs] = useState<PortInfo[]>([]);
  const [inputId, setInputId] = useState('');
  const [inputConnection, setInputConnection] = useState<InputConnectionStatus | null>(null);
  const [controllerTargetKind, setControllerTargetKind] = useState<'probability' | 'scene' | 'track_mute'>('probability');
  const [controllerTargetId, setControllerTargetId] = useState(0);
  const [controllerMappingName, setControllerMappingName] = useState('Performance control');
  const [controllerMinimum, setControllerMinimum] = useState(0);
  const [controllerMaximum, setControllerMaximum] = useState(1000);
  const [controllerRuntime, setControllerRuntime] = useState<ControllerRuntimeStatus | null>(null);
  const controllerActionsRef = useRef(0);
  const [playing, setPlaying] = useState(false);
  const [transportBusy, setTransportBusy] = useState<'starting' | 'stopping' | null>(null);
  const [panicBusy, setPanicBusy] = useState(false);
  const [inputBusy, setInputBusy] = useState(false);
  const [recording, setRecording] = useState(false);
  const [midiActivity, setMidiActivity] = useState(0);
  const [droppedInput, setDroppedInput] = useState(0);
  const [projectPath, setProjectPath] = useState('liminal-project.json');
  const [importPath, setImportPath] = useState('import.mid');
  const [exportPath, setExportPath] = useState('liminal-export.mid');
  const [launchQuantization, setLaunchQuantization] = useState('bar');
  const [customLaunchNumerator, setCustomLaunchNumerator] = useState(1);
  const [customLaunchDenominator, setCustomLaunchDenominator] = useState(1);
  const [sceneEvolutionPolicy, setSceneEvolutionPolicy] = useState<SceneEvolutionPolicy>('preserve');
  const [playbackLiveStatus, setPlaybackLiveStatus] = useState<PlaybackLiveStatus | null>(null);
  const [lastRouteStatuses, setLastRouteStatuses] = useState<RouteStatus[]>([]);
  const [sceneName, setSceneName] = useState('');
  const [generator, setGenerator] = useState<GeneratorDraft>({
    pulses: 7,
    steps: 16,
    rotation: 1,
    pitch: 42,
    velocity: 78,
    probability_milli: 780,
    ratchet_base: 1,
    ratchet_increment: 1,
    ratchet_every_cycles: 8,
    ratchet_maximum: 4,
  });
  const [evolutionConfig, setEvolutionConfig] = useState<EvolutionDraft>({
    increment: 1,
    every_cycles: 4,
    maximum_pulses: 13,
    high_threshold: 12,
    high_cycles: 2,
    sparse_pulses: 3,
    sparse_cycles: 2,
    history_capacity: 16,
  });
  const [weightedUrnConfig, setWeightedUrnConfig] = useState<WeightedUrnDraft>({
    values: '2, 7, 13',
    weights: '8, 3, 1',
    fatigue_milli: 800,
    recovery_milli: 125,
    seed_offset: '0',
    history_capacity: 16,
  });
  const [trajectoryConfig, setTrajectoryConfig] = useState<TrajectoryDraft>({
    mode: 'oscillate',
    initial_value: 2,
    target_value: 8,
    amount: 2,
    every_cycles: 1,
    lower: 2,
    upper: 12,
    reset_at: 12,
    reset_to: 2,
    history_capacity: 16,
  });
  const [evolutionState, setEvolutionState] = useState<EvolutionState | null>(null);
  const [status, setStatus] = useState('connecting to engine');
  const [history, setHistory] = useState<HistoryStatus>({ can_undo: false, can_redo: false });
  const [link, setLink] = useState<LinkStatus | null>(null);
  const [clock, setClock] = useState<MidiClockSnapshot | null>(null);
  const [newTransformKind, setNewTransformKind] = useState<PatternTransformKind>('transpose');
  const [pulseScriptSource, setPulseScriptSource] = useState(
    'def lift = transpose(semitones=7) |> scale_quantize(root=2, mask=2741);\n'
      + 'seed |> use(name=lift)\n'
      + '  |> ratchet(count=choose([2, 3], weights=[8, 2], seed=17), gate=700) '
      + 'when cycle % 4 == 3;',
  );
  const [pulseScriptCompilation, setPulseScriptCompilation] =
    useState<PulseScriptCompilation | null>(null);
  const [pulseScriptError, setPulseScriptError] = useState('');
  const [tensionReport, setTensionReport] = useState<TensionReport | null>(null);
  const [tensionError, setTensionError] = useState('');
  const [harmonyPreview, setHarmonyPreview] = useState<HarmonyCycle | null>(null);
  const [harmonyError, setHarmonyError] = useState('');
  const [reusableName, setReusableName] = useState('My Transform');
  const [selectedReusableId, setSelectedReusableId] = useState<number | null>(null);
  const [previewCycle, setPreviewCycle] = useState(0);
  const [takeBars, setTakeBars] = useState(128);
  const [transformTraces, setTransformTraces] = useState<TransformTrace[]>([]);
  const [eventExplanations, setEventExplanations] = useState<EventExplanation[]>([]);
  const [removedExplanations, setRemovedExplanations] = useState<EventExplanation[]>([]);
  const [selectedExplanationId, setSelectedExplanationId] = useState<string | null>(null);
  const [selectedExplanationIsRemoved, setSelectedExplanationIsRemoved] = useState(false);
  const linkTransition = useRef<boolean | null>(null);

  const selectedTrack = useMemo(
    () => project?.tracks.find(track => track.id === selectedTrackId) ?? null,
    [project, selectedTrackId],
  );
  const selectedPattern = useMemo(
    () => selectedTrack?.patterns.find(pattern => pattern.id === selectedTrack.active_pattern) ?? null,
    [selectedTrack],
  );
  const selectedTransformGraph = useMemo(
    () => project?.pattern_transforms.find(graph =>
      graph.track_id === selectedTrackId && graph.pattern_id === selectedTrack?.active_pattern) ?? null,
    [project?.pattern_transforms, selectedTrackId, selectedTrack?.active_pattern],
  );
  const selectedHarmonyLane = useMemo(
    () => project?.harmony_lanes.find(lane =>
      lane.track_id === selectedTrackId && lane.pattern_id === selectedTrack?.active_pattern) ?? null,
    [project?.harmony_lanes, selectedTrackId, selectedTrack?.active_pattern],
  );
  const selectedExplanation = useMemo(
    () => (selectedExplanationIsRemoved ? removedExplanations : eventExplanations)
      .find(explanation => explanation.event_id === selectedExplanationId) ?? null,
    [
      eventExplanations,
      removedExplanations,
      selectedExplanationId,
      selectedExplanationIsRemoved,
    ],
  );
  const selectedLane = useMemo(
    () => project?.procedural_lanes.find(lane =>
      lane.track_id === selectedTrackId && lane.pattern_id === selectedTrack?.active_pattern) ?? null,
    [project, selectedTrackId, selectedTrack?.active_pattern],
  );  useEffect(() => {
    setTensionReport(null);
    setTensionError('');
  }, [selectedTrackId, previewCycle]);
  useEffect(() => {
    setHarmonyPreview(null);
    setHarmonyError('');
  }, [selectedTrackId, selectedTrack?.active_pattern, previewCycle]);

  const controllerTargetOptions = useMemo(() => {
    if (controllerTargetKind === 'probability') {
      return (project?.procedural_lanes ?? []).map(lane => ({
        id: lane.id,
        label: `${lane.name} / probability`,
      }));
    }
    if (controllerTargetKind === 'scene') {
      return (project?.scenes ?? []).map(scene => ({ id: scene.id, label: scene.name }));
    }
    return (project?.tracks ?? []).map(track => ({ id: track.id, label: `${track.name} mute` }));
  }, [controllerTargetKind, project?.procedural_lanes, project?.scenes, project?.tracks]);

  useEffect(() => {
    if (!controllerTargetOptions.some(option => option.id === controllerTargetId)) {
      setControllerTargetId(controllerTargetOptions[0]?.id ?? 0);
    }
  }, [controllerTargetId, controllerTargetOptions]);

  const selectedEvolution = useMemo(
    () => project?.evolution_lanes.find(lane =>
      lane.procedural_lane_id === selectedLane?.id && lane.target === 'pulse_count') ?? null,
    [project?.evolution_lanes, selectedLane?.id],
  );
  useEffect(() => {
    if (!selectedLane) return;
    setGenerator({
      pulses: selectedLane.pulses,
      steps: selectedLane.steps,
      rotation: selectedLane.rotation,
      pitch: selectedLane.pitch,
      velocity: selectedLane.velocity,
      probability_milli: selectedLane.probability_milli,
      ratchet_base: selectedLane.ratchet_base,
      ratchet_increment: selectedLane.ratchet_increment,
      ratchet_every_cycles: selectedLane.ratchet_every_cycles,
      ratchet_maximum: selectedLane.ratchet_maximum,
    });
    if (selectedEvolution?.mode !== 'weighted_urn') {
      const middle = Math.max(1, Math.floor(selectedLane.steps / 2));
      setWeightedUrnConfig(current => ({
        ...current,
        values: selectedLane.steps === 1 ? '0, 1' : `0, ${middle}, ${selectedLane.steps}`,
        weights: selectedLane.steps === 1 ? '3, 1' : '8, 3, 1',
      }));
    }
    if (!selectedEvolution || !isTrajectoryMode(selectedEvolution.mode)) {
      const lower = Math.min(2, selectedLane.steps - 1);
      const upper = selectedLane.steps;
      setTrajectoryConfig(current => ({
        ...current,
        initial_value: Math.min(selectedLane.pulses, selectedLane.steps),
        target_value: Math.floor(selectedLane.steps / 2),
        amount: 1,
        lower,
        upper,
        reset_at: upper,
        reset_to: lower,
      }));
    }
  }, [selectedEvolution?.mode, selectedLane]);

  useEffect(() => {
    if (!selectedEvolution) {
      setEvolutionState(null);
      return;
    }
    setEvolutionConfig({
      increment: selectedEvolution.increment,
      every_cycles: selectedEvolution.every_cycles,
      maximum_pulses: selectedEvolution.maximum,
      high_threshold: selectedEvolution.high_threshold,
      high_cycles: selectedEvolution.high_cycles,
      sparse_pulses: selectedEvolution.sparse_pulses,
      sparse_cycles: selectedEvolution.sparse_cycles,
      history_capacity: selectedEvolution.history_capacity,
    });
    if (selectedEvolution.mode === 'weighted_urn') {
      setWeightedUrnConfig({
        values: selectedEvolution.urn_values.join(', '),
        weights: selectedEvolution.urn_weights.join(', '),
        fatigue_milli: selectedEvolution.urn_fatigue_milli,
        recovery_milli: selectedEvolution.urn_recovery_milli,
        seed_offset: selectedEvolution.urn_seed_offset,
        history_capacity: selectedEvolution.history_capacity,
      });
    }
    if (isTrajectoryMode(selectedEvolution.mode)) {
      setTrajectoryConfig({
        mode: selectedEvolution.mode as TrajectoryDraft['mode'],
        initial_value: selectedEvolution.initial_value,
        target_value: selectedEvolution.trajectory_target,
        amount: selectedEvolution.trajectory_amount,
        every_cycles: selectedEvolution.every_cycles,
        lower: selectedEvolution.trajectory_lower,
        upper: selectedEvolution.trajectory_upper,
        reset_at: selectedEvolution.trajectory_reset_at,
        reset_to: selectedEvolution.trajectory_reset_to,
        history_capacity: selectedEvolution.history_capacity,
      });
    }
  }, [selectedEvolution]);

  useEffect(() => {
    if (!selectedEvolution) {
      setEvolutionState(null);
      return;
    }
    void invoke<EvolutionState>('evolution_state', {
      evolutionLaneId: selectedEvolution.id,
      cycle: previewCycle,
    })
      .then(setEvolutionState)
      .catch(error => setStatus('evolution preview error: ' + String(error)));
  }, [selectedEvolution, previewCycle]);
  useEffect(() => {
    let cancelled = false;
    void invoke<ProjectSummary>('project_summary')
      .then(summary => {
        if (cancelled) return;
        setProject(summary);
        setSelectedTrackId(summary.tracks[0]?.id ?? null);
        setInputId(summary.midi_clock_input ?? '');
        setStatus('engine connected / MIDI discovery running in the background');
        void invoke<HistoryStatus>('history_status').then(setHistory);
      })
      .catch(error => setStatus(`engine error: ${String(error)}`));

    void invoke<PortInfo[]>('midi_outputs')
      .then(available => { if (!cancelled) setOutputs(available); })
      .catch(error => { if (!cancelled) setStatus(`MIDI outputs unavailable: ${String(error)}`); });
    void invoke<PortInfo[]>('midi_inputs')
      .then(available => { if (!cancelled) setInputs(available); })
      .catch(error => { if (!cancelled) setStatus(`MIDI inputs unavailable: ${String(error)}`); });
    void invoke<ManagedVirtualPortStatus>('managed_virtual_midi_status')
      .then(managed => { if (!cancelled) setManagedMidi(managed); });

    const initialization = window.setTimeout(() => {
      void invoke<ManagedVirtualPortStatus>('refresh_managed_virtual_midi_status')
        .then(managed => {
          if (cancelled) return;
          setManagedMidi(managed);
          setStatus(managed.state === 'ready'
            ? 'engine connected / built-in MIDI port online'
            : `engine connected / ${managed.detail}`);
          if (managed.state === 'ready') {
            void invoke<PortInfo[]>('midi_outputs').then(available => {
              if (!cancelled) setOutputs(available);
            });
          }
        })
        .catch(error => {
          if (!cancelled) setStatus(`built-in MIDI port unavailable: ${String(error)}`);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(initialization);
    };
  }, []);

  useEffect(() => {
    if (selectedTrackId === null) {
      setNotes([]);
      setExpressionEvents([]);
      setEventExplanations([]);
      setRemovedExplanations([]);
      setSelectedExplanationId(null);
      return;
    }
    void invoke<ExpressionEvent[]>('tracker_expression_events', { trackId: selectedTrackId })
      .then(setExpressionEvents)
      .catch(error => setStatus('expression tracker error: ' + String(error)));
    if (selectedTransformGraph?.nodes.length) {
      invoke<TransformPreview>('preview_pattern_transforms', {
        trackId: selectedTrackId,
        cycle: previewCycle,
      })
        .then(preview => {
          setNotes(preview.notes);
          setTransformTraces(preview.traces);
          setEventExplanations(preview.explanations);
          setRemovedExplanations(preview.removed_explanations);
          const firstSurvivor = preview.explanations[0];
          const firstRemoved = preview.removed_explanations[0];
          setSelectedExplanationIsRemoved(!firstSurvivor && Boolean(firstRemoved));
          setSelectedExplanationId(firstSurvivor?.event_id ?? firstRemoved?.event_id ?? null);
        })
        .catch(error => setStatus('tracker error: ' + String(error)));
    } else {
      setTransformTraces([]);
      setEventExplanations([]);
      setRemovedExplanations([]);
      setSelectedExplanationId(null);
      invoke<Note[]>('tracker_notes', { trackId: selectedTrackId })
        .then(setNotes)
        .catch(error => setStatus('tracker error: ' + String(error)));
    }
  }, [selectedTrackId, selectedTransformGraph, previewCycle]);
  useEffect(() => {
    if (!inputId) {
      setInputConnection(null);
      return;
    }
    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const snapshot = await invoke<InputSnapshot>('poll_midi_input');
        if (cancelled) return;
        setInputConnection(snapshot.connection);
        setMidiActivity(value => value + snapshot.events.length);
        setDroppedInput(snapshot.dropped_messages);
        if (snapshot.controller_mapping_learned) {
          const summary = await invoke<ProjectSummary>('project_summary');
          if (!cancelled) {
            setProject(summary);
            setStatus('controller learned / mapping is active');
          }
        }
      } catch (error) {
        if (!cancelled) setStatus(`input error: ${String(error)}`);
      } finally {
        inFlight = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 100);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [inputId]);

  useEffect(() => {
    if (!inputId) {
      setControllerRuntime(null);
      return;
    }
    let cancelled = false;
    let inFlight = false;
    const refresh = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const runtime = await invoke<ControllerRuntimeStatus>('controller_runtime_status');
        if (cancelled) return;
        setControllerRuntime(runtime);
        if (runtime.actions_applied > controllerActionsRef.current) {
          controllerActionsRef.current = runtime.actions_applied;
          const summary = await invoke<ProjectSummary>('project_summary');
          if (!cancelled) setProject(summary);
        }
        if (runtime.last_error) setStatus(`controller error: ${runtime.last_error}`);
      } catch (error) {
        if (!cancelled) setStatus(`controller status error: ${String(error)}`);
      } finally {
        inFlight = false;
      }
    };
    void refresh();
    const timer = window.setInterval(() => void refresh(), 250);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [inputId]);

  useEffect(() => {
    if (!project?.link_enabled) {
      setLink(null);
      linkTransition.current = null;
      return;
    }

    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const snapshot = await invoke<LinkStatus>('link_status');
        if (cancelled) return;
        setLink(snapshot);
        setProject(current => current && {
          ...current,
          tempo_bpm: snapshot.tempo_bpm,
        });

        if (!project.link_start_stop_sync || snapshot.is_playing === playing || transportBusy) {
          linkTransition.current = null;
          return;
        }
        if (linkTransition.current === snapshot.is_playing) return;
        linkTransition.current = snapshot.is_playing;
        if (snapshot.is_playing) {
          setTransportBusy('starting');
          try {
            await invoke('start_transport');
            if (!cancelled) {
              setPlaying(true);
              setStatus('Link transport started on the shared quantum');
            }
          } finally {
            if (!cancelled) setTransportBusy(null);
          }
        } else {
          setTransportBusy('stopping');
          try {
            const report = await invoke<PlaybackReport>('stop_transport');
            const summary = await invoke<ProjectSummary>('project_summary');
            if (!cancelled) {
              setProject(summary);
              setPlaying(false);
              setLastRouteStatuses(report.route_statuses);
              setStatus('Link transport stopped / ' + report.messages_sent + ' MIDI messages');
            }
          } finally {
            if (!cancelled) setTransportBusy(null);
          }
        }
      } catch (error) {
        if (!cancelled) setStatus('Link error: ' + String(error));
      } finally {
        inFlight = false;
      }
    };

    void poll();
    const timer = window.setInterval(() => void poll(), 250);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [project?.link_enabled, project?.link_start_stop_sync, playing, transportBusy]);
  useEffect(() => {
    if (!project?.midi_clock_slave_enabled) {
      setClock(null);
      return;
    }
    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const snapshot = await invoke<MidiClockSnapshot>('midi_clock_status');
        if (!cancelled) setClock(snapshot);
      } catch (error) {
        if (!cancelled) setStatus('external clock error: ' + String(error));
      } finally {
        inFlight = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 100);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [project?.midi_clock_slave_enabled]);
  useEffect(() => {
    if (!playing) {
      setPlaybackLiveStatus(null);
      return;
    }
    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      if (cancelled || inFlight) return;
      inFlight = true;
      try {
        const next = await invoke<PlaybackLiveStatus>('playback_status');
        if (!cancelled) {
          setPlaybackLiveStatus(next);
          setLastRouteStatuses(next.routes);
        }
      } catch (error) {
        if (!cancelled) setStatus('playback status error: ' + String(error));
      } finally {
        inFlight = false;
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 100);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [playing]);
  const refreshHistory = () => {
    void invoke<HistoryStatus>('history_status').then(setHistory);
  };

  const refreshSelectedTrack = () => {
    if (selectedTrackId === null) {
      setNotes([]);
      setExpressionEvents([]);
      setEventExplanations([]);
      setRemovedExplanations([]);
      setSelectedExplanationId(null);
      return;
    }
    const noteRequest = selectedTransformGraph?.nodes.length
      ? invoke<TransformPreview>('preview_pattern_transforms', {
          trackId: selectedTrackId,
          cycle: previewCycle,
        })
      : invoke<Note[]>('tracker_notes', { trackId: selectedTrackId });
    void Promise.all([
      noteRequest,
      invoke<ExpressionEvent[]>('tracker_expression_events', { trackId: selectedTrackId }),
    ])
      .then(([noteResult, nextExpressions]) => {
        setExpressionEvents(nextExpressions);
        if (Array.isArray(noteResult)) {
          setNotes(noteResult);
          return;
        }
        setNotes(noteResult.notes);
        setTransformTraces(noteResult.traces);
        setEventExplanations(noteResult.explanations);
        setRemovedExplanations(noteResult.removed_explanations);
      })
      .catch(error => setStatus('tracker error: ' + String(error)));
  };
  const motif = useMotifController({
    project,
    setProject,
    trackId: selectedTrackId,
    patternId: selectedTrack?.active_pattern ?? null,
    cycle: previewCycle,
    refreshHistory,
    refreshSelectedTrack,
    setStatus,
  });

  const drumRoles = useDrumRoleController({
    project,
    setProject,
    trackId: selectedTrackId,
    patternId: selectedTrack?.active_pattern ?? null,
    cycle: previewCycle,
    refreshHistory,
    refreshSelectedTrack,
    setStatus,
  });
  const relationships = useRelationshipController({
    project,
    setProject,
    targetTrackId: selectedTrackId,
    refreshHistory,
    setStatus,
  });  const updateProjectTrack = (trackId: number, patch: Partial<ProjectTrack>) => {
    setProject(current => current && {
      ...current,
      tracks: current.tracks.map(track => track.id === trackId ? { ...track, ...patch } : track),
    });
  };

  const update = (id: string, patch: Partial<Note>) => {
    const current = notes.find(note => note.id === id);
    if (!current) return;
    const updated = { ...current, ...patch };
    setNotes(items => items.map(note => note.id === id ? updated : note));
    invoke('update_note', {
      update: {
        id: updated.id,
        start_numerator: updated.start.numerator,
        start_denominator: updated.start.denominator,
        duration_numerator: updated.duration.numerator,
        duration_denominator: updated.duration.denominator,
        pitch: updated.pitch,
        velocity: updated.velocity,
        timing_offset_micros: updated.timing_offset_micros,
      },
    })
      .then(() => {
        setStatus('edit committed');
        refreshHistory();
        refreshSelectedTrack();
      })
      .catch(error => {
        setStatus('edit rejected: ' + String(error));
        refreshSelectedTrack();
      });
  };

  const updateExpression = (id: string, patch: Partial<ExpressionEvent>) => {
    const current = expressionEvents.find(event => event.id === id);
    if (!current) return;
    const updated = { ...current, ...patch };
    setExpressionEvents(items => items.map(event => event.id === id ? updated : event));
    invoke('update_expression_event', {
      update: {
        id: updated.id,
        kind: updated.kind,
        start_numerator: updated.start.numerator,
        start_denominator: updated.start.denominator,
        primary: updated.primary,
        secondary: updated.secondary,
        channel: updated.channel,
        timing_offset_micros: updated.timing_offset_micros,
      },
    })
      .then(() => {
        setStatus('expression edit committed');
        refreshHistory();
        refreshSelectedTrack();
      })
      .catch(error => {
        setStatus('expression edit rejected: ' + String(error));
        refreshSelectedTrack();
      });
  };

  const changeExpressionKind = (expression: ExpressionEvent, kind: ExpressionKind) => {
    const [primary, secondary] = expressionMeta[kind].defaults;
    updateExpression(expression.id, { kind, primary, secondary });
  };

  const createExpressionEvent = async () => {
    if (selectedTrackId === null) return;
    try {
      await invoke<ExpressionEvent>('create_expression_event', {
        trackId: selectedTrackId,
        kind: newExpressionKind,
      });
      refreshSelectedTrack();
      refreshHistory();
      setStatus(expressionMeta[newExpressionKind].label + ' event created');
    } catch (error) {
      setStatus('expression create error: ' + String(error));
    }
  };
  const createNote = async () => {
    if (selectedTrackId === null) return;
    try {
      await invoke<Note>('create_note', { trackId: selectedTrackId });
      refreshSelectedTrack();
      refreshHistory();
      setStatus('note created');
    } catch (error) {
      setStatus('create error: ' + String(error));
    }
  };

  const createGridNote = async (
    start: Time,
    duration: Time,
    pitch: number,
    velocity: number,
  ) => {
    if (selectedTrackId === null) return;
    try {
      await invoke<Note>('create_note_at', {
        request: {
          track_id: selectedTrackId,
          start_numerator: start.numerator,
          start_denominator: start.denominator,
          duration_numerator: duration.numerator,
          duration_denominator: duration.denominator,
          pitch,
          velocity,
        },
      });
      refreshSelectedTrack();
      refreshHistory();
      setStatus(`grid note ${pitch} added at ${start.numerator}/${start.denominator}`);
    } catch (error) {
      setStatus('grid create error: ' + String(error));
      refreshSelectedTrack();
    }
  };
  const deleteEvent = async (eventId: string) => {
    try {
      await invoke('delete_event', { eventId });
      refreshSelectedTrack();
      refreshHistory();
      setStatus('event deleted');
    } catch (error) {
      setStatus('delete error: ' + String(error));
    }
  };

  const applyHistory = async (command: 'undo_project' | 'redo_project') => {
    try {
      const nextHistory = await invoke<HistoryStatus>(command);
      const summary = await invoke<ProjectSummary>('project_summary');
      setHistory(nextHistory);
      setProject(summary);
      refreshSelectedTrack();
      setStatus(command === 'undo_project' ? 'undo applied' : 'redo applied');
    } catch (error) {
      setStatus('history error: ' + String(error));
    }
  };
  const chooseOutput = async (id: string) => {
    if (selectedTrackId === null) return;
    try {
      await invoke('select_midi_output', { trackId: selectedTrackId, portId: id });
      updateProjectTrack(selectedTrackId, { destination: id });
      refreshHistory();
      setStatus(id ? 'selected track routed' : 'selected track unrouted');
    } catch (error) {
      setStatus(`route error: ${String(error)}`);
    }
  };

  const routeAllTracks = async () => {
    if (!project || !selectedTrack?.destination.startsWith('output:')) {
      setStatus('select an output on the current track first');
      return;
    }
    try {
      await Promise.all(project.tracks.map(track =>
        invoke('select_midi_output', { trackId: track.id, portId: selectedTrack.destination })));
      setProject({
        ...project,
        tracks: project.tracks.map(track => ({ ...track, destination: selectedTrack.destination })),
      });
      refreshHistory();
      setStatus('all tracks routed to the selected MIDI destination');
    } catch (error) {
      setStatus(`route error: ${String(error)}`);
    }
  };

  const refreshMidiEnvironment = async () => {
    try {
      const managed = await invoke<ManagedVirtualPortStatus>('refresh_managed_virtual_midi_status');
      const [availableOutputs, availableInputs] = await Promise.all([
        invoke<PortInfo[]>('midi_outputs'),
        invoke<PortInfo[]>('midi_inputs'),
      ]);
      setManagedMidi(managed);
      setOutputs(availableOutputs);
      setInputs(availableInputs);
      setStatus(managed.state === 'ready'
        ? 'MIDI refreshed / built-in port online'
        : `MIDI refreshed / ${availableOutputs.length} output${availableOutputs.length === 1 ? '' : 's'} available`);
    } catch (error) {
      setStatus(`MIDI refresh error: ${String(error)}`);
    }
  };

  const chooseChannel = async (displayChannel: number) => {
    if (selectedTrackId === null) return;
    const channel = displayChannel === 0 ? null : displayChannel - 1;
    try {
      await invoke('set_track_channel', { trackId: selectedTrackId, channel });
      updateProjectTrack(selectedTrackId, { channel_override: channel });
      refreshHistory();
      setStatus(channel === null ? 'using event channels' : `track channel set to ${channel + 1}`);
    } catch (error) {
      setStatus(`channel error: ${String(error)}`);
    }
  };

  const importScalaTuning = async (sclPath: string, kbmPath: string, scope: 'project' | 'track') => {
    if (scope === 'track' && selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('import_scala_tuning', {
        sclPath,
        kbmPath: kbmPath.trim() || null,
        trackId: scope === 'track' ? selectedTrackId : null,
      });
      setProject(summary);
      refreshHistory();
      setStatus(`imported Scala tuning for ${scope}`);
    } catch (error) {
      setStatus('Scala import error: ' + String(error));
    }
  };

  const resetScalaTuning = async (scope: 'project' | 'track') => {
    if (scope === 'track' && selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('reset_scala_tuning', {
        trackId: scope === 'track' ? selectedTrackId : null,
      });
      setProject(summary);
      refreshHistory();
      setStatus(`reset ${scope} tuning`);
    } catch (error) {
      setStatus('tuning reset error: ' + String(error));
    }
  };

  const configureTuningOutput = async (config: TuningOutputConfig) => {
    if (selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('set_track_tuning_output', {
        trackId: selectedTrackId,
        mode: config.mode,
        bendRangeSemitones: config.bendRangeSemitones,
        memberChannels: config.memberChannels,
        firstChannel: Math.max(0, config.firstChannel - 1),
        lastChannel: Math.max(0, config.lastChannel - 1),
      });
      setProject(summary);
      refreshHistory();
      setStatus(`configured ${config.mode.replaceAll('_', ' ')} output`);
    } catch (error) {
      setStatus('tuning output error: ' + String(error));
    }
  };

  const previewTuning = async (firstNote: number, lastNote: number): Promise<TuningPitch[]> => {
    if (selectedTrackId === null) return [];
    try {
      const inputNotes = Array.from({ length: lastNote - firstNote + 1 }, (_, index) => firstNote + index);
      const result = await invoke<TuningPitch[]>('tuning_preview', {
        trackId: selectedTrackId,
        inputNotes,
      });
      setStatus(`calculated ${result.length} pitch errors`);
      return result;
    } catch (error) {
      setStatus('tuning preview error: ' + String(error));
      return [];
    }
  };
  const chooseInput = async (id: string) => {
    if (inputBusy) return;
    const previousInputId = inputId;
    setInputBusy(true);
    try {
      if (!id) {
        if (project?.midi_clock_slave_enabled) {
          const summary = await invoke<ProjectSummary>('set_midi_clock_slave', {
            enabled: false,
            inputPort: null,
          });
          setProject(summary);
        }
        await invoke('disconnect_midi_input');
        setInputId('');
        setInputConnection(null);
        setStatus('MIDI input disconnected');
        return;
      }
      setInputId(id);
      if (project?.midi_clock_slave_enabled) {
        const summary = await invoke<ProjectSummary>('set_midi_clock_slave', {
          enabled: true,
          inputPort: id,
        });
        setProject(summary);
        setStatus('external MIDI Clock input armed');
      } else {
        await invoke('connect_midi_input', { portId: id });
        setStatus('input monitor armed');
      }
    } catch (error) {
      setInputId(previousInputId);
      setStatus('input error: ' + String(error));
    } finally {
      setInputBusy(false);
    }
  };
  const armControllerLearn = async () => {
    if (!inputId) {
      setStatus('connect a MIDI input before learning a controller');
      return;
    }
    if (!controllerTargetId) {
      setStatus('choose a valid controller target');
      return;
    }
    try {
      await invoke('arm_controller_learn', {
        name: controllerMappingName,
        targetKind: controllerTargetKind,
        targetId: controllerTargetId,
        minimum: controllerMinimum,
        maximum: controllerMaximum,
        quantization: launchQuantization,
      });
      setControllerRuntime(runtime => runtime ? { ...runtime, learn_armed: true } : runtime);
      setStatus('controller learn armed / move a CC or press a MIDI note');
    } catch (error) {
      setStatus(`controller learn error: ${String(error)}`);
    }
  };

  const cancelControllerLearn = async () => {
    try {
      await invoke('cancel_controller_learn');
      setControllerRuntime(runtime => runtime ? { ...runtime, learn_armed: false } : runtime);
      setStatus('controller learn cancelled');
    } catch (error) {
      setStatus(`controller learn error: ${String(error)}`);
    }
  };

  const setControllerEnabled = async (mappingId: number, enabled: boolean) => {
    try {
      const summary = await invoke<ProjectSummary>('set_controller_mapping_enabled', {
        mappingId,
        enabled,
      });
      setProject(summary);
      refreshHistory();
      setStatus(enabled ? 'controller mapping enabled' : 'controller mapping bypassed');
    } catch (error) {
      setStatus(`controller mapping error: ${String(error)}`);
    }
  };

  const makeControllerOmni = async (mappingId: number) => {
    try {
      const summary = await invoke<ProjectSummary>('set_controller_mapping_omni', {
        mappingId,
        omni: true,
      });
      setProject(summary);
      refreshHistory();
      setStatus('controller mapping now accepts every MIDI channel');
    } catch (error) {
      setStatus(`controller mapping error: ${String(error)}`);
    }
  };

  const removeControllerMapping = async (mappingId: number) => {
    try {
      const summary = await invoke<ProjectSummary>('remove_controller_mapping', { mappingId });
      setProject(summary);
      refreshHistory();
      setStatus('controller mapping removed');
    } catch (error) {
      setStatus(`controller mapping error: ${String(error)}`);
    }
  };

  const toggleRecording = async () => {
    if (selectedTrackId === null) return;
    try {
      if (recording) {
        const report = await invoke<RecordingReport>('stop_recording');
        setRecording(false);
        refreshSelectedTrack();
        refreshHistory();
        setStatus('recorded ' + report.notes_recorded + ' notes + '
          + report.expressions_recorded + ' expression events');
      } else {
        await invoke('start_recording', { trackId: selectedTrackId });
        setRecording(true);
        setStatus('recording MIDI input to ' + (selectedTrack?.name ?? 'track'));
      }
    } catch (error) {
      setRecording(false);
      setStatus('recording error: ' + String(error));
    }
  };
  const newEmptyProject = async () => {
    try {
      const summary = await invoke<ProjectSummary>('new_empty_project');
      setProject(summary);
      setSelectedTrackId(summary.tracks[0]?.id ?? null);
      setHistory({ can_undo: false, can_redo: false });
      setStatus('new empty four-track project');
    } catch (error) {
      setStatus('new project error: ' + String(error));
    }
  };

  const duplicatePattern = async () => {
    if (selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('duplicate_pattern', { trackId: selectedTrackId });
      setProject(summary);
      refreshSelectedTrack();
      refreshHistory();
      setStatus('variation duplicated with independent event identities');
    } catch (error) {
      setStatus('variation error: ' + String(error));
    }
  };

  const choosePattern = async (patternId: number) => {
    if (selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('set_active_pattern', {
        trackId: selectedTrackId,
        patternId,
      });
      setProject(summary);
      refreshSelectedTrack();
      refreshHistory();
      setStatus('active pattern changed');
    } catch (error) {
      setStatus('pattern error: ' + String(error));
    }
  };

  const launchScene = async (sceneId: number) => {
    try {
      const summary = await invoke<ProjectSummary>('launch_scene', {
        sceneId,
        quantization: launchQuantization,
        customNumerator: customLaunchNumerator,
        customDenominator: customLaunchDenominator,
      });
      setProject(summary);
      refreshSelectedTrack();
      refreshHistory();
      setStatus(playing ? 'scene queued: ' + launchQuantization : 'scene launched');
    } catch (error) {
      setStatus('scene error: ' + String(error));
    }
  };

  const captureScene = async () => {
    try {
      const summary = await invoke<ProjectSummary>('capture_scene', {
        name: sceneName,
        evolutionPolicy: sceneEvolutionPolicy,
      });
      setProject(summary);
      setSceneName('');
      refreshHistory();
      setStatus('scene captured from active patterns');
    } catch (error) {
      setStatus('scene capture error: ' + String(error));
    }
  };

  const changeTempo = async (tempoBpm: number) => {
    if (!project) return;
    try {
      await invoke('set_tempo', { tempoBpm });
      setProject({ ...project, tempo_bpm: tempoBpm });
      refreshHistory();
      setStatus('tempo updated');
    } catch (error) {
      setStatus(`tempo error: ${String(error)}`);
    }
  };

  const setProjectSeed = async (seed: string) => {
    try {
      const summary = await invoke<ProjectSummary>('set_project_seed', { seed });
      setProject(summary);
      refreshHistory();
      setStatus(`project seed set to ${summary.root_seed}`);
    } catch (error) {
      setStatus(`seed error: ${String(error)}`);
    }
  };

  const rerollProjectSeed = async () => {
    try {
      const summary = await invoke<ProjectSummary>('reroll_project_seed');
      setProject(summary);
      refreshHistory();
      setStatus(`project seed rerolled to ${summary.root_seed}`);
    } catch (error) {
      setStatus(`seed reroll error: ${String(error)}`);
    }
  };

  const commitTransform = async (
    command: string,
    args: Record<string, unknown>,
    message: string,
  ) => {
    try {
      const summary = await invoke<ProjectSummary>(command, args);
      setProject(summary);
      refreshHistory();
      setStatus(message);
    } catch (error) {
      setStatus('transform error: ' + String(error));
    }
  };

  const checkPulseScript = async () => {
    if (selectedTrackId === null) return;
    try {
      const compilation = await invoke<PulseScriptCompilation>('compile_pulse_script', {
        request: { trackId: selectedTrackId, source: pulseScriptSource },
      });
      setPulseScriptCompilation(compilation);
      setPulseScriptError('');
      setStatus(`PulseScript checked: ${compilation.node_count} graph nodes`);
    } catch (error) {
      setPulseScriptCompilation(null);
      setPulseScriptError(String(error));
      setStatus('PulseScript compile error');
    }
  };

  const applyPulseScript = async () => {
    if (selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('apply_pulse_script', {
        request: { trackId: selectedTrackId, source: pulseScriptSource },
      });
      setProject(summary);
      setPulseScriptError('');
      refreshHistory();
      setStatus('PulseScript replaced the selected pattern graph');
    } catch (error) {
      setPulseScriptCompilation(null);
      setPulseScriptError(String(error));
      setStatus('PulseScript apply error');
    }
  };
  const applyHarmonyLane = async (request: HarmonyLaneRequest) => {
    try {
      const voice = request.voice_leading;
      const summary = await invoke<ProjectSummary>('upsert_harmony_lane', {
        request: {
          laneId: request.lane_id,
          name: request.name,
          trackId: request.track_id,
          patternId: request.pattern_id,
          initialChord: request.initial_chord,
          chords: request.chords.map(chord => ({
            id: chord.id,
            symbol: chord.symbol,
            rootPitchClass: chord.root_pitch_class,
            pitchClassMask: chord.pitch_class_mask,
            bassPitchClass: chord.bass_pitch_class,
            tensionMilli: chord.tension_milli,
          })),
          transitions: request.transitions.map(transition => ({
            from: transition.from,
            to: transition.to,
            weight: transition.weight,
            minimumTensionMilli: transition.minimum_tension_milli,
            maximumTensionMilli: transition.maximum_tension_milli,
          })),
          stepsPerCycle: request.steps_per_cycle,
          tensionCurve: request.tension_curve,
          feedbackSourceTrackId: request.feedback_source_track_id,
          feedbackInfluenceMilli: request.feedback_influence_milli,
          recentHistoryCapacity: request.recent_history_capacity,
          recentHistoryPenalty: request.recent_history_penalty,
          seedOffset: request.seed_offset,
          velocity: request.velocity,
          channel: request.channel,
          gateMilli: request.gate_milli,
          lockToProjectKey: request.lock_to_project_key,
          voiceLeading: {
            voiceCount: voice.voice_count,
            lowestNote: voice.lowest_note,
            highestNote: voice.highest_note,
            minimumSpacing: voice.minimum_spacing,
            maximumSpacing: voice.maximum_spacing,
            maximumVoiceLeap: voice.maximum_voice_leap,
            movementWeight: voice.movement_weight,
            leapPenalty: voice.leap_penalty,
            commonToneReward: voice.common_tone_reward,
            parallelMotionPenalty: voice.parallel_motion_penalty,
            rootDoublingReward: voice.root_doubling_reward,
            bassMovementWeight: voice.bass_movement_weight,
            pinnedVoices: voice.pinned_voices,
          },
          enabled: request.enabled,
        },
      });
      setProject(summary);
      setHarmonyPreview(null);
      setHarmonyError('');
      refreshHistory();
      setStatus('harmony graph and voice-leading model updated');
    } catch (error) {
      setHarmonyError(String(error));
      setStatus('harmony configuration error');
    }
  };

  const previewHarmony = async () => {
    if (!selectedHarmonyLane) return;
    try {
      const preview = await invoke<HarmonyCycle>('preview_harmony_cycle', {
        laneId: selectedHarmonyLane.id,
        cycle: previewCycle,
      });
      setHarmonyPreview(preview);
      setHarmonyError('');
      setStatus('harmony cycle ' + previewCycle + ' resolved with candidate diagnostics');
    } catch (error) {
      setHarmonyPreview(null);
      setHarmonyError(String(error));
      setStatus('harmony preview error');
    }
  };

  const freezeHarmony = async () => {
    if (!selectedHarmonyLane) return;
    try {
      const summary = await invoke<ProjectSummary>('freeze_harmony_cycle', {
        laneId: selectedHarmonyLane.id,
        cycle: previewCycle,
      });
      setProject(summary);
      setHarmonyPreview(null);
      setHarmonyError('');
      refreshHistory();
      refreshSelectedTrack();
      setStatus('harmony cycle frozen to editable notes; live lane disabled');
    } catch (error) {
      setHarmonyError(String(error));
      setStatus('harmony freeze error');
    }
  };

  const applyTensionSettings = async (settings: TensionSettings) => {
    try {
      const summary = await invoke<ProjectSummary>('set_tension_settings', {
        request: {
          enabled: settings.enabled,
          harmonyRoot: settings.harmony_root,
          harmonyPitchClassMask: settings.harmony_pitch_class_mask,
          densityReference: settings.density_reference,
          phraseCycles: settings.phrase_cycles,
          densityWeight: settings.density_weight,
          syncopationWeight: settings.syncopation_weight,
          averageVelocityWeight: settings.average_velocity_weight,
          registerWeight: settings.register_weight,
          dissonanceWeight: settings.dissonance_weight,
          chromaticAlterationWeight: settings.chromatic_alteration_weight,
          intervalSizeWeight: settings.interval_size_weight,
          eventRateAccelerationWeight: settings.event_rate_acceleration_weight,
          phraseInstabilityWeight: settings.phrase_instability_weight,
          controllerIntensityWeight: settings.controller_intensity_weight,
        },
      });
      setProject(summary);
      setTensionReport(null);
      setTensionError('');
      refreshHistory();
      setStatus('transparent tension settings updated');
    } catch (error) {
      setTensionError(String(error));
      setStatus('tension settings error');
    }
  };

  const analyzeTension = async () => {
    if (selectedTrackId === null) return;
    try {
      const report = await invoke<TensionReport>('analyze_tension', {
        trackId: selectedTrackId,
        cycle: previewCycle,
      });
      setTensionReport(report);
      setTensionError('');
      setStatus(`cycle ${previewCycle} tension: ${(report.score_milli / 10).toFixed(1)}%`);
    } catch (error) {
      setTensionReport(null);
      setTensionError(String(error));
      setStatus('tension analysis error');
    }
  };
  const addTransform = async () => {
    if (selectedTrackId === null) return;
    await commitTransform('add_pattern_transform', {
      trackId: selectedTrackId,
      kind: newTransformKind,
    }, 'transform appended / graph order is active');
  };

  const saveReusableGraph = async () => {
    if (selectedTrackId === null) return;
    await commitTransform('save_reusable_transform_graph', {
      trackId: selectedTrackId,
      name: reusableName,
    }, 'reusable graph saved / available to every track');
  };

  const updateReusableGraph = async () => {
    if (selectedTrackId === null || selectedReusableId === null) return;
    await commitTransform('update_reusable_transform_graph', {
      trackId: selectedTrackId,
      reusableGraphId: selectedReusableId,
    }, 'reusable definition updated / every caller refreshed');
  };

  const appendReusableGraph = async () => {
    if (selectedTrackId === null || selectedReusableId === null) return;
    await commitTransform('append_reusable_transform', {
      trackId: selectedTrackId,
      reusableGraphId: selectedReusableId,
    }, 'reusable graph call appended');
  };

  const configureTransform = async (
    node: PatternTransform,
    patch: Partial<Pick<
      PatternTransform,
      'enabled' | 'input_mode' | 'input_node_ids' | 'amount' | 'secondary' | 'denominator'
      | 'condition_kind' | 'condition_amount' | 'condition_offset'
      | 'parameter_mode' | 'parameter_values' | 'parameter_weights' | 'parameter_minimum' | 'parameter_maximum'
      | 'parameter_cycles' | 'parameter_looped' | 'parameter_seed_offset' | 'parameter_phase'
      | 'secondary_parameter_mode' | 'secondary_parameter_values' | 'secondary_parameter_weights'
      | 'secondary_parameter_minimum' | 'secondary_parameter_maximum'
      | 'secondary_parameter_cycles' | 'secondary_parameter_looped'
      | 'secondary_parameter_seed_offset' | 'secondary_parameter_phase'
    >>,
  ) => {
    await commitTransform('configure_pattern_transform', {
      configuration: {
        nodeId: node.id,
        enabled: patch.enabled ?? node.enabled,
        inputMode: patch.input_mode ?? node.input_mode,
        inputNodeIds: patch.input_node_ids ?? node.input_node_ids,
        amount: patch.amount ?? node.amount,
        secondary: patch.secondary ?? node.secondary,
        denominator: patch.denominator ?? node.denominator,
        conditionKind: patch.condition_kind ?? node.condition_kind,
        conditionAmount: patch.condition_amount ?? node.condition_amount,
        conditionOffset: patch.condition_offset ?? node.condition_offset,
        parameterMode: patch.parameter_mode ?? node.parameter_mode,
        parameterValues: patch.parameter_values ?? node.parameter_values,
        parameterWeights: patch.parameter_weights ?? node.parameter_weights,
        parameterMinimum: patch.parameter_minimum ?? node.parameter_minimum,
        parameterMaximum: patch.parameter_maximum ?? node.parameter_maximum,
        parameterCycles: patch.parameter_cycles ?? node.parameter_cycles,
        parameterLooped: patch.parameter_looped ?? node.parameter_looped,
        parameterSeedOffset: patch.parameter_seed_offset ?? node.parameter_seed_offset,
        parameterPhase: patch.parameter_phase ?? node.parameter_phase,
        secondaryParameterMode: patch.secondary_parameter_mode ?? node.secondary_parameter_mode,
        secondaryParameterValues: patch.secondary_parameter_values ?? node.secondary_parameter_values,
        secondaryParameterWeights:
          patch.secondary_parameter_weights ?? node.secondary_parameter_weights,
        secondaryParameterMinimum:
          patch.secondary_parameter_minimum ?? node.secondary_parameter_minimum,
        secondaryParameterMaximum:
          patch.secondary_parameter_maximum ?? node.secondary_parameter_maximum,
        secondaryParameterCycles: patch.secondary_parameter_cycles ?? node.secondary_parameter_cycles,
        secondaryParameterLooped: patch.secondary_parameter_looped ?? node.secondary_parameter_looped,
        secondaryParameterSeedOffset:
          patch.secondary_parameter_seed_offset ?? node.secondary_parameter_seed_offset,
        secondaryParameterPhase: patch.secondary_parameter_phase ?? node.secondary_parameter_phase,
      },
    }, 'transform updated / preview refreshed');
  };

  const moveTransform = async (nodeId: number, direction: -1 | 1) => {
    await commitTransform('move_pattern_transform', {
      nodeId,
      direction,
    }, 'transform order changed');
  };

  const removeTransform = async (nodeId: number) => {
    await commitTransform('remove_pattern_transform', { nodeId }, 'transform removed');
  };

  const freezeTransforms = async () => {
    if (selectedTrackId === null) return;
    await commitTransform('freeze_pattern_transforms', {
      trackId: selectedTrackId,
      cycle: previewCycle,
    }, 'transformed preview cycle ' + previewCycle + ' frozen to editable notes');
  };

  const applyGenerator = async () => {
    if (selectedTrackId === null) return;
    try {
      const summary = await invoke<ProjectSummary>('upsert_euclidean_lane', {
        trackId: selectedTrackId,
        ...generator,
      });
      setProject(summary);
      refreshHistory();
      setStatus('deterministic Euclidean lane committed');
    } catch (error) {
      setStatus('generator error: ' + String(error));
    }
  };

  const moveProbabilityMacro = async (probability_milli: number) => {
    if (!selectedLane) return;
    setGenerator(current => ({ ...current, probability_milli }));
    try {
      const summary = await invoke<ProjectSummary>('set_lane_probability', {
        laneId: selectedLane.id,
        probabilityMilli: probability_milli,
      });
      setProject(summary);
      refreshHistory();
      setStatus('probability macro ' + (probability_milli / 10).toFixed(1) + '%');
    } catch (error) {
      setStatus('macro error: ' + String(error));
    }
  };

  const freezeGenerator = async () => {
    if (!selectedLane) return;
    try {
      const summary = await invoke<ProjectSummary>('freeze_procedural_lane', {
        laneId: selectedLane.id,
      });
      setProject(summary);
      refreshSelectedTrack();
      refreshHistory();
      setStatus('procedural output frozen to editable notes');
    } catch (error) {
      setStatus('freeze error: ' + String(error));
    }
  };

  const applyEvolution = async () => {
    if (!selectedLane) return;
    try {
      const summary = await invoke<ProjectSummary>('upsert_density_evolution', {
        update: {
          lane_id: selectedLane.id,
          ...evolutionConfig,
        },
      });
      setProject(summary);
      refreshHistory();
      setStatus('stateful density evolution committed');
    } catch (error) {
      setStatus('evolution error: ' + String(error));
    }
  };

  const applyWeightedUrnEvolution = async () => {
    if (!selectedLane) return;
    const values = weightedUrnConfig.values.split(',').map(value => Number(value.trim()));
    const weights = weightedUrnConfig.weights.split(',').map(value => Number(value.trim()));
    try {
      const summary = await invoke<ProjectSummary>('upsert_weighted_urn_evolution', {
        update: {
          lane_id: selectedLane.id,
          values,
          weights,
          fatigue_milli: weightedUrnConfig.fatigue_milli,
          recovery_milli: weightedUrnConfig.recovery_milli,
          seed_offset: weightedUrnConfig.seed_offset,
          history_capacity: weightedUrnConfig.history_capacity,
        },
      });
      setProject(summary);
      refreshHistory();
      setStatus('weighted density urn committed with fatigue and recovery');
    } catch (error) {
      setStatus('weighted urn error: ' + String(error));
    }
  };

  const applyTrajectoryEvolution = async () => {
    if (!selectedLane) return;
    try {
      const summary = await invoke<ProjectSummary>('upsert_trajectory_evolution', {
        update: {
          lane_id: selectedLane.id,
          ...trajectoryConfig,
        },
      });
      setProject(summary);
      refreshHistory();
      setStatus('directed evolution trajectory committed');
    } catch (error) {
      setStatus('trajectory evolution error: ' + String(error));
    }
  };
  const toggleEvolution = async (enabled: boolean) => {
    if (!selectedEvolution) return;
    try {
      const summary = await invoke<ProjectSummary>('set_evolution_enabled', {
        evolutionLaneId: selectedEvolution.id,
        enabled,
      });
      setProject(summary);
      refreshHistory();
      setStatus(enabled ? 'evolution resumed with preserved phase' : 'evolution paused');
    } catch (error) {
      setStatus('evolution toggle error: ' + String(error));
    }
  };

  const resetEvolution = async () => {
    if (!selectedEvolution) return;
    try {
      const summary = await invoke<ProjectSummary>('reset_evolution_phase', {
        evolutionLaneId: selectedEvolution.id,
        cycle: previewCycle,
      });
      setProject(summary);
      refreshHistory();
      setStatus('evolution state reset at cycle ' + previewCycle);
    } catch (error) {
      setStatus('evolution reset error: ' + String(error));
    }
  };
  const togglePerformanceReplay = async (enabled: boolean) => {
    try {
      const summary = await invoke<ProjectSummary>('set_performance_replay', { enabled });
      setProject(summary);
      refreshHistory();
      setStatus(enabled ? 'captured take armed for deterministic replay' : 'performance capture mode');
    } catch (error) {
      setStatus('take replay error: ' + String(error));
    }
  };

  const clearPerformance = async () => {
    try {
      const summary = await invoke<ProjectSummary>('clear_performance');
      setProject(summary);
      refreshHistory();
      setStatus('performance take cleared / next Start captures a new origin');
    } catch (error) {
      setStatus('clear take error: ' + String(error));
    }
  };
  const freezePerformance = async () => {
    try {
      const summary = await invoke<ProjectSummary>('freeze_performance_take', { bars: takeBars });
      setProject(summary);
      refreshSelectedTrack();
      refreshHistory();
      setStatus('performance take frozen to editable timeline patterns');
    } catch (error) {
      setStatus('freeze take error: ' + String(error));
    }
  };

  const performanceEventPayload = (draft: PerformanceEventDraft) => ({
    timeNumerator: draft.time.numerator,
    timeDenominator: draft.time.denominator,
    actionKind: draft.action_kind,
    targetId: draft.target_id,
    probabilityMilli: draft.probability_milli,
    muted: draft.muted,
    quantizationKind: draft.quantization_kind,
    quantizationBars: draft.quantization_bars,
    customNumerator: draft.custom_quantization?.numerator ?? null,
    customDenominator: draft.custom_quantization?.denominator ?? null,
  });

  const createPerformanceEvent = async (draft: PerformanceEventDraft) => {
    try {
      const summary = await invoke<ProjectSummary>('create_performance_event', performanceEventPayload(draft));
      setProject(summary);
      refreshHistory();
      setStatus('performance automation event created');
    } catch (error) {
      setStatus('performance create error: ' + String(error));
    }
  };

  const updatePerformanceEvent = async (index: number, draft: PerformanceEventDraft) => {
    try {
      const summary = await invoke<ProjectSummary>('update_performance_event', {
        index,
        ...performanceEventPayload(draft),
      });
      setProject(summary);
      refreshHistory();
      setStatus('performance automation event updated');
    } catch (error) {
      setStatus('performance update error: ' + String(error));
    }
  };

  const deletePerformanceEvent = async (index: number) => {
    try {
      const summary = await invoke<ProjectSummary>('delete_performance_event', { index });
      setProject(summary);
      refreshHistory();
      setStatus('performance automation event deleted');
    } catch (error) {
      setStatus('performance delete error: ' + String(error));
    }
  };
  const configureLink = async (settings: LinkConfiguration) => {
    if (!project) return;
    try {
      const summary = await invoke<ProjectSummary>('set_link_settings', {
        enabled: settings.enabled ?? project.link_enabled,
        startStopSync: settings.start_stop_sync ?? project.link_start_stop_sync,
        quantum: settings.quantum ?? project.link_quantum,
      });
      setProject(summary);
      refreshHistory();
      setStatus(summary.link_enabled
        ? 'Ableton Link enabled / waiting for peers'
        : 'Ableton Link disabled');
    } catch (error) {
      setStatus('Link settings error: ' + String(error));
    }
  };
  const toggleExternalClock = async (enabled: boolean) => {
    try {
      const summary = await invoke<ProjectSummary>('set_midi_clock_slave', {
        enabled,
        inputPort: inputId || project?.midi_clock_input || null,
      });
      setProject(summary);
      if (enabled) setLink(null);
      refreshHistory();
      setStatus(enabled
        ? 'external MIDI Clock armed / press Start, then start the master'
        : 'external MIDI Clock disabled');
    } catch (error) {
      setStatus('external clock configuration error: ' + String(error));
    }
  };
  const chooseClockDestination = async (destination: string) => {
    try {
      const summary = await invoke<ProjectSummary>('set_midi_clock_destination', {
        destination: destination || null,
      });
      setProject(summary);
      refreshHistory();
      setStatus(destination
        ? 'MIDI Clock routed to a dedicated output'
        : 'MIDI Clock routed to all active track outputs');
    } catch (error) {
      setStatus('clock route error: ' + String(error));
    }
  };
  const toggleMidiClock = async (enabled: boolean) => {
    if (!project) return;
    try {
      await invoke('set_send_midi_clock', { enabled });
      const summary = await invoke<ProjectSummary>('project_summary');
      setProject(summary);
      refreshHistory();
      setStatus(enabled ? 'MIDI clock enabled for Ableton sync' : 'MIDI clock disabled');
    } catch (error) {
      setStatus('clock error: ' + String(error));
    }
  };

  const transport = async () => {
    if (transportBusy) return;
    const transition = playing ? 'stopping' : 'starting';
    setTransportBusy(transition);
    setStatus(playing ? 'Stopping MIDI safely…' : 'Connecting MIDI outputs…');
    try {
      if (playing) {
        const report = await invoke<PlaybackReport>('stop_transport');
        const summary = await invoke<ProjectSummary>('project_summary');
        setProject(summary);
        setPlaying(false);
        setLastRouteStatuses(report.route_statuses);
        const clean = report.failures.length === 0
          && report.recovery_failures.length === 0
          && report.active_notes_remaining === 0;
        setStatus(clean
          ? `stopped safely / ${report.messages_sent} messages / ${report.route_recoveries} route recoveries / p99.9 ${report.timing_summary.p999_abs_micros} us`
          : 'stopped with MIDI recovery errors');
      } else {
        await invoke('start_transport');
        setPlaying(true);
        setStatus(project?.midi_clock_slave_enabled
          ? 'armed / waiting for external MIDI Start or Continue'
          : 'playing through native MIDI');
      }
    } catch (error) {
      setPlaying(false);
      const detail = String(error);
      setStatus(detail.includes('timed out')
        ? `MIDI ${transition} timed out; LIMINAL is still usable. Refresh MIDI or choose another output.`
        : `transport error: ${detail}`);
    } finally {
      setTransportBusy(null);
    }
  };

  const panicMidi = async () => {
    if (panicBusy) return;
    setPanicBusy(true);
    setStatus('Sending All Notes Off…');
    try {
      const report = await invoke<PanicReport>('panic_midi');
      const clean = report.failures.length === 0 && report.active_notes_remaining === 0;
      setStatus(clean
        ? `PANIC sent / ${report.routes_reached} routes / ${report.messages_sent} MIDI messages`
        : `PANIC incomplete / ${report.routes_reached} of ${report.routes_attempted} routes reached / ${report.active_notes_remaining} notes still tracked`);
    } catch (error) {
      setStatus(`PANIC error: ${String(error)}`);
    } finally {
      setPanicBusy(false);
    }
  };
  const saveProject = async () => {
    try {
      await invoke('save_project_file', { path: projectPath });
      setStatus(`saved project to ${projectPath}`);
    } catch (error) {
      setStatus(`save error: ${String(error)}`);
    }
  };

  const loadProject = async () => {
    try {
      const summary = await invoke<ProjectSummary>('load_project_file', { path: projectPath });
      setProject(summary);
      setInputId(summary.midi_clock_input ?? '');
      setSelectedTrackId(summary.tracks[0]?.id ?? null);
      setHistory({ can_undo: false, can_redo: false });
      setStatus(`loaded ${summary.name}`);
    } catch (error) {
      setStatus(`load error: ${String(error)}`);
    }
  };

  const importMidi = async () => {
    try {
      const result = await invoke<MidiImportResult>('import_midi_project', { path: importPath });
      setProject(result.project);
      setInputId('');
      setSelectedTrackId(result.project.tracks[0]?.id ?? null);
      setHistory({ can_undo: false, can_redo: false });
      setPreviewCycle(0);
      const recoveries = result.ignored_events + result.unmatched_note_offs
        + result.closed_dangling_notes + result.ignored_tempo_changes;
      setStatus(`imported ${result.imported_tracks} track(s) / ${result.imported_events} events / `
        + `${result.source_format.replace('_', ' ').toUpperCase()} ${result.source_ppqn} PPQN`
        + (recoveries > 0 ? ` / ${recoveries} recoveries or ignored records` : ''));
    } catch (error) {
      setStatus(`MIDI import error: ${String(error)}`);
    }
  };

  const exportMidi = async () => {
    try {
      await invoke('export_midi_file', { path: exportPath, bars: 16 });
      setStatus(`exported 16 bars to ${exportPath}`);
    } catch (error) {
      setStatus(`export error: ${String(error)}`);
    }
  };

  return <div className="app">
    <AppHeader
      project={project}
      playing={playing}
      transportBusy={transportBusy}
      panicBusy={panicBusy}
      history={history}
      status={status}
      onTransport={() => void transport()}
      onPanic={() => void panicMidi()}
      onNew={() => void newEmptyProject()}
      onHistory={action => void applyHistory(action)}
      onTempo={tempo => void changeTempo(tempo)}
      onSeed={seed => void setProjectSeed(seed)}
      onRerollSeed={() => void rerollProjectSeed()}
      onMidiClock={enabled => void toggleMidiClock(enabled)}
      onGuide={() => setInspectorTool('guide')}
    />
    <aside>
      <h2>{project?.name?.toUpperCase() ?? 'TRACKS'}</h2>
      {project?.tracks.map((track, index) =>
        <button
          key={track.id}
          className={`track ${track.id === selectedTrackId ? 'active' : ''}`}
          onClick={() => setSelectedTrackId(track.id)}
        >
          {String(index + 1).padStart(2, '0')} {track.name.toUpperCase()}
          <small>{track.destination.startsWith('output:') ? 'NATIVE MIDI' : 'UNROUTED'}</small>
        </button>
      )}
      <SceneLauncher
        scenes={project?.scenes ?? []}
        activeScene={playbackLiveStatus?.active_scene ?? project?.active_scene ?? null}
        pending={playbackLiveStatus?.pending_scene ?? null}
        position={playbackLiveStatus?.position ?? null}
        launchQuantization={launchQuantization}
        customNumerator={customLaunchNumerator}
        customDenominator={customLaunchDenominator}
        sceneName={sceneName}
        evolutionPolicy={sceneEvolutionPolicy}
        onLaunch={launchScene}
        onLaunchQuantization={setLaunchQuantization}
        onCustomNumerator={setCustomLaunchNumerator}
        onCustomDenominator={setCustomLaunchDenominator}
        onSceneName={setSceneName}
        onEvolutionPolicy={setSceneEvolutionPolicy}
        onCapture={captureScene}
      />      <div className="routing">
        <h2>MIDI ROUTING</h2>
        <ManagedVirtualPort status={managedMidi} />
        <button className="utility" onClick={() => void refreshMidiEnvironment()}>REFRESH MIDI PORTS</button>
        <label>OUTPUT
          <select
            value={selectedTrack?.destination.startsWith('output:') ? selectedTrack.destination : ''}
            onChange={event => void chooseOutput(event.target.value)}
          >
            <option value="">Select output...</option>
            {outputs.map(port => <option key={port.id} value={port.id}>{port.name}</option>)}
          </select>
        </label>
        <button className="utility" onClick={() => void routeAllTracks()}>ROUTE ALL TRACKS HERE</button>
        <label>CHANNEL
          <select
            value={(selectedTrack?.channel_override ?? -1) + 1}
            onChange={event => void chooseChannel(Number(event.target.value))}
          >
            <option value={0}>Use event channels</option>
            {Array.from({ length: 16 }, (_, index) =>
              <option key={index + 1} value={index + 1}>{index + 1}</option>)}
          </select>
        </label>
        <label>CLOCK OUTPUT
          <select
            value={project?.midi_clock_destination ?? ''}
            disabled={playing}
            onChange={event => void chooseClockDestination(event.target.value)}
          >
            <option value="">All active track outputs</option>
            {outputs.map(port => <option key={port.id} value={port.id}>{port.name}</option>)}
          </select>
        </label>
        <RouteHealth routes={playbackLiveStatus?.routes ?? lastRouteStatuses} />
        <label>INPUT MONITOR
          <select disabled={inputBusy} value={inputId} onChange={event => void chooseInput(event.target.value)}>
            <option value="">Disabled</option>
            {inputs.map(port => <option key={port.id} value={port.id}>{port.name}</option>)}
          </select>
        </label>
        <InputHealth status={inputConnection} />
        <label className="external-clock-toggle">
          <input
            type="checkbox"
            checked={project?.midi_clock_slave_enabled ?? false}
            disabled={playing || !inputId}
            onChange={event => void toggleExternalClock(event.target.checked)}
          /> FOLLOW EXTERNAL MIDI CLOCK
        </label>
        {project?.midi_clock_slave_enabled && <p className={clock?.bridge_error
          ? 'clock-readout error'
          : clock?.synchronized ? 'clock-readout active' : 'clock-readout'}>
          {clock?.bridge_error ?? (clock?.synchronized
            ? (clock.running ? 'RUNNING' : 'STOPPED') + ' / '
              + (clock.tempo_bpm ?? 0).toFixed(2) + ' BPM / JITTER '
              + (clock.jitter_micros ?? 0) + ' us / ' + clock.ticks_received + ' TICKS'
            : (clock?.connected ? 'WAITING FOR CLOCK TICKS' : 'CLOCK INPUT DISCONNECTED'))}
        </p>}
        <button
          className={recording ? 'utility recording' : 'utility'}
          disabled={!inputId || selectedTrackId === null}
          onClick={() => void toggleRecording()}
        >{recording ? 'STOP RECORDING' : 'RECORD MIDI INPUT'}</button>
        <div className="controller-learn">
          <h3>CONTROLLER MAPPING</h3>
          <label>TARGET TYPE
            <select
              value={controllerTargetKind}
              onChange={event => setControllerTargetKind(event.target.value as typeof controllerTargetKind)}
            >
              <option value="probability">Probability macro</option>
              <option value="scene">Scene launch</option>
              <option value="track_mute">Track mute toggle</option>
            </select>
          </label>
          <label>TARGET
            <select
              value={controllerTargetId}
              onChange={event => setControllerTargetId(Number(event.target.value))}
            >
              {controllerTargetOptions.map(option =>
                <option key={option.id} value={option.id}>{option.label}</option>)}
            </select>
          </label>
          <label>NAME
            <input value={controllerMappingName} onChange={event => setControllerMappingName(event.target.value)}/>
          </label>
          {controllerTargetKind === 'probability' && <div className="controller-range">
            <label>MIN
              <input
                type="number"
                min="0"
                max="1000"
                value={controllerMinimum}
                onChange={event => setControllerMinimum(Number(event.target.value))}
              />
            </label>
            <label>MAX
              <input
                type="number"
                min="0"
                max="1000"
                value={controllerMaximum}
                onChange={event => setControllerMaximum(Number(event.target.value))}
              />
            </label>
          </div>}
          <div className="file-actions">
            <button
              className={controllerRuntime?.learn_armed ? 'utility recording' : 'utility'}
              disabled={!inputId || !controllerTargetId}
              onClick={() => void armControllerLearn()}
            >{controllerRuntime?.learn_armed ? 'MOVE CONTROL...' : 'ARM MIDI LEARN'}</button>
            <button
              className="utility"
              disabled={!controllerRuntime?.learn_armed}
              onClick={() => void cancelControllerLearn()}
            >CANCEL</button>
          </div>
          <p className={controllerRuntime?.last_error ? 'controller-readout error' : 'controller-readout'}>
            NATIVE INPUT {controllerRuntime?.messages_seen ?? 0} / ACTIONS {controllerRuntime?.actions_applied ?? 0}
            {' / '}TAP DROPS {controllerRuntime?.tap_dropped ?? 0}
            {controllerRuntime?.last_action ? ` / ${controllerRuntime.last_action}` : ''}
          </p>
          <div className="controller-mappings">
            {project?.controller_mappings.map(mapping => <div key={mapping.id} className="controller-mapping">
              <label>
                <input
                  type="checkbox"
                  checked={mapping.enabled}
                  onChange={event => void setControllerEnabled(mapping.id, event.target.checked)}
                /> {mapping.name}
              </label>
              <small>
                {mapping.source_kind.toUpperCase()} {mapping.source_number}
                {' / CH '}{mapping.source_channel === null ? 'OMNI' : mapping.source_channel + 1}
                {' → '}{mapping.target_kind.replace('_', ' ').toUpperCase()} {mapping.target_id}
                {mapping.mode === 'absolute' ? ` / ${mapping.minimum}..${mapping.maximum}` : ` / ${mapping.mode}`}
              </small>
              <div className="file-actions">
                <button
                  className="utility"
                  disabled={mapping.source_channel === null}
                  onClick={() => void makeControllerOmni(mapping.id)}
                >OMNI</button>
                <button className="utility danger" onClick={() => void removeControllerMapping(mapping.id)}>REMOVE</button>
              </div>
            </div>)}
          </div>
        </div>
        <p>In Live, enable Track for LIMINAL To Live and select it as each instrument track's MIDI input.</p>
      </div>
    </aside>
    <main>
      <div className="tabs" role="tablist" aria-label="Pattern editor">
        <button
          role="tab"
          aria-selected={editorMode === 'tracker'}
          className={editorMode === 'tracker' ? 'active' : ''}
          onClick={() => setEditorMode('tracker')}
        >TRACKER</button>
        <button
          role="tab"
          aria-selected={editorMode === 'grid'}
          className={editorMode === 'grid' ? 'active' : ''}
          onClick={() => setEditorMode('grid')}
        >GRID</button>
        <span>GRAPH + DIAGNOSTICS IN INSPECTOR</span>
      </div>
      <TuningPanel
        project={project}
        track={selectedTrack}
        disabled={playing || recording}
        onImport={importScalaTuning}
        onReset={resetScalaTuning}
        onConfigureOutput={configureTuningOutput}
        onPreview={previewTuning}
      />
      {editorMode === 'tracker'
        ? <TrackerEditor
            notes={notes}
        expressionEvents={expressionEvents}
        newExpressionKind={newExpressionKind}
        patterns={selectedTrack?.patterns ?? []}
        activePattern={selectedTrack?.active_pattern ?? 0}
        hasTransforms={Boolean(selectedTransformGraph?.nodes.length)}
        selectedExplanationId={selectedExplanationId}
        selectedExplanation={selectedExplanation ?? null}
        selectedExplanationIsRemoved={selectedExplanationIsRemoved}
        onNewExpressionKind={setNewExpressionKind}
        onCreateNote={createNote}
        onCreateExpression={createExpressionEvent}
        onDuplicatePattern={duplicatePattern}
        onChoosePattern={choosePattern}
        onUpdateNote={update}
        onDeleteEvent={deleteEvent}
        onSelectExplanation={id => {
          setSelectedExplanationIsRemoved(false);
          setSelectedExplanationId(id);
        }}
        onChangeExpressionKind={changeExpressionKind}
        onUpdateExpression={updateExpression}
          />
        : selectedPattern
          ? <StepGridEditor
              key={`${selectedTrackId}:${selectedPattern.id}`}
              notes={notes}
              patternLength={selectedPattern.length}
              disabled={Boolean(selectedTransformGraph?.nodes.length)}
              onAdd={createGridNote}
              onDelete={deleteEvent}
            />
          : <p>Select a track and pattern to edit its grid.</p>}
    </main>
    <section className="inspector">
      <ToolDock active={inspectorTool} onChange={setInspectorTool} />
      <div className="tool-dock-content">
      {inspectorTool === 'transform' && <div className="transform-workspace">
      <h2>PATTERN TRANSFORM GRAPH</h2>
      <PulseScriptPanel
        source={pulseScriptSource}
        compilation={pulseScriptCompilation}
        error={pulseScriptError}
        disabled={playing}
        canCompile={selectedTrackId !== null}
        onSource={source => {
          setPulseScriptSource(source);
          setPulseScriptCompilation(null);
          setPulseScriptError('');
        }}
        onCompile={() => void checkPulseScript()}
        onApply={() => void applyPulseScript()}
      />
      <div className="reusable-graphs">
        <label>NEW REUSABLE NAME
          <input
            value={reusableName}
            disabled={playing}
            onChange={event => setReusableName(event.target.value)}
          />
        </label>
        <button
          disabled={playing || selectedTrackId === null || !selectedTransformGraph?.nodes.length}
          onClick={() => void saveReusableGraph()}
        >SAVE CURRENT GRAPH</button>
        <label>REUSABLE DEFINITION
          <select
            value={selectedReusableId ?? ''}
            disabled={playing || !project?.reusable_transform_graphs.length}
            onChange={event => setSelectedReusableId(
              event.target.value ? Number(event.target.value) : null,
            )}
          >
            <option value="">Select reusable graph…</option>
            {project?.reusable_transform_graphs.map(graph => <option key={graph.id} value={graph.id}>
              {graph.name} / {graph.node_count} nodes
            </option>)}
          </select>
        </label>
        <button
          disabled={playing || selectedReusableId === null || selectedTrackId === null}
          onClick={() => void appendReusableGraph()}
        >APPEND CALL</button>
        <button
          disabled={playing || selectedReusableId === null || !selectedTransformGraph?.nodes.length}
          onClick={() => void updateReusableGraph()}
        >UPDATE FROM CURRENT</button>
      </div>
      <div className="transform-add">
        <select
          value={newTransformKind}
          disabled={playing || selectedTrackId === null}
          onChange={event => setNewTransformKind(event.target.value as PatternTransformKind)}
        >
          {transformCatalog.map(group => <optgroup key={group.label} label={group.label}>
            {group.entries.map(entry => <option key={entry.kind} value={entry.kind}>
              {entry.label}
            </option>)}
          </optgroup>)}
        </select>
        <button disabled={playing || selectedTrackId === null} onClick={() => void addTransform()}>
          APPEND NODE
        </button>
      </div>
      <div className="transform-preview-controls">
        <label>PREVIEW CYCLE
          <input
            type="number"
            min="0"
            value={previewCycle}
            onChange={event => setPreviewCycle(Math.max(0, Number(event.target.value)))}
          />
        </label>
        <button
          disabled={playing || !selectedTransformGraph?.nodes.length}
          onClick={() => void freezeTransforms()}
        >FREEZE THIS CYCLE</button>
      </div>
      </div>}
      {inspectorTool === 'relationships' && <RelationshipPanel
        tracks={project?.tracks ?? []}
        relationships={relationships.relationships}
        relationship={relationships.relationship}
        selectedId={relationships.selectedId}
        targetTrackId={selectedTrackId}
        diagnostics={relationships.diagnostics}
        previewBars={relationships.previewBars}
        error={relationships.error}
        disabled={playing || recording}
        onSelect={relationships.select}
        onApply={request => void relationships.apply(request)}
        onPreview={() => void relationships.preview()}
        onPreviewBars={relationships.setPreviewBars}
      />}
      {inspectorTool === 'rhythm' && <DrumRolePanel
        lanes={drumRoles.lanes}
        lane={drumRoles.lane}
        selectedLaneId={drumRoles.selectedLaneId}
        trackId={selectedTrackId}
        patternId={selectedTrack?.active_pattern ?? null}
        cycle={previewCycle}
        preview={drumRoles.preview}
        error={drumRoles.error}
        disabled={playing || recording}
        onSelectLane={drumRoles.selectLane}
        onApply={request => void drumRoles.apply(request)}
        onPreview={() => void drumRoles.resolvePreview()}
        onFreeze={() => void drumRoles.freeze()}
      />}
      {inspectorTool === 'harmony' && <HarmonyPanel
        lane={selectedHarmonyLane}
        tracks={project?.tracks ?? []}
        trackId={selectedTrackId}
        patternId={selectedTrack?.active_pattern ?? null}
        cycle={previewCycle}
        preview={harmonyPreview}
        error={harmonyError}
        disabled={playing || recording}
        onApply={request => void applyHarmonyLane(request)}
        onPreview={() => void previewHarmony()}
        onFreeze={() => void freezeHarmony()}
      />}
      {inspectorTool === 'motif' && <MotifPanel
        lane={motif.lane}
        trackId={selectedTrackId}
        patternId={selectedTrack?.active_pattern ?? null}
        cycle={previewCycle}
        preview={motif.preview}
        error={motif.error}
        disabled={playing || recording}
        onApply={request => void motif.apply(request)}
        onPreview={() => void motif.resolvePreview()}
        onFreeze={() => void motif.freeze()}
      />}
      {inspectorTool === 'harmony' && <TensionPanel
        settings={project?.tension ?? null}
        report={tensionReport}
        cycle={previewCycle}
        error={tensionError}
        disabled={playing}
        canAnalyze={selectedTrackId !== null}
        onApply={settings => void applyTensionSettings(settings)}
        onAnalyze={() => void analyzeTension()}
      />}
      {inspectorTool === 'transform' && removedExplanations.length > 0 && <div className="removed-events">
        <div className="removed-events-heading">
          <b>REMOVED THIS CYCLE</b>
          <span>{removedExplanations.length} FILTERED EVENT{removedExplanations.length === 1 ? '' : 'S'}</span>
        </div>
        <div className="removed-events-list">
          {removedExplanations.map(explanation => {
            const removal = explanation.steps.at(-1);
            return <button
              key={explanation.event_id + ':' + (removal?.node_id ?? 0)}
              className={selectedExplanationIsRemoved
                && explanation.event_id === selectedExplanationId ? 'selected' : ''}
              onClick={() => {
                setSelectedExplanationIsRemoved(true);
                setSelectedExplanationId(explanation.event_id);
              }}
            >
              <b>SOURCE {explanation.source_event_id}</b>
              <span>{removal?.kind.replaceAll('_', ' ').toUpperCase()} / NODE {removal?.node_id}</span>
              {removal?.resolved_parameter != null
                && <code>VALUE {removal?.resolved_parameter}</code>}
              {removal?.resolved_secondary_parameter != null
                && <code>SECONDARY {removal?.resolved_secondary_parameter}</code>}
            </button>;
          })}
        </div>
      </div>}
      {inspectorTool === 'transform' && <div className="transform-chain">
        {selectedTransformGraph?.nodes.length
          ? selectedTransformGraph.nodes.map((node, index) => {
            const trace = transformTraces.find(item => item.node_id === node.id);
            const earlierNodes = selectedTransformGraph.nodes.slice(0, index);
            const metadata = transformCatalogEntry(node.kind);
            const hasAmount = metadata.primaryLabel !== undefined;
            const secondaryLabel = metadata.secondaryLabel;
            const primaryPattern: ParameterPatternState = {
              mode: node.parameter_mode,
              values: node.parameter_values,
              weights: node.parameter_weights,
              minimum: node.parameter_minimum,
              maximum: node.parameter_maximum,
              cycles: node.parameter_cycles,
              looped: node.parameter_looped,
              seedOffset: node.parameter_seed_offset,
              phase: node.parameter_phase,
            };
            const secondaryPattern: ParameterPatternState = {
              mode: node.secondary_parameter_mode,
              values: node.secondary_parameter_values,
              weights: node.secondary_parameter_weights,
              minimum: node.secondary_parameter_minimum,
              maximum: node.secondary_parameter_maximum,
              cycles: node.secondary_parameter_cycles,
              looped: node.secondary_parameter_looped,
              seedOffset: node.secondary_parameter_seed_offset,
              phase: node.secondary_parameter_phase,
            };
            return <div
              className={node.enabled ? 'transform-node' : 'transform-node disabled'}
              key={node.id}
            >
              <span className="transform-order">{index + 1}</span>
              <label className="transform-enabled">
                <input
                  type="checkbox"
                  checked={node.enabled}
                  disabled={playing}
                  onChange={event => void configureTransform(node, { enabled: event.target.checked })}
                />
                {node.kind.replaceAll('_', ' ').toUpperCase()}
              </label>
              <div className="transform-input">
                <label>INPUT
                  <select
                    aria-label={node.kind + ' input mode'}
                    value={node.input_mode}
                    disabled={playing}
                    onChange={event => {
                      const input_mode = event.target.value as PatternTransform['input_mode'];
                      const input_node_ids = input_mode === 'node'
                        ? earlierNodes.slice(-1).map(input => input.id)
                        : input_mode === 'merge'
                          ? earlierNodes.slice(-2).map(input => input.id)
                          : [];
                      void configureTransform(node, { input_mode, input_node_ids });
                    }}
                  >
                    <option value="previous">Previous result</option>
                    <option value="source">Authored source</option>
                    <option value="node" disabled={!earlierNodes.length}>Earlier node</option>
                    <option value="merge" disabled={earlierNodes.length < 2}>Merge branches</option>
                  </select>
                </label>
                {node.input_mode === 'node' && <label>NODE
                  <select
                    aria-label={node.kind + ' input node'}
                    value={node.input_node_ids[0] ?? ''}
                    disabled={playing}
                    onChange={event => void configureTransform(node, {
                      input_node_ids: [Number(event.target.value)],
                    })}
                  >
                    {earlierNodes.map(input => <option key={input.id} value={input.id}>
                      {input.id} / {input.kind.replaceAll('_', ' ')}
                    </option>)}
                  </select>
                </label>}
                {node.input_mode === 'merge' && <label>BRANCHES (2–8)
                  <select
                    multiple
                    aria-label={node.kind + ' merge inputs'}
                    value={node.input_node_ids.map(String)}
                    disabled={playing}
                    onChange={event => void configureTransform(node, {
                      input_node_ids: Array.from(
                        event.currentTarget.selectedOptions,
                        option => Number(option.value),
                      ),
                    })}
                  >
                    {earlierNodes.map(input => <option key={input.id} value={input.id}>
                      {input.id} / {input.kind.replaceAll('_', ' ')}
                    </option>)}
                  </select>
                </label>}
              </div>
              {hasAmount && <label className="transform-parameter">{metadata.primaryLabel}
                <input
                  aria-label={node.kind + ' amount'}
                  type="number"
                  value={node.amount}
                  disabled={playing}
                  onChange={event => void configureTransform(node, {
                    amount: Number(event.target.value),
                  })}
                />
              </label>}
              {node.kind === 'rotate' && <label className="transform-parameter">DENOM
                <input
                  aria-label="Rotate denominator"
                  type="number"
                  min="1"
                  value={node.denominator}
                  disabled={playing}
                  onChange={event => void configureTransform(node, {
                    denominator: Number(event.target.value),
                  })}
                />
              </label>}
              {secondaryLabel && <label className="transform-parameter">{secondaryLabel}
                <input
                  aria-label={node.kind + ' secondary parameter'}
                  type="number"
                  min="0"
                  value={node.secondary}
                  disabled={playing}
                  onChange={event => void configureTransform(node, {
                    secondary: Number(event.target.value),
                  })}
                />
              </label>}
              <div className="transform-condition">
                <select
                  aria-label={node.kind + ' cycle condition'}
                  value={node.condition_kind}
                  disabled={playing}
                  onChange={event => void configureTransform(node, {
                    condition_kind: event.target.value as PatternTransform['condition_kind'],
                    condition_amount: event.target.value === 'always' ? 1 : node.condition_amount,
                    condition_offset: 0,
                  })}
                >
                  <option value="always">Every cycle</option>
                  <option value="every">Cycle modulo</option>
                  <option value="probability">Seeded condition</option>
                </select>
                {node.condition_kind !== 'always' && <input
                  aria-label={node.kind + ' condition amount'}
                  type="number"
                  min={node.condition_kind === 'every' ? 1 : 0}
                  max={node.condition_kind === 'probability' ? 1000 : undefined}
                  value={node.condition_amount}
                  disabled={playing}
                  onChange={event => void configureTransform(node, {
                    condition_amount: Number(event.target.value),
                  })}
                />}
                {node.condition_kind === 'every' && <input
                  aria-label={node.kind + ' cycle offset'}
                  type="number"
                  min="0"
                  max={Math.max(0, node.condition_amount - 1)}
                  value={node.condition_offset}
                  disabled={playing}
                  onChange={event => void configureTransform(node, {
                    condition_offset: Number(event.target.value),
                  })}
                />}
              </div>
              {hasAmount && <ParameterPatternEditor
                label="AMOUNT PATTERN"
                ariaPrefix={node.kind + ' parameter'}
                baseValue={node.amount}
                seedFallback={node.seed_offset || node.id}
                pattern={primaryPattern}
                disabled={playing}
                onChange={pattern => void configureTransform(node, {
                  parameter_mode: pattern.mode,
                  parameter_values: pattern.values,
                  parameter_weights: pattern.weights,
                  parameter_minimum: pattern.minimum,
                  parameter_maximum: pattern.maximum,
                  parameter_cycles: pattern.cycles,
                  parameter_looped: pattern.looped,
                  parameter_seed_offset: pattern.seedOffset,
                  parameter_phase: pattern.phase,
                })}
              />}
              {secondaryLabel && <ParameterPatternEditor
                label={secondaryLabel + ' PATTERN'}
                ariaPrefix={node.kind + ' secondary parameter'}
                baseValue={node.secondary}
                seedFallback={node.id + 0x5ec0}
                pattern={secondaryPattern}
                disabled={playing}
                onChange={pattern => void configureTransform(node, {
                  secondary_parameter_mode: pattern.mode,
                  secondary_parameter_values: pattern.values,
                  secondary_parameter_weights: pattern.weights,
                  secondary_parameter_minimum: pattern.minimum,
                  secondary_parameter_maximum: pattern.maximum,
                  secondary_parameter_cycles: pattern.cycles,
                  secondary_parameter_looped: pattern.looped,
                  secondary_parameter_seed_offset: pattern.seedOffset,
                  secondary_parameter_phase: pattern.phase,
                })}
              />}
              <div className={trace?.condition_matched ? 'transform-trace applied' : 'transform-trace'}>
                {trace
                  ? (trace.condition_matched ? 'APPLIED' : 'BYPASSED') + ' / '
                    + trace.before_count + ' → ' + trace.after_count + ' EVENTS / '
                    + trace.changed_events + ' CHANGED'
                    + (trace.resolved_parameter === null
                      ? ''
                      : ' / VALUE ' + trace.resolved_parameter)
                    + (trace.resolved_secondary_parameter === null
                      ? ''
                      : ' / SECONDARY ' + trace.resolved_secondary_parameter)
                  : 'PREVIEW PENDING'}
              </div>
              <div className="transform-actions">
                <button disabled={playing || index === 0} onClick={() => void moveTransform(node.id, -1)}>UP</button>
                <button
                  disabled={playing || index === selectedTransformGraph.nodes.length - 1}
                  onClick={() => void moveTransform(node.id, 1)}
                >DOWN</button>
                <button disabled={playing} onClick={() => void removeTransform(node.id)}>REMOVE</button>
              </div>
            </div>;
          })
          : <p>No transform nodes. Nodes evaluate from top to bottom.</p>}
      </div>}
      {inspectorTool === 'transform' && <p>Preview and diagnostics evaluate the selected cycle in Rust. Conditions and seeded decisions are stored with the graph.</p>}
      {inspectorTool === 'rhythm' && <GeneratorPanel
        draft={generator}
        selectedLane={selectedLane}
        playing={playing}
        onDraft={setGenerator}
        onApply={() => void applyGenerator()}
        onFreeze={() => void freezeGenerator()}
        onProbability={probability => void moveProbabilityMacro(probability)}
      />}
      {inspectorTool === 'evolve' && <EvolutionPanel
        draft={evolutionConfig}
        urnDraft={weightedUrnConfig}
        trajectoryDraft={trajectoryConfig}
        generatorSteps={generator.steps}
        selectedLane={selectedLane}
        selectedEvolution={selectedEvolution}
        state={evolutionState}
        previewCycle={previewCycle}
        playing={playing}
        onDraft={setEvolutionConfig}
        onUrnDraft={setWeightedUrnConfig}
        onTrajectoryDraft={setTrajectoryConfig}
        onPreviewCycle={setPreviewCycle}
        onApply={() => void applyEvolution()}
        onApplyUrn={() => void applyWeightedUrnEvolution()}
        onApplyTrajectory={() => void applyTrajectoryEvolution()}
        onToggle={enabled => void toggleEvolution(enabled)}
        onReset={() => void resetEvolution()}
      />}
      {inspectorTool === 'perform' && <PerformanceTakePanel
        project={project}
        playing={playing}
        takeBars={takeBars}
        onTakeBars={setTakeBars}
        onReplay={enabled => void togglePerformanceReplay(enabled)}
        onFreeze={() => void freezePerformance()}
        onClear={() => void clearPerformance()}
        onCreate={draft => void createPerformanceEvent(draft)}
        onUpdate={(index, draft) => void updatePerformanceEvent(index, draft)}
        onDelete={index => void deletePerformanceEvent(index)}
      />}
      {inspectorTool === 'perform' && <LinkPanel
        project={project}
        playing={playing}
        status={link}
        onConfigure={configuration => void configureLink(configuration)}
      />}
      {inspectorTool === 'project' && <ProjectFilesPanel
        projectPath={projectPath}
        importPath={importPath}
        exportPath={exportPath}
        playing={playing}
        recording={recording}
        onProjectPath={setProjectPath}
        onImportPath={setImportPath}
        onExportPath={setExportPath}
        onSave={() => void saveProject()}
        onLoad={() => void loadProject()}
        onImport={() => void importMidi()}
        onExport={() => void exportMidi()}
      />}
      {inspectorTool === 'guide' && <GuidePanel />}
      </div>
    </section>
    <footer>
      TRACK {selectedTrack?.name?.toUpperCase() ?? 'NONE'}
      <span>MIDI IN {midiActivity} / DROPPED {droppedInput} / {project?.midi_clock_slave_enabled
        ? (clock?.running ? 'EXT CLOCK RUNNING' : 'EXT CLOCK ARMED')
        : recording ? 'RECORDING' : 'SAFE STOP ARMED'}</span>
    </footer>
  </div>;
}
