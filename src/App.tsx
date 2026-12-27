import React, { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Eye,
  EyeOff,
  Grid3x3,
  LayoutDashboard,
  Lock,
  Plus,
  Settings,
  Sliders,
  Trash2,
  Unlock,
  X,
} from "lucide-react";
import { WidgetContent } from "./components/Widgets";
import {
  ACCENTS,
  type AccentKey,
  DEFAULT_CONFIG,
  PRESETS,
  type PinboardConfig,
  type TelemetrySnapshot,
  WIDGET_CATALOG,
  WIDGET_MAP,
  type WidgetKind,
} from "./types";
import { WidgetSettingsModal } from "./components/WidgetSettingsModal";

type ActiveView = "canvas" | "gallery" | "layout" | "settings";

const EMPTY_TEL: TelemetrySnapshot = {
  cpu_pct: 18.4,
  mem_used_gb: 8.6,
  mem_total_gb: 16,
  rx_bps: 420_000,
  tx_bps: 86_000,
  total_rx_mb: 0,
  total_tx_mb: 0,
  uptime_secs: 18_420,
  host_name: "Winterfell",
  cpu_history: [12, 18, 16, 22, 19, 14, 24, 28, 20, 17, 15, 21, 18, 16, 19, 18],
  net_history: [20, 45, 32, 88, 54, 41, 62, 110, 74, 48, 36, 52, 44, 68, 55, 42],
  disks: [
    { mount: "C:\\", used_gb: 184, total_gb: 500 },
    { mount: "E:\\", used_gb: 242, total_gb: 1000 },
  ],
};

const POMO_SECS = { focus: 25 * 60, short: 5 * 60, long: 15 * 60 };
const GRID = 16;

const IS_OVERLAY =
  typeof window !== "undefined" && window.location.search.includes("mode=overlay");

if (IS_OVERLAY && typeof document !== "undefined") {
  document.documentElement.setAttribute("data-mode", "overlay");
  document.documentElement.style.background = "transparent";
  document.body.style.background = "transparent";
}

