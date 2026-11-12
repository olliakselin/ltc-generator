interface Props {
  value: number;
  onChange: (value: number) => void;
}

export const amplitude = (db: number) => 10 ** (db / 20);

export function LevelSlider({ value, onChange }: Props) {
  return (
    <div className="level">
      <input
        type="range"
        min={-18}
        max={0}
        step={1}
        value={value}
        aria-label="Output level"
        onChange={(e) => onChange(e.target.valueAsNumber)}
      />
      <span className="mono">{value} dBFS</span>
      <span className="muted">Amplitude: {Math.round(100 * amplitude(value))}%</span>
    </div>
  );
}
