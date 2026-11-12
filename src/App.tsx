import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { BIT_DEPTHS, RATES, SAMPLE_RATES, describe, generate } from "./api";
import type { Config, Derived, Rate } from "./api";
import { DEFAULTS, allowsDropFrame, loadSettings, nominalFps, saveSettings } from "./settings";
import { IntInput } from "./components/IntInput";
import { LevelSlider } from "./components/LevelSlider";
import { Segmented } from "./components/Segmented";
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
      <fieldset disabled={busy}>
        <section>
          <label>Start timecode</label>
          <TimecodeInput
            value={config.start}
            maxFrames={nominalFps(config.rate) - 1}
            dropFrame={config.dropFrame}
            onChange={(start) => update({ start })}
          />
        </section>

        <section className="pair">
          <div>
            <label>Duration (min)</label>
            <IntInput
              value={config.durationMinutes}
              min={1}
              max={1440}
              ariaLabel="Duration in minutes"
              onChange={(durationMinutes) => update({ durationMinutes })}
            />
          </div>
          <div>
            <label>Pre-roll (s)</label>
            <IntInput
              value={config.prerollSeconds}
              min={0}
              max={600}
              ariaLabel="Pre-roll in seconds"
              onChange={(prerollSeconds) => update({ prerollSeconds })}
            />
          </div>
        </section>

        <section>
          <label>Frame rate</label>
          <div className="row">
            <Segmented options={RATES} value={config.rate} onChange={setRate} />
            {allowsDropFrame(config.rate) && (
              <label className="check">
                <input
                  type="checkbox"
                  checked={config.dropFrame}
                  onChange={(e) => update({ dropFrame: e.target.checked })}
                />
                Drop frame
              </label>
            )}
          </div>
        </section>

        <section className="pair">
          <div>
            <label>Sample rate</label>
            <Segmented options={SAMPLE_RATES} value={config.sampleRate} onChange={(sampleRate) => update({ sampleRate })} />
          </div>
          <div>
            <label>Bit depth</label>
            <Segmented options={BIT_DEPTHS} value={config.bitDepth} onChange={(bitDepth) => update({ bitDepth })} />
          </div>
        </section>

        <section>
          <label>Output level</label>
          <LevelSlider value={config.levelDb} onChange={(levelDb) => update({ levelDb })} />
        </section>
      </fieldset>

      {derived && (
        <>
          <WaveformPreview bits={derived.previewBits} levelDb={config.levelDb} />
          <dl className="derived">
            <dt>File</dt>
            <dd className="mono">{derived.filename}</dd>
            <dt>File starts at</dt>
            <dd className="mono">{derived.firstTc}</dd>
            <dt>Ends at</dt>
            <dd className="mono">{derived.lastTc}</dd>
            <dt>Length</dt>
            <dd>
              {formatDuration(derived.totalSamples / config.sampleRate)} · {derived.totalFrames.toLocaleString("en")} frames
            </dd>
            <dt>Size</dt>
            <dd>{formatBytes(derived.fileBytes)}</dd>
          </dl>
        </>
      )}
      {error && <p className="message error">{error}</p>}

      <footer>
        <button
          type="button"
          className="primary"
          disabled={derived === null || busy}
          onClick={() => derived && onGenerate(derived.filename)}
        >
          {busy ? "Writing…" : "Generate…"}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            setConfig(DEFAULTS);
            setStatus({ kind: "idle" });
          }}
        >
          Reset to defaults
        </button>
      </footer>
      {status.kind === "saved" && <p className="message ok">Saved {status.path}</p>}
      {status.kind === "failed" && <p className="message error">{status.error}</p>}
    </main>
  );
}