export default function App() {
  const [cfg, setCfg] = useState<PinboardConfig>(DEFAULT_CONFIG);
  const [view, setView] = useState<ActiveView>("canvas");
  const [overlayOn, setOverlayOn] = useState(true);
  const [editingWidgetId, setEditingWidgetId] = useState<number | null>(null);
  const [galleryCat, setGalleryCat] = useState<string>("All");
  const [telemetry, setTelemetry] = useState<TelemetrySnapshot>(EMPTY_TEL);
  const [now, setNow] = useState(() => new Date());

  // Pomodoro state
  const [pomoMode, setPomoMode] = useState<"focus" | "short" | "long">("focus");
  const [pomoRemaining, setPomoRemaining] = useState(POMO_SECS.focus);
  const [pomoRunning, setPomoRunning] = useState(false);

  // Smooth pointer dragging
  const dragRef = useRef<{
    id: number;
    startX: number;
    startY: number;
    origX: number;
    origY: number;
  } | null>(null);
  const saveTimerRef = useRef<number | null>(null);

  const persist = useCallback((next: PinboardConfig) => {
    setCfg(next);
    if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
    saveTimerRef.current = window.setTimeout(() => {
      invoke("save_config_json", { json: JSON.stringify(next) }).catch(() => {});
    }, 220);
  }, []);

  // Zero-flash startup hydration + live Studio <-> Desktop Overlay sync!
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const raw = await invoke<string | null>("load_config_json");
        if (!cancelled && raw) {
          const parsed = JSON.parse(raw) as Partial<PinboardConfig>;
          setCfg({ ...DEFAULT_CONFIG, ...parsed });
        }
      } catch {
        /* use default */
      }
      if (!cancelled && !IS_OVERLAY) {
        requestAnimationFrame(() => {
          invoke("show_main_window").catch(() => {});
        });
      }
    })();

    let unlisten: (() => void) | null = null;
    listen<string>("config-updated", (ev) => {
      try {
        const parsed = JSON.parse(ev.payload) as Partial<PinboardConfig>;
        setCfg({ ...DEFAULT_CONFIG, ...parsed });
      } catch {
        /* ignore */
      }
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  // 1-second clock + live Rust telemetry poll
  useEffect(() => {
    const fetchTel = () => {
      invoke<TelemetrySnapshot>("get_telemetry")
        .then((snap) => setTelemetry(snap))
        .catch(() => {});
    };
    fetchTel();
    const tClock = window.setInterval(() => {
      setNow(new Date());
      setPomoRemaining((r) => {
        if (!pomoRunning) return r;
        if (r <= 1) {
          setPomoRunning(false);
          return 0;
        }
        return r - 1;
      });
    }, 1000);
    const tTel = window.setInterval(fetchTel, 1500);
    return () => {
      window.clearInterval(tClock);
      window.clearInterval(tTel);
    };
  }, [pomoRunning]);

  const accentObj = ACCENTS[cfg.accent] ?? ACCENTS.emerald;
  const accent = accentObj.hex;

  const toggleWidget = (kind: WidgetKind) => {
    const exists = cfg.widgets.some((w) => w.kind === kind);
    if (exists) {
      persist({ ...cfg, widgets: cfg.widgets.filter((w) => w.kind !== kind) });
    } else {
      const off = (cfg.widgets.length * 24) % 160;
      const next = {
        ...cfg,
        nextId: cfg.nextId + 1,
        widgets: [...cfg.widgets, { id: cfg.nextId, kind, x: 40 + off, y: 40 + off }],
      };
      persist(next);
    }
  };

  const applyPreset = (key: string) => {
    const p = PRESETS[key];
    if (!p) return;
    let id = cfg.nextId;
    const widgets = p.widgets.map((w) => ({ id: id++, kind: w.kind, x: w.x, y: w.y }));
    persist({ ...cfg, nextId: id, widgets });
    setView("canvas");
  };

  const sharedWidgetProps = {
    now,
    telemetry,
    accent,
    cfg,
    pomoRemaining,
    pomoDuration: POMO_SECS[pomoMode],
    pomoRunning,
    pomoMode,
    onPomoToggle: () => setPomoRunning((v) => !v),
    onPomoReset: () => {
      setPomoRunning(false);
      setPomoRemaining(POMO_SECS[pomoMode]);
    },
    onPomoMode: (m: "focus" | "short" | "long") => {
      setPomoMode(m);
      setPomoRunning(false);
      setPomoRemaining(POMO_SECS[m]);
    },
    onUpdateNotes: (text: string) => persist({ ...cfg, notesText: text }),
    onToggleTask: (id: number) =>
      persist({
        ...cfg,
        tasks: cfg.tasks.map((t) => (t.id === id ? { ...t, done: !t.done } : t)),
      }),
    onAddTask: (text: string) =>
      persist({
        ...cfg,
        tasks: [...cfg.tasks, { id: Date.now(), text, done: false }],
      }),
    onDeleteTask: (id: number) =>
      persist({ ...cfg, tasks: cfg.tasks.filter((t) => t.id !== id) }),
  };

  const onPointerDownCard = (e: React.PointerEvent, id: number, x: number, y: number) => {
    if (cfg.locked) return;
    const tag = (e.target as HTMLElement).tagName;
    if (["BUTTON", "INPUT", "TEXTAREA", "SVG", "PATH"].includes(tag)) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragRef.current = { id, startX: e.clientX, startY: e.clientY, origX: x, origY: y };
  };

  const onPointerMoveCard = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d) return;
    let nx = Math.max(8, d.origX + (e.clientX - d.startX));
    let ny = Math.max(8, d.origY + (e.clientY - d.startY));
    if (cfg.snapToGrid) {
      nx = Math.round(nx / GRID) * GRID;
      ny = Math.round(ny / GRID) * GRID;
    }
    setCfg((prev) => ({
      ...prev,
      widgets: prev.widgets.map((w) => (w.id === d.id ? { ...w, x: nx, y: ny } : w)),
    }));
  };

  const onPointerUpCard = () => {
    if (!dragRef.current) return;
    dragRef.current = null;
    invoke("save_config_json", { json: JSON.stringify(cfg) }).catch(() => {});
  };

  const cats = ["All", "Time & Date", "System", "Productivity", "Utilities"];
  const visibleCatalog = WIDGET_CATALOG.filter(
    (m) => galleryCat === "All" || m.category === galleryCat
  );

  // Pure transparent Desktop Wallpaper Widget Layer (no chrome, no backdrop!)
  if (IS_OVERLAY) {
    return (
      <div className="relative h-full w-full overflow-hidden bg-transparent select-none">
        {cfg.widgets.map((w) => {
          const meta = WIDGET_MAP[w.kind];
          if (!meta) return null;
          const isNotes = w.kind === "notes";
          const bg = isNotes
            ? `rgba(28, 24, 18, ${cfg.cardOpacity})`
            : `rgba(16, 19, 18, ${cfg.cardOpacity})`;
          return (
            <div
              key={w.id}
              onPointerDown={(e) => onPointerDownCard(e, w.id, w.x, w.y)}
              onPointerMove={onPointerMoveCard}
              onPointerUp={onPointerUpCard}
              className={`glass-card absolute rounded-[22px] border border-white/12 p-4 ${
                cfg.locked ? "cursor-default" : "cursor-grab active:cursor-grabbing"
              }`}
              style={{
                left: w.x,
                top: w.y,
                width: meta.w,
                height: meta.h,
                backgroundColor: bg,
              }}
            >
              <WidgetContent
                kind={w.kind}
                {...sharedWidgetProps}
                accent={
                  w.options?.accentOverride
                    ? ACCENTS[w.options.accentOverride].hex
                    : accent
                }
                options={w.options}
              />
            </div>
          );
        })}
      </div>
    );
  }

  return (
    <div className="flex h-full w-full flex-col overflow-hidden bg-zinc-950 text-zinc-100 select-none">
      {/* PushPull-style Crisp Top Bar */}
      <header className="flex h-[50px] shrink-0 items-center justify-between border-b border-zinc-800 bg-zinc-900 px-4">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2">
            <LayoutDashboard size={16} style={{ color: accent }} />
            <span className="text-sm font-semibold tracking-tight text-zinc-100">Pinboard</span>
            <span
              className="tabular-nums rounded-full px-2 py-0.5 text-[10.5px] font-semibold"
              style={{ backgroundColor: accentObj.soft, color: accent }}
            >
              {cfg.widgets.length} active
            </span>
          </div>

          <div className="mx-1 h-5 w-px bg-zinc-800" />

          <nav className="flex items-center gap-1">
            {([
              ["canvas", "Canvas", LayoutDashboard],
              ["gallery", "Widget Gallery", Grid3x3],
              ["layout", "Active Layout", Sliders],
              ["settings", "Settings", Settings],
            ] as const).map(([key, label, Icon]) => {
              const active = view === key;
              return (
                <button
                  key={key}
                  onClick={() => setView(key)}
                  className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                    active ? "bg-zinc-800 text-zinc-100" : "text-zinc-400 hover:bg-zinc-800/50 hover:text-zinc-200"
                  }`}
                  style={active ? { boxShadow: `inset 0 -2px 0 ${accent}` } : undefined}
                >
                  <Icon size={13} style={active ? { color: accent } : undefined} />
                  {label}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => {
              const next = !overlayOn;
              setOverlayOn(next);
              invoke("set_overlay_visible", { visible: next }).catch(() => {});
            }}
            className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-zinc-800"
            title="Show or hide widgets pinned on your desktop wallpaper"
          >
            {overlayOn ? (
              <Eye size={12} style={{ color: accent }} />
            ) : (
              <EyeOff size={12} className="text-zinc-500" />
            )}
            {overlayOn ? "On Desktop" : "Desktop Off"}
          </button>
          <button
            onClick={() => {
              const nextLocked = !cfg.locked;
              persist({ ...cfg, locked: nextLocked });
              invoke("set_overlay_clickthrough", { passThrough: nextLocked }).catch(() => {});
            }}
            className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-xs font-medium text-zinc-300 transition hover:bg-zinc-800"
          >
            {cfg.locked ? <Lock size={12} style={{ color: accent }} /> : <Unlock size={12} />}
            {cfg.locked ? "Locked" : "Unlocked"}
          </button>
          <button
            onClick={() => setView("gallery")}
            className="flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold text-zinc-950 transition hover:opacity-90"
            style={{ backgroundColor: accent }}
          >
            <Plus size={13} /> Add Widget
          </button>
        </div>
      </header>

      {/* Main Content */}
      {view === "canvas" && (
        <main
          className="relative min-h-0 flex-1 overflow-auto"
          style={{
            backgroundColor: "#0c0e0d",
            backgroundImage:
              !cfg.locked && cfg.snapToGrid
                ? "radial-gradient(rgba(237,241,237,0.08) 1px, transparent 1px)"
                : "radial-gradient(circle at 20% 20%, rgba(15,191,117,0.07), transparent 45%), radial-gradient(circle at 80% 80%, rgba(56,189,248,0.06), transparent 45%)",
            backgroundSize: !cfg.locked && cfg.snapToGrid ? "16px 16px" : "cover",
          }}
        >
          {cfg.widgets.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-3 text-center">
              <div className="text-sm font-medium text-zinc-300">Your canvas is empty</div>
              <button
                onClick={() => setView("gallery")}
                className="rounded-lg px-4 py-2 text-xs font-semibold text-zinc-950"
                style={{ backgroundColor: accent }}
              >
                Open Widget Gallery
              </button>
            </div>
          ) : (
            <div className="relative min-h-[760px] min-w-[1260px]">
              {cfg.widgets.map((w) => {
                const meta = WIDGET_MAP[w.kind];
                if (!meta) return null;
                const isNotes = w.kind === "notes";
                const bg = isNotes
                  ? `rgba(28, 24, 18, ${cfg.cardOpacity})`
                  : `rgba(18, 21, 20, ${cfg.cardOpacity})`;
                return (
                  <div
                    key={w.id}
                    onPointerDown={(e) => onPointerDownCard(e, w.id, w.x, w.y)}
                    onPointerMove={onPointerMoveCard}
                    onPointerUp={onPointerUpCard}
                    className={`glass-card group absolute rounded-[22px] border border-white/10 p-4 transition-shadow ${
                      cfg.locked ? "cursor-default" : "cursor-grab active:cursor-grabbing"
                    }`}
                    style={{
                      left: w.x,
                      top: w.y,
                      width: meta.w,
                      height: meta.h,
                      backgroundColor: bg,
                    }}
                  >
                    {!cfg.locked && (
                      <div className="absolute right-2.5 top-2.5 z-10 flex items-center gap-1 opacity-0 transition group-hover:opacity-100">
                        <button
                          onClick={() => setEditingWidgetId(w.id)}
                          className="rounded-full bg-zinc-900/90 p-1 text-zinc-400 transition hover:bg-zinc-700 hover:text-zinc-100"
                          title="Customize widget"
                        >
                          <Settings size={11} />
                        </button>
                        <button
                          onClick={() =>
                            persist({ ...cfg, widgets: cfg.widgets.filter((x) => x.id !== w.id) })
                          }
                          className="rounded-full bg-zinc-900/90 p-1 text-zinc-400 transition hover:bg-rose-500/20 hover:text-rose-300"
                          title="Remove widget"
                        >
                          <X size={11} />
                        </button>
                      </div>
                    )}
                    <WidgetContent
                      kind={w.kind}
                      {...sharedWidgetProps}
                      accent={
                        w.options?.accentOverride
                          ? ACCENTS[w.options.accentOverride].hex
                          : accent
                      }
                      options={w.options}
                    />
                  </div>
                );
              })}
            </div>
          )}
        </main>
      )}

      {/* Widget Gallery with LIVE Miniature Previews */}
      {view === "gallery" && (
        <main className="min-h-0 flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-6xl space-y-6">
            {/* Presets Bar */}
            <section className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-zinc-800 bg-zinc-900 p-4">
              <div>
                <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
                  Starter Presets
                </div>
                <div className="mt-0.5 text-xs text-zinc-400">
                  One click to arrange a balanced desktop layout
                </div>
              </div>
              <div className="flex flex-wrap gap-2">
                {Object.entries(PRESETS).map(([key, p]) => (
                  <button
                    key={key}
                    onClick={() => applyPreset(key)}
                    className="rounded-lg border border-zinc-700 bg-zinc-800 px-3.5 py-2 text-xs font-medium text-zinc-100 transition hover:border-zinc-500 hover:bg-zinc-700"
                    title={p.desc}
                  >
                    {p.label}
                  </button>
                ))}
              </div>
            </section>

            {/* Category Filter Pills */}
            <div className="flex flex-wrap items-center gap-2">
              {cats.map((c) => {
                const active = galleryCat === c;
                return (
                  <button
                    key={c}
                    onClick={() => setGalleryCat(c)}
                    className={`rounded-full px-3.5 py-1.5 text-xs font-medium transition ${
                      active ? "text-zinc-950" : "border border-zinc-800 bg-zinc-900 text-zinc-400 hover:text-zinc-200"
                    }`}
                    style={active ? { backgroundColor: accent } : undefined}
                  >
                    {c}
                  </button>
                );
              })}
            </div>

            {/* Responsive Preview Grid */}
            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
              {visibleCatalog.map((meta) => {
                const enabled = cfg.widgets.some((w) => w.kind === meta.kind);
                const previewScale = Math.min(276 / meta.w, 166 / meta.h, 0.9);
                return (
                  <div
                    key={meta.kind}
                    className="flex flex-col overflow-hidden rounded-2xl border bg-zinc-900 transition"
                    style={{
                      borderColor: enabled ? `${accent}88` : "#222622",
                    }}
                  >
                    {/* Live Preview Stage */}
                    <div
                      className="relative flex h-[188px] items-center justify-center overflow-hidden border-b border-zinc-800"
                      style={{
                        background:
                          "radial-gradient(circle at 30% 25%, rgba(15,191,117,0.10), transparent 60%), radial-gradient(circle at 75% 75%, rgba(56,189,248,0.08), transparent 60%), #0c0e0d",
                      }}
                    >
                      <div
                        className="pointer-events-none glass-card rounded-[22px] border border-white/10 p-4"
                        style={{
                          width: meta.w,
                          height: meta.h,
                          transform: `scale(${previewScale})`,
                          backgroundColor:
                            meta.kind === "notes"
                              ? "rgba(28, 24, 18, 0.9)"
                              : "rgba(18, 21, 20, 0.9)",
                        }}
                      >
                        <WidgetContent kind={meta.kind} {...sharedWidgetProps} isPreview />
                      </div>
                    </div>

                    {/* Metadata & Single Action */}
                    <div className="flex flex-1 flex-col justify-between p-4">
                      <div>
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-sm font-semibold text-zinc-100">{meta.label}</span>
                          <span className="tabular-nums rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
                            {meta.w}×{meta.h}
                          </span>
                        </div>
                        <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                          {meta.description}
                        </p>
                      </div>
                      <button
                        onClick={() => toggleWidget(meta.kind)}
                        className={`mt-3 w-full rounded-lg py-2 text-xs font-semibold transition ${
                          enabled
                            ? "border border-zinc-700 bg-zinc-800 text-zinc-200 hover:border-rose-500/50 hover:text-rose-300"
                            : "text-zinc-950 hover:opacity-90"
                        }`}
                        style={!enabled ? { backgroundColor: accent } : undefined}
                      >
                        {enabled ? "Remove from Canvas" : "Add to Canvas"}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </main>
      )}

      {/* Active Layout Manager */}
      {view === "layout" && (
        <main className="min-h-0 flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-3xl space-y-3">
            <div className="mb-4 flex items-center justify-between">
              <h2 className="text-base font-semibold text-zinc-100">
                Active Widgets ({cfg.widgets.length})
              </h2>
              <button
                onClick={() => applyPreset("full")}
                className="rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-200 hover:bg-zinc-800"
              >
                Reset Default Layout
              </button>
            </div>
            {cfg.widgets.map((w) => {
              const meta = WIDGET_MAP[w.kind];
              if (!meta) return null;
              return (
                <div
                  key={w.id}
                  className="flex items-center justify-between rounded-xl border border-zinc-800 bg-zinc-900 px-4 py-3"
                >
                  <div>
                    <div className="text-sm font-semibold text-zinc-100">{meta.label}</div>
                    <div className="tabular-nums text-xs text-zinc-400">
                      Size {meta.w}×{meta.h} · Position ({Math.round(w.x)}, {Math.round(w.y)})
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={() => setEditingWidgetId(w.id)}
                      className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-xs text-zinc-200 hover:bg-zinc-800"
                    >
                      <Settings size={12} /> Customize
                    </button>
                    <button
                      onClick={() =>
                        persist({ ...cfg, widgets: cfg.widgets.filter((x) => x.id !== w.id) })
                      }
                      className="flex items-center gap-1.5 rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-1.5 text-xs text-rose-300 hover:border-rose-500/40 hover:bg-rose-500/10"
                    >
                      <Trash2 size={12} /> Remove
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </main>
      )}

      {/* Settings */}
      {view === "settings" && (
        <main className="min-h-0 flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-2xl space-y-5 rounded-2xl border border-zinc-800 bg-zinc-900 p-6">
            <div>
              <h2 className="text-sm font-semibold text-zinc-100">Accent Color</h2>
              <div className="mt-3 flex flex-wrap gap-2">
                {(Object.keys(ACCENTS) as AccentKey[]).map((key) => {
                  const a = ACCENTS[key];
                  const active = cfg.accent === key;
                  return (
                    <button
                      key={key}
                      onClick={() => persist({ ...cfg, accent: key })}
                      className="flex items-center gap-2 rounded-lg border px-3 py-2 text-xs font-medium transition"
                      style={{
                        borderColor: active ? a.hex : "#222622",
                        backgroundColor: active ? a.soft : "#0f100f",
                        color: active ? a.hex : "#c3cac3",
                      }}
                    >
                      <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: a.hex }} />
                      {a.label}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="border-t border-zinc-800 pt-5">
              <div className="mb-2 flex items-center justify-between text-xs">
                <span className="font-semibold text-zinc-100">Glass Card Opacity</span>
                <span className="tabular-nums text-zinc-400">{Math.round(cfg.cardOpacity * 100)}%</span>
              </div>
              <input
                type="range"
                min={0.45}
                max={0.98}
                step={0.01}
                value={cfg.cardOpacity}
                onChange={(e) => persist({ ...cfg, cardOpacity: parseFloat(e.target.value) })}
                className="w-full accent-emerald-500"
              />
            </div>

            <div className="space-y-3 border-t border-zinc-800 pt-5 text-xs">
              <label className="flex cursor-pointer items-center justify-between">
                <span className="text-zinc-200">Snap widgets to 16px grid while dragging</span>
                <input
                  type="checkbox"
                  checked={cfg.snapToGrid}
                  onChange={(e) => persist({ ...cfg, snapToGrid: e.target.checked })}
                  className="accent-emerald-500"
                />
              </label>
              <label className="flex cursor-pointer items-center justify-between">
                <span className="text-zinc-200">24-hour clock format</span>
                <input
                  type="checkbox"
                  checked={cfg.use24h}
                  onChange={(e) => persist({ ...cfg, use24h: e.target.checked })}
                  className="accent-emerald-500"
                />
              </label>
              <label className="flex cursor-pointer items-center justify-between">
                <span className="text-zinc-200">Lock widget positions</span>
                <input
                  type="checkbox"
                  checked={cfg.locked}
                  onChange={(e) => persist({ ...cfg, locked: e.target.checked })}
                  className="accent-emerald-500"
                />
              </label>
            </div>

            <div className="border-t border-zinc-800 pt-4 text-right text-[11px] text-zinc-500">
              Pinboard v3.0.0 · Built by{" "}
              <a
                href="https://aakarshgoyal.in"
                onClick={(e) => {
                  e.preventDefault();
                  invoke("open_target", { target: "https://aakarshgoyal.in" }).catch(() => {});
                }}
                className="cursor-pointer text-zinc-300 underline decoration-zinc-600 underline-offset-2 hover:text-white"
              >
                Aakarsh Goyal
              </a>
            </div>
          </div>
        </main>
      )}
      {editingWidgetId !== null && (() => {
        const target = cfg.widgets.find((x) => x.id === editingWidgetId);
        if (!target) return null;
        return (
          <WidgetSettingsModal
            widget={target}
            cfg={cfg}
            onUpdateWidget={(id, patch) =>
              persist({
                ...cfg,
                widgets: cfg.widgets.map((x) =>
                  x.id === id ? { ...x, options: { ...(x.options ?? {}), ...patch } } : x
                ),
              })
            }
            onUpdateLaunchItems={(items) => persist({ ...cfg, launchItems: items })}
            onClose={() => setEditingWidgetId(null)}
          />
        );
      })()}
    </div>
  );
}
