import { useId } from "react";
import type { RevenuePoint } from "../lib/types";
import { money, shortDate } from "../lib/format";

export function RevenueChart({
  data,
  currency,
  height = 220,
}: {
  data: RevenuePoint[];
  currency: string;
  height?: number;
}) {
  const gradientId = useId().replace(/:/g, "");
  if (data.length === 0) {
    return (
      <div
        className="flex items-center justify-center text-xs text-faint"
        style={{ height }}
      >
        Aucune donnée sur la période.
      </div>
    );
  }

  const width = 800;
  const padding = { top: 18, right: 8, bottom: 26, left: 8 };
  const max = Math.max(1, ...data.map((point) => point.revenue_cents));
  const innerW = width - padding.left - padding.right;
  const innerH = height - padding.top - padding.bottom;
  const step = data.length > 1 ? innerW / (data.length - 1) : innerW;
  const points = data.map((point, index) => ({
    x: padding.left + index * step,
    y: padding.top + innerH - (point.revenue_cents / max) * innerH,
    point,
  }));
  const line = points.map(({ x, y }) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const area = `${padding.left},${padding.top + innerH} ${line} ${padding.left + innerW},${padding.top + innerH}`;
  const labelEvery = Math.max(1, Math.ceil(data.length / 6));

  return (
    <div className="relative w-full" style={{ height }}>
      <svg
        viewBox={`0 0 ${width} ${height}`}
        preserveAspectRatio="none"
        className="h-full w-full overflow-visible"
        role="img"
        aria-label="Revenus dans le temps"
      >
        <defs>
          <linearGradient id={`area-${gradientId}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#22d3ee" stopOpacity="0.28" />
            <stop offset="100%" stopColor="#22d3ee" stopOpacity="0" />
          </linearGradient>
          <linearGradient id={`line-${gradientId}`} x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="#22d3ee" />
            <stop offset="100%" stopColor="#8b5cf6" />
          </linearGradient>
        </defs>
        {[0.25, 0.5, 0.75, 1].map((ratio) => (
          <line
            key={ratio}
            x1={padding.left}
            x2={width - padding.right}
            y1={padding.top + innerH * ratio}
            y2={padding.top + innerH * ratio}
            stroke="rgba(148,163,184,0.09)"
            strokeDasharray="3 6"
            vectorEffect="non-scaling-stroke"
          />
        ))}
        <polygon points={area} fill={`url(#area-${gradientId})`} />
        <polyline
          points={line}
          fill="none"
          stroke={`url(#line-${gradientId})`}
          strokeWidth="2.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
        {points.map(({ x, y, point }) => (
          <g key={point.date} className="group">
            <circle cx={x} cy={y} r="9" fill="transparent" />
            <circle
              cx={x}
              cy={y}
              r="3"
              fill="#05070d"
              stroke="#22d3ee"
              strokeWidth="1.8"
              className="opacity-0 transition group-hover:opacity-100"
              vectorEffect="non-scaling-stroke"
            />
            <title>
              {shortDate(point.date)} — {money(point.revenue_cents, currency)} · {point.orders} cmd
            </title>
          </g>
        ))}
      </svg>
      <div className="pointer-events-none absolute inset-x-0 bottom-0 flex justify-between px-1 text-[10px] text-faint">
        {data
          .filter((_, index) => index % labelEvery === 0)
          .map((point) => (
            <span key={point.date}>{shortDate(point.date)}</span>
          ))}
      </div>
    </div>
  );
}

export function FunnelBar({
  label,
  value,
  total,
  tone = "neon",
}: {
  label: string;
  value: number;
  total: number;
  tone?: "neon" | "violet" | "lime";
}) {
  const pct = total > 0 ? Math.min(100, (value / total) * 100) : 0;
  return (
    <div>
      <div className="mb-1.5 flex items-center justify-between text-xs">
        <span className="text-muted">{label}</span>
        <span className="font-semibold text-mist">{value.toLocaleString("fr-FR")}</span>
      </div>
      <div className="h-2 overflow-hidden rounded-full bg-panel-3">
        <div
          className={
            tone === "neon"
              ? "h-full rounded-full bg-gradient-to-r from-neon to-cyan-300"
              : tone === "violet"
                ? "h-full rounded-full bg-gradient-to-r from-violet to-fuchsia-400"
                : "h-full rounded-full bg-gradient-to-r from-lime to-emerald-300"
          }
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
