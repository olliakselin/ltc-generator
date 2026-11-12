interface Props<T extends string | number> {
  options: readonly T[];
  value: T;
  onChange: (value: T) => void;
  label: (value: T) => string;
  id: string;
}

export function Select<T extends string | number>({ options, value, onChange, label, id }: Props<T>) {
  return (
    <select id={id} value={options.indexOf(value)} onChange={(e) => onChange(options[Number(e.target.value)])}>
      {options.map((option, i) => (
        <option key={option} value={i}>
          {label(option)}
        </option>
      ))}
    </select>
  );
}
