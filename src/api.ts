import { invoke } from "@tauri-apps/api/core";

export const RATES = ["23.976", "24", "25", "29.97", "30"] as const;
export type Rate = (typeof RATES)[number];

export const SAMPLE_RATES = [44100, 48000] as const;
export type SampleRate = (typeof SAMPLE_RATES)[number];

export const BIT_DEPTHS = [8, 16, 24] as const;
export type BitDepth = (typeof BIT_DEPTHS)[number];

export interface Timecode {
  hh: number;
  mm: number;
  ss: number;
  ff: number;
}

export interface Config {
  projectName: string;
  trackName: string;
  trackNumber: number | null;
  rate: Rate;
  dropFrame: boolean;
  start: Timecode;
  durationMinutes: number;
  prerollSeconds: number;
  sampleRate: SampleRate;
  bitDepth: BitDepth;
  levelDb: number;
}

export interface Derived {
  filename: string;
  firstTc: string;
  lastTc: string;
  totalFrames: number;
  totalSamples: number;
  fileBytes: number;
  previewBits: number[];
}

export const describe = (config: Config) => invoke<Derived>("describe", { config });

export const generate = (config: Config, path: string) => invoke<void>("generate", { config, path });
