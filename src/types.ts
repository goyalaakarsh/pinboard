export type WidgetKind =
  | "digital_clock"
  | "analog_clock"
  | "world_clock"
  | "calendar"
  | "cpu_gauge"
  | "ram_gauge"
  | "telemetry"
  | "pomodoro"
  | "notes"
  | "tasks"
  | "launcher"
  | "drives";

export type AccentKey = "emerald" | "teal" | "sky" | "violet" | "amber" | "rose";

export const ACCENTS: Record<AccentKey, { label: string; hex: string; soft: string }> = {
  emerald: { label: "Emerald", hex: "#0fbf75", soft: "rgba(15,191,117,0.16)" },
  teal: { label: "Teal", hex: "#2dd4bf", soft: "rgba(45,212,191,0.16)" },
  sky: { label: "Sky", hex: "#38bdf8", soft: "rgba(56,189,248,0.16)" },
  violet: { label: "Violet", hex: "#a78bfa", soft: "rgba(167,139,250,0.16)" },
  amber: { label: "Amber", hex: "#fbbf24", soft: "rgba(251,191,36,0.16)" },
  rose: { label: "Rose", hex: "#fb7185", soft: "rgba(251,113,133,0.16)" },
};

export interface WidgetMeta {
  kind: WidgetKind;
  label: string;
  category: "Time & Date" | "System" | "Productivity" | "Utilities";
  description: string;
  w: number;
  h: number;
}

// ONE perfected, fixed size per widget!
export const WIDGET_CATALOG: WidgetMeta[] = [
  { kind: "digital_clock", label: "Digital Clock", category: "Time & Date", description: "Crisp hero time, date, weekday, and day progress bar.", w: 268, h: 148 },
  { kind: "analog_clock", label: "Analog Clock", category: "Time & Date", description: "Minimalist circular dial with smooth second hand.", w: 184, h: 184 },
  { kind: "world_clock", label: "World Clock", category: "Time & Date", description: "Four live city dials (India, London, New York, Tokyo).", w: 356, h: 158 },
  { kind: "calendar", label: "Calendar", category: "Time & Date", description: "Clean monthly grid highlighting today's date.", w: 252, h: 240 },
  { kind: "cpu_gauge", label: "CPU Gauge", category: "System", description: "Live processor load in a smooth radial arc ring.", w: 184, h: 184 },
  { kind: "ram_gauge", label: "RAM Gauge", category: "System", description: "Memory usage ring showing GB used and total.", w: 184, h: 184 },
  { kind: "telemetry", label: "Live Telemetry", category: "System", description: "Glowing CPU and network traffic area sparklines.", w: 332, h: 196 },
  { kind: "drives", label: "Drives & Uptime", category: "System", description: "PC hostname, live uptime, and storage usage bars.", w: 280, h: 192 },
  { kind: "pomodoro", label: "Focus Timer", category: "Productivity", description: "Circular Pomodoro ring with 25, 5, and 15 min modes.", w: 216, h: 236 },
  { kind: "notes", label: "Sticky Notes", category: "Productivity", description: "Warm frosted scratchpad that auto-saves instantly.", w: 280, h: 212 },
  { kind: "tasks", label: "Reminders", category: "Productivity", description: "Interactive daily checklist with quick add and progress.", w: 280, h: 228 },
  { kind: "launcher", label: "Quick Launch", category: "Utilities", description: "One-click dock for your favorite apps, folders, and URLs.", w: 312, h: 152 },
];

export const WIDGET_MAP: Record<WidgetKind, WidgetMeta> = Object.fromEntries(
  WIDGET_CATALOG.map((m) => [m.kind, m])
) as Record<WidgetKind, WidgetMeta>;

export interface WidgetInstance {
  id: number;
  kind: WidgetKind;
  x: number;
  y: number;
  options?: {
    title?: string;
    showSeconds?: boolean;
    showDate?: boolean;
    showDayProgress?: boolean;
    use24h?: boolean;
    showNumbers?: boolean;
    darkDial?: boolean;
    weekStartsMonday?: boolean;
    showCpu?: boolean;
    showNet?: boolean;
    showPercent?: boolean;
    focusMin?: number;
    shortMin?: number;
    longMin?: number;
    noteTint?: "warm" | "neutral" | "emerald" | "sky";
    noteFontSize?: number;
    showCompleted?: boolean;
    maxDrives?: number;
    accentOverride?: AccentKey;
  };
}

