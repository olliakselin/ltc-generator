interface Props {
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
  /** Zero-pad the displayed value to the width of `max`. */
  padded?: boolean;
  ariaLabel?: string;
  id?: string;
}

/** Integer field keeping the last typed digits (as many as `max` has). Does not clamp: out-of-range values are rejected by the core's validation. */
export function IntInput({ value, min, max, onChange, padded = false, ariaLabel, id }: Props) {
  const width = String(max).length;
  return (
    <input
      type="text"
      inputMode="numeric"
      id={id}
      size={width}
      aria-label={ariaLabel}
      title={`${min}–${max}`}
      value={padded ? String(value).padStart(width, "0") : String(value)}
      onFocus={(e) => e.target.select()}
      onChange={(e) => {
        const digits = e.target.value.replace(/\D/g, "").slice(-width);
        onChange(digits === "" ? 0 : Number(digits));
      }}
      onKeyDown={(e) => {
        if (e.key === "ArrowUp") onChange(Math.min(max, value + 1));
        if (e.key === "ArrowDown") onChange(Math.max(min, value - 1));
      }}
    />
  );
}
