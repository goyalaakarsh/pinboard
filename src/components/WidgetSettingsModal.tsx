import React, { useState } from "react";
import { Plus, Trash2, X } from "lucide-react";
import {
  ACCENTS,
  type AccentKey,
  type LaunchItem,
  type PinboardConfig,
  WIDGET_MAP,
  type WidgetInstance,
} from "../types";

interface Props {
  widget: WidgetInstance;
  cfg: PinboardConfig;
  onUpdateWidget: (id: number, patch: Partial<WidgetInstance["options"]>) => void;
  onUpdateLaunchItems: (items: LaunchItem[]) => void;
  onClose: () => void;
}

export const WidgetSettingsModal: React.FC<Props> = ({
  widget,
  cfg,
  onUpdateWidget,
  onUpdateLaunchItems,
  onClose,
}) => {
  const meta = WIDGET_MAP[widget.kind];
  const opts = widget.options ?? {};
  const [newLabel, setNewLabel] = useState("");
  const [newTarget, setNewTarget] = useState("");

  const patch = (p: Partial<WidgetInstance["options"]>) => onUpdateWidget(widget.id, p);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="flex max-h-[84vh] w-full max-w-md flex-col overflow-hidden rounded-2xl border border-zinc-700 bg-zinc-900 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex shrink-0 items-center justify-between border-b border-zinc-800 px-5 py-3.5">
          <div>
            <h3 className="text-sm font-semibold text-zinc-100">{meta.label} Settings</h3>
            <p className="text-[11px] text-zinc-400">Customize this widget individually</p>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1.5 text-zinc-400 transition hover:bg-zinc-800 hover:text-zinc-100"
          >
            <X size={15} />
          </button>
        </div>

        <div className="min-h-0 flex-1 space-y-4 overflow-y-auto p-5 text-xs">
          {/* Per-widget Accent Override */}
          <div>
            <div className="mb-2 font-semibold text-zinc-200">Widget Accent Color</div>
            <div className="flex flex-wrap gap-1.5">
              <button
                onClick={() => patch({ accentOverride: undefined })}
                className={`rounded-lg border px-2.5 py-1.5 text-[11px] font-medium transition ${
                  !opts.accentOverride
                    ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-300"
                    : "border-zinc-800 bg-zinc-950 text-zinc-400 hover:text-zinc-200"
                }`}
              >
                Global
              </button>
              {(Object.keys(ACCENTS) as AccentKey[]).map((key) => {
                const a = ACCENTS[key];
                const active = opts.accentOverride === key;
                return (
                  <button
                    key={key}
                    onClick={() => patch({ accentOverride: key })}
                    className="flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-[11px] font-medium transition"
                    style={{
                      borderColor: active ? a.hex : "#222622",
                      backgroundColor: active ? a.soft : "#0f100f",
                      color: active ? a.hex : "#c3cac3",
                    }}
                  >
                    <span className="h-2 w-2 rounded-full" style={{ backgroundColor: a.hex }} />
                    {a.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="border-t border-zinc-800 pt-4 space-y-3">
            {widget.kind === "digital_clock" && (
              <>
                <Toggle
                  label="24-hour clock format"
                  checked={opts.use24h ?? cfg.use24h}
                  onChange={(v) => patch({ use24h: v })}
                />
                <Toggle
                  label="Show seconds"
                  checked={opts.showSeconds ?? true}
                  onChange={(v) => patch({ showSeconds: v })}
                />
                <Toggle
                  label="Show date & weekday"
                  checked={opts.showDate ?? true}
                  onChange={(v) => patch({ showDate: v })}
                />
                <Toggle
                  label="Show day progress bar"
                  checked={opts.showDayProgress ?? true}
                  onChange={(v) => patch({ showDayProgress: v })}
                />
              </>
            )}

            {widget.kind === "analog_clock" && (
              <>
                <Toggle
                  label="Show second hand"
                  checked={opts.showSeconds ?? true}
                  onChange={(v) => patch({ showSeconds: v })}
                />
                <Toggle
                  label="Show cardinal numbers (12, 3, 6, 9)"
                  checked={opts.showNumbers ?? false}
                  onChange={(v) => patch({ showNumbers: v })}
                />
                <Toggle
                  label="Dark clock face"
                  checked={opts.darkDial ?? true}
                  onChange={(v) => patch({ darkDial: v })}
                />
              </>
            )}

            {widget.kind === "calendar" && (
              <Toggle
                label="Start week on Monday"
                checked={opts.weekStartsMonday ?? false}
                onChange={(v) => patch({ weekStartsMonday: v })}
              />
            )}

            {widget.kind === "ram_gauge" && (
              <Toggle
                label="Show percentage instead of GB"
                checked={opts.showPercent ?? false}
                onChange={(v) => patch({ showPercent: v })}
              />
            )}

            {widget.kind === "telemetry" && (
              <>
                <Toggle
                  label="Show CPU sparkline"
                  checked={opts.showCpu ?? true}
                  onChange={(v) => patch({ showCpu: v })}
                />
                <Toggle
                  label="Show Network sparkline"
                  checked={opts.showNet ?? true}
                  onChange={(v) => patch({ showNet: v })}
                />
              </>
            )}

            {widget.kind === "drives" && (
              <div className="flex items-center justify-between">
                <span className="text-zinc-300">Maximum drives shown</span>
                <div className="flex gap-1">
                  {[2, 3, 4].map((n) => (
                    <button
                      key={n}
                      onClick={() => patch({ maxDrives: n })}
                      className={`rounded-md border px-2.5 py-1 text-[11px] font-medium ${
                        (opts.maxDrives ?? 3) === n
                          ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-300"
                          : "border-zinc-800 bg-zinc-950 text-zinc-400"
                      }`}
                    >
                      {n}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {widget.kind === "pomodoro" && (
              <div className="space-y-3">
                <NumberRow
                  label="Focus minutes"
                  value={opts.focusMin ?? 25}
                  min={5}
                  max={90}
                  onChange={(v) => patch({ focusMin: v })}
                />
                <NumberRow
                  label="Short break (min)"
                  value={opts.shortMin ?? 5}
                  min={1}
                  max={30}
                  onChange={(v) => patch({ shortMin: v })}
                />
                <NumberRow
                  label="Long break (min)"
                  value={opts.longMin ?? 15}
                  min={5}
                  max={60}
                  onChange={(v) => patch({ longMin: v })}
                />
              </div>
            )}

            {widget.kind === "notes" && (
              <div className="space-y-3">
                <label className="block space-y-1">
                  <span className="text-zinc-400">Heading</span>
                  <input
                    value={opts.title ?? "Sticky Notes"}
                    onChange={(e) => patch({ title: e.target.value })}
                    className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-zinc-100 outline-none focus:border-emerald-500"
                  />
                </label>
                <div>
                  <span className="mb-1.5 block text-zinc-400">Card Tint</span>
                  <div className="flex gap-1.5">
                    {(["warm", "neutral", "emerald", "sky"] as const).map((t) => (
                      <button
                        key={t}
                        onClick={() => patch({ noteTint: t })}
                        className={`rounded-lg border px-2.5 py-1 capitalize ${
                          (opts.noteTint ?? "warm") === t
                            ? "border-emerald-500/60 bg-emerald-500/15 text-emerald-300"
                            : "border-zinc-800 bg-zinc-950 text-zinc-400"
                        }`}
                      >
                        {t}
                      </button>
                    ))}
                  </div>
                </div>
                <NumberRow
                  label="Font size (px)"
                  value={opts.noteFontSize ?? 12}
                  min={11}
                  max={17}
                  onChange={(v) => patch({ noteFontSize: v })}
                />
              </div>
            )}

            {widget.kind === "tasks" && (
              <>
                <label className="block space-y-1">
                  <span className="text-zinc-400">Heading</span>
                  <input
                    value={opts.title ?? "Reminders"}
                    onChange={(e) => patch({ title: e.target.value })}
                    className="w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-zinc-100 outline-none focus:border-emerald-500"
                  />
                </label>
                <Toggle
                  label="Show completed items"
                  checked={opts.showCompleted ?? true}
                  onChange={(v) => patch({ showCompleted: v })}
                />
              </>
            )}

            {widget.kind === "launcher" && (
              <div className="space-y-2.5">
                <div className="font-semibold text-zinc-200">Quick Launch Shortcuts</div>
                {cfg.launchItems.map((item) => (
                  <div key={item.id} className="flex items-center gap-1.5">
                    <input
                      value={item.label}
                      onChange={(e) =>
                        onUpdateLaunchItems(
                          cfg.launchItems.map((x) =>
                            x.id === item.id ? { ...x, label: e.target.value } : x
                          )
                        )
                      }
                      className="w-24 rounded-lg border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px] text-zinc-100 outline-none focus:border-emerald-500"
                      placeholder="Label"
                    />
                    <input
                      value={item.target}
                      onChange={(e) =>
                        onUpdateLaunchItems(
                          cfg.launchItems.map((x) =>
                            x.id === item.id ? { ...x, target: e.target.value } : x
                          )
                        )
                      }
                      className="min-w-0 flex-1 rounded-lg border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px] text-zinc-300 outline-none focus:border-emerald-500"
                      placeholder="App path, folder, or URL"
                    />
                    <button
                      onClick={() =>
                        onUpdateLaunchItems(cfg.launchItems.filter((x) => x.id !== item.id))
                      }
                      className="rounded-lg p-1.5 text-zinc-500 hover:bg-rose-500/15 hover:text-rose-300"
                      title="Delete shortcut"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                ))}
                <form
                  className="flex items-center gap-1.5 border-t border-zinc-800 pt-2.5"
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!newLabel.trim() || !newTarget.trim()) return;
                    onUpdateLaunchItems([
                      ...cfg.launchItems,
                      { id: Date.now(), label: newLabel.trim(), target: newTarget.trim() },
                    ]);
                    setNewLabel("");
                    setNewTarget("");
                  }}
                >
                  <input
                    value={newLabel}
                    onChange={(e) => setNewLabel(e.target.value)}
                    placeholder="Label"
                    className="w-24 rounded-lg border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px] text-zinc-100 outline-none focus:border-emerald-500"
                  />
                  <input
                    value={newTarget}
                    onChange={(e) => setNewTarget(e.target.value)}
                    placeholder="exe, folder, or https://..."
                    className="min-w-0 flex-1 rounded-lg border border-zinc-800 bg-zinc-950 px-2 py-1 text-[11px] text-zinc-100 outline-none focus:border-emerald-500"
                  />
                  <button
                    type="submit"
                    className="flex items-center gap-1 rounded-lg bg-emerald-600 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-emerald-500"
                  >
                    <Plus size={12} /> Add
                  </button>
                </form>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};

const Toggle: React.FC<{ label: string; checked: boolean; onChange: (v: boolean) => void }> = ({
  label,
  checked,
  onChange,
}) => (
  <label className="flex cursor-pointer items-center justify-between">
    <span className="text-zinc-200">{label}</span>
    <input
      type="checkbox"
      checked={checked}
      onChange={(e) => onChange(e.target.checked)}
      className="accent-emerald-500"
    />
  </label>
);

const NumberRow: React.FC<{
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (v: number) => void;
}> = ({ label, value, min, max, onChange }) => (
  <div className="flex items-center justify-between">
    <span className="text-zinc-200">{label}</span>
    <input
      type="number"
      min={min}
      max={max}
      value={value}
      onChange={(e) => {
        const n = parseInt(e.target.value, 10);
        if (Number.isFinite(n)) onChange(Math.min(max, Math.max(min, n)));
      }}
      className="tabular-nums w-16 rounded-lg border border-zinc-800 bg-zinc-950 px-2 py-1 text-center text-zinc-100 outline-none focus:border-emerald-500"
    />
  </div>
);
