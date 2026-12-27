import React from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ExternalLink,
  HardDrive,
  Pause,
  Play,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import type {
  LaunchItem,
  PinboardConfig,
  TaskItem,
  TelemetrySnapshot,
  WidgetInstance,
  WidgetKind,
} from "../types";

const formatRate = (bps: number) =>
  bps >= 1_048_576
    ? `${(bps / 1_048_576).toFixed(1)} MB/s`
    : bps >= 1024
    ? `${Math.round(bps / 1024)} KB/s`
    : `${Math.round(bps)} B/s`;

const formatUptime = (secs: number) => {
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return d > 0 ? `${d}d ${h}h ${m}m` : h > 0 ? `${h}h ${m}m` : `${m}m`;
};

const pad = (n: number) => String(n).padStart(2, "0");

// Crisp SVG Circular Radial Gauge
const RadialGauge: React.FC<{
  size: number;
  fraction: number;
  strokeWidth?: number;
  color: string;
  centerText: string;
  subText: string;
}> = ({ size, fraction, strokeWidth = 10, color, centerText, subText }) => {
  const r = (size - strokeWidth) / 2;
  const circ = 2 * Math.PI * r;
  const clamped = Math.max(0, Math.min(1, fraction));
  const dashOffset = circ * (1 - clamped);
  return (
    <div className="relative flex items-center justify-center" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="-rotate-90">
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke="rgba(255,255,255,0.09)"
          strokeWidth={strokeWidth}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={strokeWidth}
          strokeLinecap="round"
          strokeDasharray={circ}
          strokeDashoffset={dashOffset}
          style={{ transition: "stroke-dashoffset 0.35s ease" }}
        />
      </svg>
      <div className="pointer-events-none absolute flex flex-col items-center justify-center text-center">
        <span className="tabular-nums text-2xl font-semibold tracking-tight text-zinc-100">
          {centerText}
        </span>
        <span className="mt-0.5 text-[11px] font-medium text-zinc-400">{subText}</span>
      </div>
    </div>
  );
};

// Crisp SVG Analog Clock
const AnalogDial: React.FC<{
  size: number;
  date: Date;
  accent: string;
  showSeconds?: boolean;
}> = ({ size, date, accent, showSeconds = true }) => {
  const c = size / 2;
  const r = size * 0.46;
  const sec = date.getSeconds();
  const min = date.getMinutes() + sec / 60;
  const hr = (date.getHours() % 12) + min / 60;

  const hand = (angleDeg: number, len: number, width: number, stroke: string) => {
    const rad = ((angleDeg - 90) * Math.PI) / 180;
    return (
      <line
        x1={c}
        y1={c}
        x2={c + Math.cos(rad) * len}
        y2={c + Math.sin(rad) * len}
        stroke={stroke}
        strokeWidth={width}
        strokeLinecap="round"
      />
    );
  };

  return (
    <svg width={size} height={size}>
      <circle cx={c} cy={c} r={r} fill="rgba(10,12,11,0.72)" stroke="rgba(255,255,255,0.12)" strokeWidth={1.2} />
      {Array.from({ length: 12 }).map((_, i) => {
        const rad = ((i * 30 - 90) * Math.PI) / 180;
        const cardinal = i % 3 === 0;
        const r1 = r * (cardinal ? 0.76 : 0.85);
        const r2 = r * 0.93;
        return (
          <line
            key={i}
            x1={c + Math.cos(rad) * r1}
            y1={c + Math.sin(rad) * r1}
            x2={c + Math.cos(rad) * r2}
            y2={c + Math.sin(rad) * r2}
            stroke={cardinal ? "#edf1ed" : "rgba(255,255,255,0.28)"}
            strokeWidth={cardinal ? 2.1 : 1.1}
            strokeLinecap="round"
          />
        );
      })}
      {hand(hr * 30, r * 0.48, Math.max(2.2, size * 0.03), "#edf1ed")}
      {hand(min * 6, r * 0.7, Math.max(1.6, size * 0.02), "#dde2dd")}
      {showSeconds && hand(sec * 6, r * 0.8, 1.3, accent)}
      <circle cx={c} cy={c} r={Math.max(2.8, size * 0.032)} fill={accent} />
      <circle cx={c} cy={c} r={Math.max(1.2, size * 0.014)} fill="#0f100f" />
    </svg>
  );
};

