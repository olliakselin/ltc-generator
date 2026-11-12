import { useEffect, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { BIT_DEPTHS, RATES, SAMPLE_RATES, describe, generate } from "./api";
import type { Config, Derived, Rate } from "./api";
import { DEFAULTS, allowsDropFrame, loadSettings, nominalFps, saveSettings } from "./settings";
import { IntInput } from "./components/IntInput";
import { LevelSlider } from "./components/LevelSlider";
import { Select } from "./components/Select";
import { TimecodeInput } from "./components/TimecodeInput";
import { WaveformPreview } from "./components/WaveformPreview";

type Description = { derived: Derived } | { error: string };

type Status = { kind: "idle" } | { kind: "busy" } | { kind: "saved"; path: string } | { kind: "failed"; error: string };

const formatBytes = (bytes: number) =>
  bytes >= 2 ** 30 ? `${(bytes / 2 ** 30).toFixed(2)} GiB` : `${(bytes / 2 ** 20).toFixed(1)} MiB`;

const formatDuration = (seconds: number) => {
  const total = Math.round(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return (h > 0 ? `${h} h ` : "") + `${m} min ${s} s`;
};

export default function App() {
  const [config, setConfig] = useState<Config>(loadSettings);
  const [description, setDescription] = useState<Description | null>(null);
  const [status, setStatus] = useState<Status>({ kind: "idle" });

  const update = (patch: Partial<Config>) => {
    setConfig({ ...config, ...patch });
    setStatus({ kind: "idle" });
  };

  const setRate = (rate: Rate) => update({ rate, dropFrame: allowsDropFrame(rate) && config.dropFrame });

  useEffect(() => {
    saveSettings(config);
    let current = true;
    describe(config).then(
      (derived) => current && setDescription({ derived }),
      (error) => current && setDescription({ error: String(error) }),
    );
    return () => {
      current = false;
    };
  }, [config]);

  const derived = description !== null && "derived" in description ? description.derived : null;
  const error = description !== null && "error" in description ? description.error : null;
  const busy = status.kind === "busy";

  const logRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (status.kind === "saved" || status.kind === "failed") logRef.current!.scrollTop = logRef.current!.scrollHeight;
  }, [status]);

  const onGenerate = async (filename: string) => {
    const path = await save({ defaultPath: filename, filters: [{ name: "WAV", extensions: ["wav"] }] });
    if (path === null) return;
    setStatus({ kind: "busy" });
    try {
      await generate(config, path);
      setStatus({ kind: "saved", path });
    } catch (e) {
      setStatus({ kind: "failed", error: String(e) });
    }
  };

  return (
    <main>
      <fieldset className="form" disabled={busy}>
        <label htmlFor="project-name">Project name:</label>
        <input
          id="project-name"
          className="name"
          type="text"
          value={config.projectName}
          onChange={(e) => update({ projectName: e.target.value })}
        />

        <label htmlFor="track-name">Track name:</label>
        <input
          id="track-name"
          className="name"
          type="text"
          value={config.trackName}
          onChange={(e) => update({ trackName: e.target.value })}
        />

        <label htmlFor="track-number">Track number:</label>
        <input
          id="track-number"
          type="text"
          inputMode="numeric"
          size={3}
          value={config.trackNumber ?? ""}
          onChange={(e) => {
            const digits = e.target.value.replace(/\D/g, "").slice(-3);
            update({ trackNumber: digits === "" ? null : Number(digits) });
          }}
        />

        <label>Start timecode:</label>
        <TimecodeInput
          value={config.start}
          maxFrames={nominalFps(config.rate) - 1}
          dropFrame={config.dropFrame}
          onChange={(start) => update({ start })}
        />

        <label htmlFor="duration">Duration:</label>
        <div className="row">
          <IntInput
            id="duration"
            value={config.durationMinutes}
            min={1}
            max={1440}
            onChange={(durationMinutes) => update({ durationMinutes })}
          />
          minutes
        </div>

        <label htmlFor="preroll">Pre-roll:</label>
        <div className="row">
          <IntInput
            id="preroll"
            value={config.prerollSeconds}
            min={0}
            max={600}
            onChange={(prerollSeconds) => update({ prerollSeconds })}
          />
          seconds
        </div>

        <label htmlFor="rate">Frame rate:</label>
        <div className="row">
          <Select id="rate" options={RATES} value={config.rate} onChange={setRate} label={(r) => `${r} fps`} />
          {allowsDropFrame(config.rate) && (
            <label className="row">
              <input
                type="checkbox"
                checked={config.dropFrame}
                onChange={(e) => update({ dropFrame: e.target.checked })}
              />
              Drop frame
            </label>
          )}
        </div>

        <label htmlFor="sample-rate">Sample rate:</label>
        <Select
          id="sample-rate"
          options={SAMPLE_RATES}
          value={config.sampleRate}
          onChange={(sampleRate) => update({ sampleRate })}
          label={(r) => `${r} Hz`}
        />

        <label htmlFor="bit-depth">Bit depth:</label>
        <Select
          id="bit-depth"
          options={BIT_DEPTHS}
          value={config.bitDepth}
          onChange={(bitDepth) => update({ bitDepth })}
          label={(b) => `${b}-bit`}
        />

        <label htmlFor="level">Output level:</label>
        <LevelSlider value={config.levelDb} onChange={(levelDb) => update({ levelDb })} />
      </fieldset>

      {derived && <WaveformPreview bits={derived.previewBits} levelDb={config.levelDb} />}

      <div className="log" ref={logRef}>
        {derived && (
          <dl>
            <dt>File:</dt>
            <dd>{derived.filename}</dd>
            <dt>File starts at:</dt>
            <dd>{derived.firstTc}</dd>
            <dt>Ends at:</dt>
            <dd>{derived.lastTc}</dd>
            <dt>Length:</dt>
            <dd>
              {formatDuration(derived.totalSamples / config.sampleRate)} · {derived.totalFrames.toLocaleString("en")} frames
            </dd>
            <dt>Size:</dt>
            <dd>{formatBytes(derived.fileBytes)}</dd>
          </dl>
        )}
        {error && <p className="error">{error}</p>}
        {status.kind === "saved" && <p>Saved {status.path}</p>}
        {status.kind === "failed" && <p className="error">{status.error}</p>}
      </div>

      <footer>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setConfig(DEFAULTS);
            setStatus({ kind: "idle" });
          }}
        >
          Reset to Defaults
        </button>
        <button
          type="button"
          disabled={derived === null || busy}
          onClick={() => derived && onGenerate(derived.filename)}
        >
          {busy ? "Writing…" : "Generate…"}
        </button>
      </footer>
    </main>
  );
}
