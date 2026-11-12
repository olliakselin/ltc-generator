interface Props {
  value: number;
  onChange: (value: number) => void;
}

export const amplitude = (db: number) => 10 ** (db / 20);

export function LevelSlider({ value, onChange }: Props) {
  return (
    <div className="row">
      <input
        id="level"
        type="range"
        min={-18}
        max={0}
        step={1}
        value={value}
        onChange={(e) => onChange(e.target.valueAsNumber)}
      />
      <span className="numeric">
        {value === 0 ? "0" : `−${-value}`} dBFS
      </span>
      <span className="secondary">Amplitude: {Math.round(100 * amplitude(value))}%</span>
    </div>
  );
}
