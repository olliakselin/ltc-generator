import { useEffect, useRef } from "react";
import { amplitude } from "./LevelSlider";

interface Props {
  bits: number[];
  levelDb: number;
}

const WIDTH = 520;
const HEIGHT = 120;
const LABEL_WIDTH = 44;

/** Biphase-mark: toggle at the start of every bit cell, and again mid-cell for a 1. First half-cell low. */
function halfCells(bits: number[]): boolean[] {
  const out: boolean[] = [];
  let high = true;
  for (const bit of bits) {
    high = !high;
    out.push(high);
    if (bit === 1) high = !high;
    out.push(high);
  }
  return out;
}

export function WaveformPreview({ bits, levelDb }: Props) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current!;
    const scale = window.devicePixelRatio;
    canvas.width = WIDTH * scale;
    canvas.height = HEIGHT * scale;
    const g = canvas.getContext("2d")!;
    g.scale(scale, scale);
    g.clearRect(0, 0, WIDTH, HEIGHT);

    const mid = HEIGHT / 2;
    const full = HEIGHT / 2 - 10;
    const swing = full * amplitude(levelDb);
    const yHigh = mid - swing;
    const yLow = mid + swing;

    g.lineWidth = 1;
    g.strokeStyle = "#2c3440";
    g.setLineDash([3, 3]);
    for (const y of [mid - full, mid, mid + full]) {
      g.beginPath();
      g.moveTo(LABEL_WIDTH, y);
      g.lineTo(WIDTH, y);
      g.stroke();
    }
    g.setLineDash([]);

    g.fillStyle = "#7d8896";
    g.font = "10px ui-monospace, Menlo, Consolas, monospace";
    g.textBaseline = "middle";
    g.fillText("0 dB", 0, mid - full);
    if (levelDb < 0) {
      g.fillText(`−${-levelDb} dB`, 0, Math.max(yHigh, mid - full + 11));
    }

    const cells = halfCells(bits);
    const step = (WIDTH - LABEL_WIDTH) / cells.length;
    g.strokeStyle = "#4cc38a";
    g.lineWidth = 1.5;
    g.lineJoin = "miter";
    g.beginPath();
    cells.forEach((high, i) => {
      const x = LABEL_WIDTH + i * step;
      const y = high ? yHigh : yLow;
      if (i === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
      g.lineTo(x + step, y);
    });
    g.stroke();
  }, [bits, levelDb]);

  return <canvas ref={ref} className="waveform" style={{ aspectRatio: `${WIDTH} / ${HEIGHT}` }} />;
}
