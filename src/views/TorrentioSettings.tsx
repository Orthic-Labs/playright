// Torrentio's settings on PlayRight's own screen. Save installs Torrentio with them, in place of the copy they came from.
import { useState } from "react";
import { api, errorText } from "../lib/api";
import { DEBRIDS, DEBRID_OPTIONS, LANGUAGES, PROVIDERS, QUALITIES, SORTS, TORRENTIO_ID, problemWith, readSettings, writeAddress, type Option, type TorrentioSettings as Settings } from "../lib/torrentio";
import { Button, Notice } from "../components/ui";

const toggled = (list: string[], value: string) => (list.includes(value) ? list.filter((x) => x !== value) : [...list, value]);

function Chips(props: { label: string; options: Option[]; chosen: string[]; onChange: (chosen: string[]) => void; name: string }) {
  return (
    <div className="pr-chips" role="group" aria-label={props.label}>
      {props.options.map((o) => {
        const on = props.chosen.includes(o.value);
        return (
          <button key={o.value} type="button" className={`pr-chip${on ? " pr-chip-on" : ""}`} aria-pressed={on} onClick={() => props.onChange(toggled(props.chosen, o.value))} data-testid={`${props.name}-${o.value}`}>
            {o.label}
          </button>
        );
      })}
    </div>
  );
}

export default function TorrentioSettings(props: { address: string; openExternal: (url: string) => void; onDone: () => void }) {
  const [s, setS] = useState<Settings>(() => readSettings(props.address));
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");
  const set = (change: Partial<Settings>) => {
    setSaved(false);
    setS((old) => ({ ...old, ...change }));
  };
  // Torrentio stores the qualities to leave out; the screen shows the ones to keep.
  const shown = QUALITIES.map((q) => q.value).filter((q) => !s.excluded.includes(q));
  const problem = problemWith(s);
  const debrid = DEBRIDS.find((d) => d.value === s.debrid);

  const save = async () => {
    setBusy(true);
    setError("");
    try {
      const { transportUrl } = await api.installAddon(writeAddress(s));
      const before = (await api.addons()).filter((a) => a.id === TORRENTIO_ID && a.transportUrl !== transportUrl);
      for (const old of before) await api.removeAddon(old.transportUrl);
      setSaved(true);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="pr-page pr-settings" data-testid="torrentio">
      <h1>Torrentio</h1>
      <p className="pr-muted">Finds torrent streams for the film or episode you open.</p>

      <section>
        <h2>Qualities</h2>
        <p className="pr-muted pr-small">Streams in a quality that is off are not shown.</p>
        <Chips label="Qualities" name="quality" options={QUALITIES} chosen={shown} onChange={(on) => set({ excluded: QUALITIES.map((q) => q.value).filter((q) => !on.includes(q)) })} />
      </section>

      <section>
        <h2>Sources</h2>
        <div className="pr-actions">
          <Button onClick={() => set({ providers: PROVIDERS.map((p) => p.value) })}>Select all</Button>
          <Button onClick={() => set({ providers: [] })}>Clear</Button>
        </div>
        <Chips label="Sources" name="source" options={PROVIDERS} chosen={s.providers} onChange={(providers) => set({ providers })} />
      </section>

      <section>
        <h2>Results</h2>
        <div className="pr-form-grid">
          <label>
            Order
            <select className="pr-input" value={s.sort} onChange={(e) => set({ sort: e.target.value })} data-testid="torrentio-sort">
              {SORTS.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
            </select>
          </label>
          <label>
            {["seeders", "size"].includes(s.sort) ? "Most results" : "Most results per quality"}
            <input className="pr-input" inputMode="numeric" placeholder="All" value={s.limit} onChange={(e) => set({ limit: e.target.value.trim() })} data-testid="torrentio-limit" />
          </label>
          <label>
            Largest file
            <input className="pr-input" placeholder="Any, or 5GB, or 10GB,2GB" value={s.maxSize} onChange={(e) => set({ maxSize: e.target.value.replace(/\s/g, "") })} />
          </label>
          {!s.debrid && (
            <label>
              Minimum seeders
              <input className="pr-input" inputMode="numeric" placeholder="Any" value={s.minSeeders} onChange={(e) => set({ minSeeders: e.target.value.trim() })} />
            </label>
          )}
        </div>
      </section>

      <section>
        <h2>Languages first</h2>
        <Chips label="Languages first" name="language" options={LANGUAGES} chosen={s.languages} onChange={(languages) => set({ languages })} />
      </section>

      <section>
        <h2>Download service</h2>
        <p className="pr-muted pr-small">Optional. With a paid service such as RealDebrid, streams come from its servers instead of other people's computers.</p>
        <div className="pr-form-grid">
          <label>
            Service
            <select className="pr-input" value={s.debrid} onChange={(e) => set({ debrid: e.target.value, debridKey: "" })}>
              <option value="">None</option>
              {DEBRIDS.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
            </select>
          </label>
          {debrid && (
            <label>
              {debrid.value === "putio" ? "Client ID and token, as ID@token" : "Key"}
              <input className="pr-input" type="password" autoComplete="off" value={s.debridKey} onChange={(e) => set({ debridKey: e.target.value })} />
            </label>
          )}
        </div>
        {debrid?.keyPage && <Button onClick={() => props.openExternal(debrid.keyPage ?? "")}>Find my key</Button>}
        {debrid && <Chips label="Download service options" name="debrid" options={DEBRID_OPTIONS} chosen={s.debridOptions} onChange={(debridOptions) => set({ debridOptions })} />}
      </section>

      {error && <Notice kind="error">{error}</Notice>}
      {problem && <Notice kind="warn">{problem}</Notice>}
      {saved && <Notice>Saved. New streams use these settings.</Notice>}
      <div className="pr-actions pr-save-row">
        <Button kind="primary" disabled={busy || !!problem} onClick={() => void save()} testId="torrentio-save">{busy ? "Saving…" : "Save"}</Button>
        <Button onClick={props.onDone}>Back to Add-ons</Button>
      </div>
    </div>
  );
}
