import { useEffect, useState } from 'react';

type Props = {
  seed: string | null;
  disabled: boolean;
  onApply: (seed: string) => void;
  onReroll: () => void;
};

const MAX_U64 = 18_446_744_073_709_551_615n;

function validSeed(value: string): boolean {
  if (!/^\d+$/.test(value)) return false;
  try {
    return BigInt(value) <= MAX_U64;
  } catch {
    return false;
  }
}

export function SeedControl({ seed, disabled, onApply, onReroll }: Props) {
  const [draft, setDraft] = useState(seed ?? '0');
  useEffect(() => setDraft(seed ?? '0'), [seed]);
  const valid = validSeed(draft);

  return <form
    className="seed-control"
    onSubmit={event => {
      event.preventDefault();
      if (valid) onApply(draft);
    }}
  >
    <label>SEED
      <input
        type="text"
        inputMode="numeric"
        aria-invalid={!valid}
        value={draft}
        disabled={disabled || seed === null}
        onChange={event => setDraft(event.target.value)}
      />
    </label>
    <button type="submit" disabled={disabled || seed === null || !valid || draft === seed}>SET</button>
    <button type="button" disabled={disabled || seed === null} onClick={onReroll}>REROLL</button>
  </form>;
}