// Smooth Area-Filled Sparkline
const AreaSparkline: React.FC<{ values: number[]; maxVal: number; color: string; height: number }> = ({
  values,
  maxVal,
  color,
  height,
}) => {
  const w = 280;
  const denom = Math.max(1, maxVal);
  const pts = values.map((v, i) => {
    const x = values.length > 1 ? (i / (values.length - 1)) * w : 0;
    const y = height - Math.max(0, Math.min(1, v / denom)) * (height - 8) - 4;
    return [x, y] as const;
  });
  const lineD = pts.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const areaD = `${lineD} L${w},${height} L0,${height} Z`;
  const gradId = `sg-${color.replace("#", "")}-${height}`;
  return (
    <svg viewBox={`0 0 ${w} ${height}`} className="w-full overflow-hidden rounded-lg bg-black/25" style={{ height }}>
      <defs>
        <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="0.34" />
          <stop offset="100%" stopColor={color} stopOpacity="0.02" />
        </linearGradient>
      </defs>
      <path d={areaD} fill={`url(#${gradId})`} />
      <path d={lineD} fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
};

interface WidgetRenderProps {
  kind: WidgetKind;
  now: Date;
  telemetry: TelemetrySnapshot;
  accent: string;
  cfg: PinboardConfig;
  options?: WidgetInstance["options"];
  isPreview?: boolean;
  pomoRemaining: number;
  pomoDuration: number;
  pomoRunning: boolean;
  pomoMode: "focus" | "short" | "long";
  onPomoToggle: () => void;
  onPomoReset: () => void;
  onPomoMode: (m: "focus" | "short" | "long") => void;
  onUpdateNotes: (text: string) => void;
  onToggleTask: (id: number) => void;
  onAddTask: (text: string) => void;
  onDeleteTask: (id: number) => void;
}

export const WidgetContent: React.FC<WidgetRenderProps> = ({
  kind,
  now,
  telemetry,
  accent,
  cfg,
  options,
  isPreview = false,
  pomoRemaining,
  pomoDuration,
  pomoRunning,
  pomoMode,
  onPomoToggle,
  onPomoReset,
  onPomoMode,
  onUpdateNotes,
  onToggleTask,
  onAddTask,
  onDeleteTask,
}) => {
  const [taskInput, setTaskInput] = React.useState("");

  if (kind === "digital_clock") {
    const use24 = options?.use24h ?? cfg.use24h;
    const showSec = options?.showSeconds ?? true;
    const showDate = options?.showDate ?? true;
    const showProg = options?.showDayProgress ?? true;
    const h = now.getHours();
    const hShown = use24 ? pad(h) : pad(h % 12 || 12);
    const suffix = use24 ? "" : h >= 12 ? " PM" : " AM";
    const dayPct = ((h * 3600 + now.getMinutes() * 60 + now.getSeconds()) / 86400) * 100;
    const dateLabel = now.toLocaleDateString(undefined, { weekday: "long", month: "short", day: "numeric" });
    return (
      <div className="flex h-full flex-col justify-between">
        {showDate && (
          <div className="text-[11px] font-medium uppercase tracking-wider text-zinc-400">{dateLabel}</div>
        )}
        <div className="tabular-nums text-[40px] font-semibold leading-none tracking-tight text-zinc-100">
          {hShown}:{pad(now.getMinutes())}
          {showSec && (
            <span className="ml-1 text-lg font-medium" style={{ color: accent }}>
              {pad(now.getSeconds())}{suffix}
            </span>
          )}
          {!showSec && suffix && (
            <span className="ml-1 text-lg font-medium" style={{ color: accent }}>
              {suffix.trim()}
            </span>
          )}
        </div>
        {showProg && (
          <div>
            <div className="mb-1.5 flex items-center justify-between text-[11px] text-zinc-400">
              <span>Day progress</span>
              <span className="tabular-nums font-medium text-zinc-200">{Math.round(dayPct)}%</span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
              <div className="h-full rounded-full transition-all" style={{ width: `${dayPct}%`, backgroundColor: accent }} />
            </div>
          </div>
        )}
      </div>
    );
  }

  if (kind === "analog_clock") {
    return (
      <div className="flex h-full items-center justify-center">
        <AnalogDial
          size={146}
          date={now}
          accent={accent}
          showSeconds={options?.showSeconds ?? true}
        />
      </div>
    );
  }

  if (kind === "world_clock") {
    const cities = [
      { name: "India", offset: 330 },
      { name: "London", offset: 0 },
      { name: "New York", offset: -300 },
      { name: "Tokyo", offset: 540 },
    ];
    return (
      <div className="flex h-full flex-col justify-between">
        <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">World Clock</div>
        <div className="grid grid-cols-4 gap-2">
          {cities.map((c) => {
            const utc = now.getTime() + now.getTimezoneOffset() * 60000;
            const local = new Date(utc + c.offset * 60000);
            return (
              <div key={c.name} className="flex flex-col items-center">
                <AnalogDial size={64} date={local} accent={accent} showSeconds={false} />
                <span className="mt-1.5 text-[11px] font-semibold text-zinc-100">{c.name}</span>
                <span className="tabular-nums text-[10px] text-zinc-400">
                  {pad(local.getHours())}:{pad(local.getMinutes())}
                </span>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  if (kind === "calendar") {
    const monStart = options?.weekStartsMonday ?? false;
    const y = now.getFullYear();
    const m = now.getMonth();
    const today = now.getDate();
    const rawFirst = new Date(y, m, 1).getDay();
    const firstDay = monStart ? (rawFirst + 6) % 7 : rawFirst;
    const daysInMonth = new Date(y, m + 1, 0).getDate();
    const monthLabel = now.toLocaleDateString(undefined, { month: "long", year: "numeric" });
    const headers = monStart ? ["M", "T", "W", "T", "F", "S", "S"] : ["S", "M", "T", "W", "T", "F", "S"];
    const cells: (number | null)[] = [...Array(firstDay).fill(null), ...Array.from({ length: daysInMonth }, (_, i) => i + 1)];
    return (
      <div className="flex h-full flex-col justify-between">
        <div className="flex items-center justify-between">
          <span className="text-xs font-semibold uppercase tracking-wide" style={{ color: accent }}>
            {monthLabel}
          </span>
        </div>
        <div className="mt-1 grid grid-cols-7 gap-y-1 text-center text-[10px] font-medium text-zinc-500">
          {headers.map((d, i) => (
            <div key={i}>{d}</div>
          ))}
        </div>
        <div className="grid grid-cols-7 gap-y-1 text-center text-[11.5px]">
          {cells.map((day, idx) => (
            <div key={idx} className="flex h-6 items-center justify-center">
              {day && (
                <span
                  className={`tabular-nums flex h-6 w-6 items-center justify-center rounded-full font-medium ${
                    day === today ? "font-semibold text-zinc-950" : "text-zinc-200"
                  }`}
                  style={day === today ? { backgroundColor: accent } : undefined}
                >
                  {day}
                </span>
              )}
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (kind === "cpu_gauge") {
    return (
      <div className="flex h-full items-center justify-center">
        <RadialGauge
          size={142}
          fraction={telemetry.cpu_pct / 100}
          strokeWidth={11}
          color={accent}
          centerText={`${Math.round(telemetry.cpu_pct)}%`}
          subText="CPU Load"
        />
      </div>
    );
  }

  if (kind === "ram_gauge") {
    const frac = telemetry.mem_total_gb > 0 ? telemetry.mem_used_gb / telemetry.mem_total_gb : 0;
    const showPct = options?.showPercent ?? false;
    return (
      <div className="flex h-full items-center justify-center">
        <RadialGauge
          size={142}
          fraction={frac}
          strokeWidth={11}
          color={accent}
          centerText={showPct ? `${Math.round(frac * 100)}%` : `${telemetry.mem_used_gb.toFixed(1)}G`}
          subText={showPct ? "RAM Used" : `of ${Math.round(telemetry.mem_total_gb)}G RAM`}
        />
      </div>
    );
  }

  if (kind === "telemetry") {
    const maxNet = Math.max(10, ...telemetry.net_history);
    const showCpu = options?.showCpu ?? true;
    const showNet = options?.showNet ?? true;
    return (
      <div className="flex h-full flex-col justify-between gap-2">
        {showCpu && (
          <div>
            <div className="mb-1 flex items-center justify-between text-[11px]">
              <span className="font-semibold uppercase tracking-wide text-zinc-400">CPU Activity</span>
              <span className="tabular-nums font-semibold" style={{ color: accent }}>
                {telemetry.cpu_pct.toFixed(1)}%
              </span>
            </div>
            <AreaSparkline values={telemetry.cpu_history} maxVal={100} color={accent} height={showNet ? 50 : 108} />
          </div>
        )}
        {showNet && (
          <div>
            <div className="mb-1 flex items-center justify-between text-[11px]">
              <span className="font-semibold uppercase tracking-wide text-zinc-400">Network</span>
              <span className="tabular-nums flex items-center gap-2.5 text-[11px]">
                <span className="flex items-center gap-0.5 text-emerald-400">
                  <ArrowDown size={11} /> {formatRate(telemetry.rx_bps)}
                </span>
                <span className="flex items-center gap-0.5 text-violet-300">
                  <ArrowUp size={11} /> {formatRate(telemetry.tx_bps)}
                </span>
              </span>
            </div>
            <AreaSparkline values={telemetry.net_history} maxVal={maxNet} color="#38bdf8" height={showCpu ? 50 : 108} />
          </div>
        )}
      </div>
    );
  }

  if (kind === "drives") {
    const maxDrives = options?.maxDrives ?? 3;
    return (
      <div className="flex h-full flex-col justify-between">
        <div className="flex items-center justify-between">
          <div>
            <div className="text-[10.5px] font-semibold uppercase tracking-wider text-zinc-400">System</div>
            <div className="text-sm font-semibold text-zinc-100">{telemetry.host_name}</div>
          </div>
          <span
            className="tabular-nums rounded-full px-2 py-0.5 text-[10.5px] font-semibold"
            style={{ backgroundColor: "rgba(255,255,255,0.08)", color: accent }}
          >
            Up {formatUptime(telemetry.uptime_secs)}
          </span>
        </div>
        <div className="mt-2 flex flex-col gap-2">
          {telemetry.disks.slice(0, maxDrives).map((d) => {
            const pct = Math.min(100, (d.used_gb / Math.max(0.1, d.total_gb)) * 100);
            return (
              <div key={d.mount}>
                <div className="mb-1 flex items-center justify-between text-[11px]">
                  <span className="flex items-center gap-1.5 font-medium text-zinc-200">
                    <HardDrive size={11} className="text-zinc-400" /> {d.mount}
                  </span>
                  <span className="tabular-nums text-zinc-400">
                    {Math.round(d.used_gb)} / {Math.round(d.total_gb)} GB
                  </span>
                </div>
                <div className="h-1.5 overflow-hidden rounded-full bg-white/10">
                  <div className="h-full rounded-full" style={{ width: `${pct}%`, backgroundColor: accent }} />
                </div>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  if (kind === "pomodoro") {
    const mins = Math.floor(pomoRemaining / 60);
    const secs = Math.floor(pomoRemaining % 60);
    return (
      <div className="flex h-full flex-col items-center justify-between">
        <div className="flex items-center gap-1 rounded-full bg-white/5 p-0.5 text-[10.5px]">
          {([
            ["focus", "25m"],
            ["short", "5m"],
            ["long", "15m"],
          ] as const).map(([m, lbl]) => (
            <button
              key={m}
              disabled={isPreview}
              onClick={() => onPomoMode(m)}
              className={`rounded-full px-2.5 py-0.5 font-medium transition ${
                pomoMode === m ? "text-zinc-950" : "text-zinc-400 hover:text-zinc-200"
              }`}
              style={pomoMode === m ? { backgroundColor: accent } : undefined}
            >
              {lbl}
            </button>
          ))}
        </div>
        <RadialGauge
          size={118}
          fraction={pomoDuration > 0 ? 1 - pomoRemaining / pomoDuration : 0}
          strokeWidth={9}
          color={accent}
          centerText={`${pad(mins)}:${pad(secs)}`}
          subText={pomoRunning ? "Focusing" : "Ready"}
        />
        <div className="flex items-center gap-2">
          <button
            disabled={isPreview}
            onClick={onPomoToggle}
            className="flex items-center gap-1.5 rounded-full px-4 py-1.5 text-xs font-semibold text-zinc-950 transition hover:opacity-90"
            style={{ backgroundColor: accent }}
          >
            {pomoRunning ? <Pause size={12} /> : <Play size={12} />}
            {pomoRunning ? "Pause" : "Start"}
          </button>
          <button
            disabled={isPreview}
            onClick={onPomoReset}
            className="rounded-full bg-white/10 p-1.5 text-zinc-300 transition hover:bg-white/20"
            title="Reset timer"
          >
            <RotateCcw size={13} />
          </button>
        </div>
      </div>
    );
  }

  if (kind === "notes") {
    const title = options?.title ?? "Sticky Notes";
    const fontSize = options?.noteFontSize ?? 12.5;
    return (
      <div className="flex h-full flex-col">
        <div className="mb-2 flex items-center justify-between">
          <span className="text-[11px] font-semibold uppercase tracking-wider" style={{ color: accent }}>
            {title}
          </span>
          <span className="text-[10px] text-zinc-500">Auto-saved</span>
        </div>
        <textarea
          readOnly={isPreview}
          value={cfg.notesText}
          onChange={(e) => onUpdateNotes(e.target.value)}
          placeholder="Write quick thoughts..."
          spellCheck={false}
          style={{ fontSize }}
          className="min-h-0 flex-1 resize-none bg-transparent leading-relaxed text-zinc-200 placeholder-zinc-500 outline-none"
        />
      </div>
    );
  }

  if (kind === "tasks") {
    const title = options?.title ?? "Reminders";
    const showCompleted = options?.showCompleted ?? true;
    const shownTasks = showCompleted ? cfg.tasks : cfg.tasks.filter((t) => !t.done);
    const doneCount = cfg.tasks.filter((t) => t.done).length;
    return (
      <div className="flex h-full flex-col">
        <div className="mb-2 flex items-center justify-between">
          <span className="text-[11px] font-semibold uppercase tracking-wider" style={{ color: accent }}>
            {title}
          </span>
          <span className="tabular-nums text-[11px] text-zinc-400">
            {doneCount}/{cfg.tasks.length}
          </span>
        </div>
        <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          {shownTasks.map((t: TaskItem) => (
            <div key={t.id} className="group flex items-center gap-2 text-[12px]">
              <button
                disabled={isPreview}
                onClick={() => onToggleTask(t.id)}
                className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full border transition"
                style={{
                  borderColor: t.done ? accent : "rgba(255,255,255,0.28)",
                  backgroundColor: t.done ? accent : "transparent",
                }}
              >
                {t.done && <Check size={10} className="text-zinc-950" strokeWidth={3} />}
              </button>
              <span className={`min-w-0 flex-1 truncate ${t.done ? "text-zinc-500 line-through" : "text-zinc-200"}`}>
                {t.text}
              </span>
              {!isPreview && (
                <button
                  onClick={() => onDeleteTask(t.id)}
                  className="text-zinc-500 opacity-0 transition hover:text-rose-400 group-hover:opacity-100"
                >
                  <Trash2 size={11} />
                </button>
              )}
            </div>
          ))}
        </div>
        {!isPreview && (
          <form
            className="mt-2 flex items-center gap-1.5 border-t border-white/10 pt-2"
            onSubmit={(e) => {
              e.preventDefault();
              if (!taskInput.trim()) return;
              onAddTask(taskInput.trim());
              setTaskInput("");
            }}
          >
            <input
              value={taskInput}
              onChange={(e) => setTaskInput(e.target.value)}
              placeholder="Add reminder..."
              className="min-w-0 flex-1 bg-transparent text-[12px] text-zinc-200 placeholder-zinc-500 outline-none"
            />
            <button type="submit" className="rounded-full p-1 text-zinc-300 hover:bg-white/10">
              <Plus size={13} />
            </button>
          </form>
        )}
      </div>
    );
  }

  // Quick Launch
  return (
    <div className="flex h-full flex-col justify-between">
      <div className="text-[11px] font-semibold uppercase tracking-wider text-zinc-400">Quick Launch</div>
      <div className="grid grid-cols-3 gap-2">
        {cfg.launchItems.slice(0, 6).map((item: LaunchItem) => (
          <button
            key={item.id}
            disabled={isPreview}
            onClick={() => invoke("open_target", { target: item.target }).catch(() => {})}
            className="flex items-center justify-center gap-1.5 rounded-xl border border-white/10 bg-white/5 px-2 py-2.5 text-[11.5px] font-medium text-zinc-100 transition hover:border-white/25 hover:bg-white/10"
          >
            <ExternalLink size={11} style={{ color: accent }} />
            <span className="truncate">{item.label}</span>
          </button>
        ))}
      </div>
    </div>
  );
};
