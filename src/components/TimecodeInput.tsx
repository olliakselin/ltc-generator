import type { Timecode } from "../api";
import { IntInput } from "./IntInput";

interface Props {
  value: Timecode;
  maxFrames: number;
  dropFrame: boolean;
  onChange: (value: Timecode) => void;
}

export function TimecodeInput({ value, maxFrames, dropFrame, onChange }: Props) {
  const field = (key: keyof Timecode, max: number, label: string) => (
    <IntInput
      value={value[key]}
      min={0}
      max={max}
      padded
      ariaLabel={label}
      onChange={(n) => onChange({ ...value, [key]: n })}
    />
  );
  return (
    <div className="row timecode">
      {field("hh", 23, "Hours")}
      <span>:</span>
      {field("mm", 59, "Minutes")}
      <span>:</span>
      {field("ss", 59, "Seconds")}
      <span>{dropFrame ? ";" : ":"}</span>
      {field("ff", maxFrames, "Frames")}
    </div>
  );
}
