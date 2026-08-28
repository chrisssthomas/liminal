import { useEffect, useState } from 'react';
import type { Time } from './contracts';

export function parseTime(value: string): Time | null {
  const match = value.trim().match(/^(-?\d+)\s*\/\s*(\d+)$/);
  if (!match) return null;

  const numerator = Number(match[1]);
  const denominator = Number(match[2]);
  return Number.isSafeInteger(numerator)
    && Number.isSafeInteger(denominator)
    && denominator > 0
    ? { numerator, denominator }
    : null;
}

type Props = {
  value: Time;
  label: string;
  onCommit: (value: Time) => void;
  disabled?: boolean;
};

export function TimeEditor({ value, label, onCommit, disabled }: Props) {
  const formatted = `${value.numerator}/${value.denominator}`;
  const [draft, setDraft] = useState(formatted);

  useEffect(() => setDraft(formatted), [formatted]);

  const commit = () => {
    const parsed = parseTime(draft);
    if (parsed) {
      onCommit(parsed);
    } else {
      setDraft(formatted);
    }
  };

  return <input
    aria-label={label}
    value={draft}
    disabled={disabled}
    onChange={event => setDraft(event.target.value)}
    onBlur={commit}
    onKeyDown={event => {
      if (event.key === 'Enter') event.currentTarget.blur();
      if (event.key === 'Escape') {
        setDraft(formatted);
        event.currentTarget.blur();
      }
    }}
  />;
}
