import './scenes.css';
import type { RouteStatus, SceneEvolutionPolicy } from '../desktop/contracts';

type MusicalTime = { numerator: number; denominator: number };
type SceneSummary = {
  id: number;
  name: string;
  evolution_policy: SceneEvolutionPolicy;
};
type PendingScene = {
  scene_id: number;
  target: MusicalTime;
  quantization: unknown;
  evolution_policy: 'Preserve' | 'Reset';
};
export type PlaybackLiveStatus = {
  position: MusicalTime;
  active_scene: number | null;
  pending_scene: PendingScene | null;
  routes: RouteStatus[];
};

type Props = {
  scenes: SceneSummary[];
  activeScene: number | null;
  pending: PendingScene | null;
  position: MusicalTime | null;
  launchQuantization: string;
  customNumerator: number;
  customDenominator: number;
  sceneName: string;
  evolutionPolicy: SceneEvolutionPolicy;
  onLaunch: (sceneId: number) => void | Promise<void>;
  onLaunchQuantization: (value: string) => void;
  onCustomNumerator: (value: number) => void;
  onCustomDenominator: (value: number) => void;
  onSceneName: (value: string) => void;
  onEvolutionPolicy: (value: SceneEvolutionPolicy) => void;
  onCapture: () => void | Promise<void>;
};

const formatTime = (time: MusicalTime | null) => time
  ? `${time.numerator}/${time.denominator}`
  : '-';

const formatQuantization = (quantization: unknown) => {
  if (quantization === 'CommonPatternBoundary') return 'COMMON PATTERN BOUNDARY';
  if (quantization === 'Step') return 'STEP';
  if (quantization === 'Beat') return 'BEAT';
  if (quantization === 'Bar') return 'BAR';
  if (quantization === 'Immediate') return 'IMMEDIATE';
  if (typeof quantization === 'object' && quantization !== null && 'Custom' in quantization) {
    return 'CUSTOM RATIONAL QUANTUM';
  }
  return 'MULTI-BAR QUANTUM';
};
export function SceneLauncher({
  scenes,
  activeScene,
  pending,
  position,
  launchQuantization,
  customNumerator,
  customDenominator,
  sceneName,
  evolutionPolicy,
  onLaunch,
  onLaunchQuantization,
  onCustomNumerator,
  onCustomDenominator,
  onSceneName,
  onEvolutionPolicy,
  onCapture,
}: Props) {
  const pendingScene = pending
    ? scenes.find(scene => scene.id === pending.scene_id)
    : null;

  return <div className="scenes">
    <h2>SCENES</h2>
    <div className="scene-grid">
      {scenes.map(scene => <button
        key={scene.id}
        className={pending?.scene_id === scene.id
          ? 'scene pending'
          : activeScene === scene.id ? 'scene active' : 'scene'}
        onClick={() => void onLaunch(scene.id)}
      >
        {scene.name}
        <small>{scene.evolution_policy === 'reset' ? 'RESET STATE' : 'PRESERVE STATE'}</small>
      </button>)}
    </div>
    <label>LAUNCH QUANTIZATION
      <select value={launchQuantization} onChange={event => onLaunchQuantization(event.target.value)}>
        <option value="immediate">Immediate</option>
        <option value="step">Next sixteenth step</option>
        <option value="beat">Next beat</option>
        <option value="bar">Next bar</option>
        <option value="2_bars">Next 2 bars</option>
        <option value="4_bars">Next 4 bars</option>
        <option value="common_pattern">Common polymetric boundary</option>
        <option value="custom">Custom rational quantum</option>
      </select>
    </label>
    {launchQuantization === 'custom' && <div className="custom-quantum">
      <label>NUMERATOR
        <input type="number" min="1" value={customNumerator}
          onChange={event => onCustomNumerator(Number(event.target.value))}/>
      </label>
      <span>/</span>
      <label>DENOMINATOR
        <input type="number" min="1" value={customDenominator}
          onChange={event => onCustomDenominator(Number(event.target.value))}/>
      </label>
    </div>}
    {pending && <div className="scene-waiting" role="status">
      <strong>WAITING: {pendingScene?.name ?? `Scene ${pending.scene_id}`}</strong>
      <span>{formatTime(position)} → {formatTime(pending.target)}</span>
      <small>{formatQuantization(pending.quantization)} / {pending.evolution_policy === 'Reset'
        ? 'RESET EVOLUTION' : 'PRESERVE EVOLUTION'}</small>
    </div>}
    <label>CAPTURED SCENE EVOLUTION
      <select value={evolutionPolicy}
        onChange={event => onEvolutionPolicy(event.target.value as SceneEvolutionPolicy)}>
        <option value="preserve">Preserve evolution phase</option>
        <option value="reset">Reset evolution at launch</option>
      </select>
    </label>
    <div className="capture-scene">
      <input
        aria-label="New scene name"
        placeholder="New scene name"
        value={sceneName}
        onChange={event => onSceneName(event.target.value)}
      />
      <button onClick={() => void onCapture()}>CAPTURE</button>
    </div>
  </div>;
}