export interface TaskItem {
  id: number;
  text: string;
  done: boolean;
}

export interface LaunchItem {
  id: number;
  label: string;
  target: string;
}

export interface DiskInfo {
  mount: string;
  used_gb: number;
  total_gb: number;
}

export interface TelemetrySnapshot {
  cpu_pct: number;
  mem_used_gb: number;
  mem_total_gb: number;
  rx_bps: number;
  tx_bps: number;
  total_rx_mb: number;
  total_tx_mb: number;
  uptime_secs: number;
  host_name: string;
  cpu_history: number[];
  net_history: number[];
  disks: DiskInfo[];
}

export interface PinboardConfig {
  nextId: number;
  widgets: WidgetInstance[];
  accent: AccentKey;
  cardOpacity: number;
  snapToGrid: boolean;
  locked: boolean;
  use24h: boolean;
  notesText: string;
  tasks: TaskItem[];
  launchItems: LaunchItem[];
}

export const DEFAULT_CONFIG: PinboardConfig = {
  nextId: 10,
  accent: "emerald",
  cardOpacity: 0.88,
  snapToGrid: true,
  locked: false,
  use24h: true,
  notesText: "Today's focus\n- Keep desktop calm and minimal\n- Review open PRs in PushPull\n- Ship one meaningful feature",
  tasks: [
    { id: 1, text: "Check PushPull repositories", done: false },
    { id: 2, text: "Complete a 25m focus sprint", done: true },
    { id: 3, text: "Clean Downloads with Sweep", done: false },
  ],
  launchItems: [
    { id: 1, label: "PushPull", target: "E:\\Projects\\built-apps\\PushPull.exe" },
    { id: 2, label: "Quickey", target: "E:\\Projects\\built-apps\\Quickey.exe" },
    { id: 3, label: "Terminal", target: "wt.exe" },
    { id: 4, label: "VS Code", target: "code.exe" },
    { id: 5, label: "Projects", target: "E:\\Projects" },
    { id: 6, label: "GitHub", target: "https://github.com" },
  ],
  widgets: [
    { id: 1, kind: "digital_clock", x: 32, y: 32 },
    { id: 2, kind: "analog_clock", x: 316, y: 32 },
    { id: 3, kind: "calendar", x: 516, y: 32 },
    { id: 4, kind: "cpu_gauge", x: 784, y: 32 },
    { id: 5, kind: "ram_gauge", x: 984, y: 32 },
    { id: 6, kind: "telemetry", x: 32, y: 196 },
    { id: 7, kind: "pomodoro", x: 380, y: 232 },
    { id: 8, kind: "notes", x: 612, y: 288 },
    { id: 9, kind: "tasks", x: 908, y: 232 },
  ],
};

export const PRESETS: Record<string, { label: string; desc: string; widgets: { kind: WidgetKind; x: number; y: number }[] }> = {
  minimal: {
    label: "Minimal",
    desc: "Clock, Calendar, and Focus Timer",
    widgets: [
      { kind: "digital_clock", x: 40, y: 40 },
      { kind: "calendar", x: 328, y: 40 },
      { kind: "pomodoro", x: 600, y: 40 },
    ],
  },
  dev: {
    label: "Dev Desk",
    desc: "Telemetry, Gauges, Drives, Launcher & Notes",
    widgets: [
      { kind: "cpu_gauge", x: 32, y: 32 },
      { kind: "ram_gauge", x: 232, y: 32 },
      { kind: "telemetry", x: 432, y: 32 },
      { kind: "drives", x: 784, y: 32 },
      { kind: "launcher", x: 32, y: 236 },
      { kind: "notes", x: 364, y: 248 },
      { kind: "tasks", x: 664, y: 248 },
    ],
  },
  full: {
    label: "Full Bento",
    desc: "Showcase balanced desktop layout",
    widgets: DEFAULT_CONFIG.widgets.map(({ kind, x, y }) => ({ kind, x, y })),
  },
};
