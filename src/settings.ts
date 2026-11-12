import type { Config, Rate } from "./api";

const KEY = "ltc-generator.settings";

export const DEFAULTS: Config = {
  projectName: "",
  trackName: "",
  trackNumber: null,
  rate: "30",
  dropFrame: false,
  start: { hh: 1, mm: 0, ss: 0, ff: 0 },
  durationMinutes: 5,
  prerollSeconds: 0,
  sampleRate: 48000,
  bitDepth: 16,
  levelDb: -6,
};

export const nominalFps = (rate: Rate) => (rate === "25" ? 25 : rate === "29.97" || rate === "30" ? 30 : 24);

export const allowsDropFrame = (rate: Rate) => nominalFps(rate) === 30;

export function loadSettings(): Config {
  const stored = localStorage.getItem(KEY);
  return stored === null ? DEFAULTS : { ...DEFAULTS, ...(JSON.parse(stored) as Partial<Config>) };
}

export function saveSettings(config: Config) {
  localStorage.setItem(KEY, JSON.stringify(config));
}
