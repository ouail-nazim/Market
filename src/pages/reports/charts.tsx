import { ReactNode, useLayoutEffect, useRef, useState } from "react";
import { useT } from "../../i18n";

export interface Point {
  key: string;
  label: string; // axis label
  title: string; // tooltip title
  value: number;
  note?: string; // second tooltip line
}

// Round step (1, 2, 2.5 or 5 × 10^n) giving about four grid lines.
function niceStep(range: number) {
  if (range <= 0) return 1;
  const raw = range / 4;
  const p = Math.pow(10, Math.floor(Math.log10(raw)));
  const n = raw / p;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * p;
}

function useWidth() {
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(0);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setW(el.clientWidth));
    ro.observe(el);
    setW(el.clientWidth);
    return () => ro.disconnect();
  }, []);
  return { ref, w };
}

// Vertical bars with a value axis; time runs from the start side (right to left in Arabic).
export function ColumnChart({
  data,
  format,
  axis,
  height = 220,
  accent,
  empty,
}: {
  empty: string;
  data: Point[];
  format: (v: number) => string;
  axis: (v: number) => string;
  height?: number;
  accent?: string;
}) {
  const { lang } = useT();
  const rtl = lang === "ar";
  const { ref, w } = useWidth();
  const [hover, setHover] = useState<number | null>(null);
  const n = data.length;
  const axisW = 46;
  const top = 10;
  const bottom = 24;
  const plotW = Math.max(0, w - axisW - 4);
  const plotH = height - top - bottom;
  const maxV = Math.max(0, ...data.map((d) => d.value));
  const minV = Math.min(0, ...data.map((d) => d.value));
  const stepV = niceStep(maxV - minV);
  const hi = Math.max(stepV, Math.ceil(maxV / stepV) * stepV);
  const lo = Math.floor(minV / stepV) * stepV;
  const span = hi - lo || 1;
  const y = (v: number) => top + ((hi - v) / span) * plotH;
  const step = n ? plotW / n : 0;
  const barW = Math.max(2, Math.min(34, step * 0.66));
  const x0 = rtl ? 4 : axisW;
  const cx = (i: number) => (rtl ? x0 + plotW - (i + 0.5) * step : x0 + (i + 0.5) * step);
  const every = Math.max(1, Math.ceil(n / Math.max(1, Math.floor(plotW / 46))));
  const ticks = Array.from({ length: Math.round(span / stepV) + 1 }, (_, i) => lo + i * stepV);
  const h = hover != null ? data[hover] : null;

  const none = data.every((d) => d.value === 0);
  return (
    <div className="rp-chart" ref={ref} style={{ height }} onMouseLeave={() => setHover(null)}>
      {none && <p className="rp-chart-empty muted">{empty}</p>}
      {w > 0 && !none && (
        <svg width={w} height={height} role="img">
          {ticks.map((v) => (
            <g key={v}>
              <line className="grid" x1={x0} x2={x0 + plotW} y1={y(v)} y2={y(v)} />
              <text className="axis" x={rtl ? x0 + plotW + 6 : axisW - 6} y={y(v) + 4} textAnchor={rtl ? "start" : "end"}>
                {axis(v)}
              </text>
            </g>
          ))}
          {lo < 0 && <line className="zero" x1={x0} x2={x0 + plotW} y1={y(0)} y2={y(0)} />}
          {data.map((d, i) => {
            const top0 = y(Math.max(0, d.value));
            const bh = Math.max(d.value === 0 ? 0 : 1.5, Math.abs(y(d.value) - y(0)));
            return (
              <g key={d.key} onMouseEnter={() => setHover(i)} onClick={() => setHover(i)}>
                <rect className="hit" x={cx(i) - step / 2} y={top} width={step} height={plotH} />
                <rect
                  className={`bar${d.key === accent ? " accent" : ""}${hover === i ? " on" : ""}${d.value < 0 ? " neg" : ""}`}
                  x={cx(i) - barW / 2}
                  y={d.value < 0 ? y(0) : top0}
                  width={barW}
                  height={bh}
                  rx={Math.min(4, barW / 3)}
                />
                {i % every === 0 && (
                  <text className="axis" x={cx(i)} y={height - 6} textAnchor="middle">
                    {d.label}
                  </text>
                )}
              </g>
            );
          })}
        </svg>
      )}
      {h && hover != null && (
        <div
          className="rp-tip"
          style={{ insetInlineStart: Math.min(Math.max(rtl ? w - cx(hover) : cx(hover), 74), w - 74), top: Math.max(0, y(Math.max(0, h.value)) - 8) }}
        >
          <span className="muted">{h.title}</span>
          <strong>{format(h.value)}</strong>
          {h.note && <span className="muted">{h.note}</span>}
        </div>
      )}
    </div>
  );
}

export interface Bar {
  key: string;
  label: ReactNode;
  value: number;
  note?: string;
}

// Horizontal bars, longest first; the value and its share stay readable without hovering.
export function BarList({ items, format, empty, total }: { items: Bar[]; format: (v: number) => string; empty: string; total?: number }) {
  const [hover, setHover] = useState<string | null>(null);
  if (!items.length || items.every((i) => i.value === 0)) return <p className="rp-chart-empty muted">{empty}</p>;
  const max = Math.max(...items.map((i) => Math.abs(i.value))) || 1;
  const all = total ?? items.reduce((s, i) => s + i.value, 0);
  return (
    <ul className="rp-bars">
      {items.map((i) => (
        <li key={i.key} className={hover === i.key ? "on" : ""} onMouseEnter={() => setHover(i.key)} onMouseLeave={() => setHover(null)}
          title={i.note}>
          <span className="rp-bar-label">{i.label}</span>
          <span className="rp-bar-value">
            {format(i.value)}
            {all > 0 && i.value > 0 && <small className="muted">{`⁦${Math.round((i.value / all) * 100)} %⁩`}</small>}
          </span>
          <span className="rp-bar-track">
            <span className="rp-bar-fill" style={{ width: `${Math.max(0.5, (Math.abs(i.value) / max) * 100)}%` }} />
          </span>
          {hover === i.key && i.note && <span className="rp-bar-note muted">{i.note}</span>}
        </li>
      ))}
    </ul>
  );
}
