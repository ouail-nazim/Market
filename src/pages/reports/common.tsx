import { createContext, ReactNode, useContext, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { Company, Filter, Filters, Scope } from "../../api/reports";
import { Method } from "../../api/till";
import { Key, money, useT } from "../../i18n";
import { marginRate } from "../../margin";

// ---------- dates ----------

const pad = (n: number) => String(n).padStart(2, "0");
export const iso = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const today = () => iso(new Date());
export function addDays(day: string, n: number) {
  const [y, m, d] = day.split("-").map(Number);
  return iso(new Date(y, m - 1, d + n));
}
export const monthStart = (day: string) => `${day.slice(0, 8)}01`;
export function monthEnd(month: string) {
  const [y, m] = month.split("-").map(Number);
  return iso(new Date(y, m, 0));
}
export const daysBetween = (a: string, b: string) =>
  Math.round((new Date(`${b}T00:00:00`).getTime() - new Date(`${a}T00:00:00`).getTime()) / 86400000);

// Dates are shown day first, with Latin digits, in both languages.
export function fmtDay(s: string | null | undefined) {
  if (!s) return "—";
  const [date, time] = s.split(" ");
  const out = date.split("-").reverse().join("/");
  return time ? `${out} ${time.slice(0, 5)}` : out;
}
export function fmtPeriod(p: string, lang: string) {
  if (p.length === 7) {
    const [y, m] = p.split("-").map(Number);
    return new Date(y, m - 1, 1).toLocaleDateString(lang === "ar" ? "ar-DZ-u-nu-latn" : "fr-FR", { month: "long", year: "numeric" });
  }
  return fmtDay(p);
}
export function weekday(day: string, lang: string) {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y, m - 1, d).toLocaleDateString(lang === "ar" ? "ar-DZ-u-nu-latn" : "fr-FR", { weekday: "short" });
}

// ---------- numbers ----------

export const pct = (part: number, whole: number) => (whole ? (part / whole) * 100 : null);
// Margin rate on the purchase price, like the article form: margin / (sales HT − margin).
export const marginPct = (margin: number, ht: number) => marginRate(ht, ht - margin);
export const fmtPct = (v: number | null, digits = 1) =>
  v == null ? "—" : `⁦${v.toLocaleString("fr-FR", { minimumFractionDigits: digits, maximumFractionDigits: digits })} %⁩`;
export const qtyText = (q: number) =>
  `⁦${q.toLocaleString("fr-FR", { maximumFractionDigits: 3 })}⁩`;
// Short axis labels: 12,5 k / 1,2 M (dinars).
export function compact(centimes: number) {
  const da = centimes / 100;
  const abs = Math.abs(da);
  if (abs >= 1e6) return `${(da / 1e6).toLocaleString("fr-FR", { maximumFractionDigits: 2 })} M`;
  if (abs >= 1e3) return `${(da / 1e3).toLocaleString("fr-FR", { maximumFractionDigits: abs >= 1e4 ? 0 : 2 })} k`;
  return da.toLocaleString("fr-FR", { maximumFractionDigits: 0 });
}
export const methodKey = (m: string) => `till_method_${m}` as Key;
export const METHOD_ORDER: Method[] = ["cash", "card", "edahabia", "baridimob", "credit", "voucher", "points"];
export const sumOf = <T,>(rows: T[], f: (r: T) => number) => rows.reduce((s, r) => s + f(r), 0);

// ---------- CSV (Excel: UTF-8 with BOM, semicolons, decimal comma) ----------

export const csvMoney = (c: number) => (c / 100).toFixed(2).replace(".", ",");
export const csvNum = (n: number) => String(Math.round(n * 1000) / 1000).replace(".", ",");
export function downloadCsv(filename: string, rows: (string | number | null | undefined)[][]) {
  const esc = (v: string | number | null | undefined) => {
    const s = v == null ? "" : String(v);
    return /[";\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  };
  const text = "﻿" + rows.map((r) => r.map(esc).join(";")).join("\r\n");
  const url = URL.createObjectURL(new Blob([text], { type: "text/csv;charset=utf-8" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}

// ---------- filters ----------

export const FiltersContext = createContext<Filters>({ stores: [], registers: [], cashiers: [] });

export type Preset = "today" | "yesterday" | "7d" | "month" | "last_month" | "year" | "last_year" | "custom";
export interface Period {
  preset: Preset;
  from: string;
  to: string;
}

export function presetRange(p: Preset, cur?: Period): Period {
  const d = today();
  switch (p) {
    case "today":
      return { preset: p, from: d, to: d };
    case "yesterday":
      return { preset: p, from: addDays(d, -1), to: addDays(d, -1) };
    case "7d":
      return { preset: p, from: addDays(d, -6), to: d };
    case "month":
      return { preset: p, from: monthStart(d), to: d };
    case "last_month": {
      const end = addDays(monthStart(d), -1);
      return { preset: p, from: monthStart(end), to: end };
    }
    case "year":
      return { preset: p, from: `${d.slice(0, 4)}-01-01`, to: d };
    case "last_year": {
      const y = Number(d.slice(0, 4)) - 1;
      return { preset: p, from: `${y}-01-01`, to: `${y}-12-31` };
    }
    default:
      return { preset: "custom", from: cur?.from ?? monthStart(d), to: cur?.to ?? d };
  }
}

export interface Scoped {
  store_id: number | null;
  register_id: number | null;
  user_id: number | null;
}

export function useFilter(preset: Preset) {
  const [period, setPeriod] = useState<Period>(() => presetRange(preset));
  const [scope, setScope] = useState<Scoped>({ store_id: null, register_id: null, user_id: null });
  const filter: Filter = { from: period.from, to: period.to, ...scope };
  return { period, setPeriod, scope, setScope, filter };
}

const PRESETS: { id: Preset; key: Key }[] = [
  { id: "today", key: "rep_today" },
  { id: "yesterday", key: "rep_yesterday" },
  { id: "7d", key: "rep_7_days" },
  { id: "month", key: "rep_this_month" },
  { id: "last_month", key: "rep_last_month" },
  { id: "year", key: "rep_this_year" },
  { id: "last_year", key: "rep_last_year" },
  { id: "custom", key: "rep_custom" },
];

export function PeriodPicker({ period, onChange, presets }: { period: Period; onChange: (p: Period) => void; presets?: Preset[] }) {
  const { t } = useT();
  const shown = PRESETS.filter((p) => !presets || presets.includes(p.id));
  return (
    <>
      <select className="rp-preset" aria-label={t("period")} value={period.preset} onChange={(e) => onChange(presetRange(e.target.value as Preset, period))}>
        {shown.map((p) => (
          <option key={p.id} value={p.id}>
            {t(p.key)}
          </option>
        ))}
      </select>
      {period.preset === "custom" && (
        <span className="rp-dates">
          <input type="date" aria-label={t("rep_from")} value={period.from} max={period.to}
            onChange={(e) => e.target.value && onChange({ ...period, from: e.target.value })} />
          <span className="muted">→</span>
          <input type="date" aria-label={t("rep_to")} value={period.to} min={period.from}
            onChange={(e) => e.target.value && onChange({ ...period, to: e.target.value })} />
        </span>
      )}
    </>
  );
}

export function ScopePicker({ scope, onChange, cashier = true, register = true }: {
  scope: Scoped;
  onChange: (s: Scoped) => void;
  cashier?: boolean;
  register?: boolean;
}) {
  const { t } = useT();
  const f = useContext(FiltersContext);
  const registers = f.registers.filter((r) => scope.store_id == null || r.store_id === scope.store_id);
  const num = (v: string) => (v ? Number(v) : null);
  return (
    <>
      {f.stores.length > 1 && (
        <select aria-label={t("store")} value={scope.store_id ?? ""} onChange={(e) => onChange({ ...scope, store_id: num(e.target.value), register_id: null })}>
          <option value="">{t("till_all_stores")}</option>
          {f.stores.map((s) => (
            <option key={s.id} value={s.id}>{s.name}</option>
          ))}
        </select>
      )}
      {register && registers.length > 1 && (
        <select aria-label={t("till_register")} value={scope.register_id ?? ""} onChange={(e) => onChange({ ...scope, register_id: num(e.target.value) })}>
          <option value="">{t("till_all_registers")}</option>
          {registers.map((r) => (
            <option key={r.id} value={r.id}>{r.name}</option>
          ))}
        </select>
      )}
      {cashier && f.cashiers.length > 1 && (
        <select aria-label={t("till_cashier")} value={scope.user_id ?? ""} onChange={(e) => onChange({ ...scope, user_id: num(e.target.value) })}>
          <option value="">{t("rep_all_cashiers")}</option>
          {f.cashiers.map((c) => (
            <option key={c.id} value={c.id}>{c.name}</option>
          ))}
        </select>
      )}
    </>
  );
}

// Loads `fetch()` again whenever `deps` change; keeps the previous data while loading.
export function useLoad<T>(fetch: () => Promise<T>, deps: unknown[]) {
  const { err } = useT();
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    let live = true;
    setLoading(true);
    fetch().then(
      (d) => live && (setData(d), setError(""), setLoading(false)),
      (e) => live && (setError(err(e)), setLoading(false)),
    );
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, tick]);
  return { data, error, loading, reload: () => setTick((n) => n + 1) };
}

export function Segmented<T extends string>({ value, items, onChange }: { value: T; items: { id: T; label: string }[]; onChange: (v: T) => void }) {
  return (
    <div className="segmented" role="tablist">
      {items.map((i) => (
        <button key={i.id} role="tab" aria-selected={value === i.id} className={value === i.id ? "active" : ""} onClick={() => onChange(i.id)}>
          {i.label}
        </button>
      ))}
    </div>
  );
}

// ---------- small inline icons (outline, 24 px grid) ----------

const ICONS = {
  print: "M7 9V3h10v6M7 17H5a2 2 0 0 1-2-2v-4a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2h-2M7 14h10v7H7z",
  download: "M12 3v12M7 10l5 5 5-5M4 19h16",
  back: "M15 6l-6 6 6 6",
  up: "M12 19V5M6 11l6-6 6 6",
  down: "M12 5v14M6 13l6 6 6-6",
  refresh: "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7",
};
export function RIcon({ name, size = 18 }: { name: keyof typeof ICONS; size?: number }) {
  return (
    <svg className={`icon rp-icon-${name}`} width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor"
      strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={ICONS[name]} />
    </svg>
  );
}

// ---------- KPI ----------

export function Delta({ cur, prev, label, invert }: { cur: number; prev: number | null | undefined; label: string; invert?: boolean }) {
  if (prev == null) return null;
  if (!prev) return null;
  const d = ((cur - prev) / Math.abs(prev)) * 100;
  const good = invert ? d <= 0 : d >= 0;
  return (
    <span className="rp-delta">
      <span className={`badge ${Math.abs(d) < 0.05 ? "off" : good ? "ok" : "danger"}`}>
        {`⁦${d > 0 ? "+" : ""}${d.toLocaleString("fr-FR", { maximumFractionDigits: Math.abs(d) < 10 ? 1 : 0 })} %⁩`}
      </span>
      <span className="muted">{label}</span>
    </span>
  );
}

export function Kpi({ label, value, sub, tone, children }: { label: string; value: ReactNode; sub?: ReactNode; tone?: "warn" | "danger" | "ok"; children?: ReactNode }) {
  return (
    <div className={`card rp-kpi${tone ? ` tone-${tone}` : ""}`}>
      <span className="rp-kpi-label">{label}</span>
      <strong className="rp-kpi-value">{value}</strong>
      {sub && <span className="rp-kpi-sub muted">{sub}</span>}
      {children && <div className="rp-kpi-deltas">{children}</div>}
    </div>
  );
}

// ---------- sortable header ----------

export type Sort<K extends string> = { key: K; desc: boolean };
export function SortTh<K extends string>({ k, sort, onSort, children, num }: { k: K; sort: Sort<K>; onSort: (s: Sort<K>) => void; children: ReactNode; num?: boolean }) {
  const on = sort.key === k;
  return (
    <th className={num ? "num" : ""} aria-sort={on ? (sort.desc ? "descending" : "ascending") : "none"}>
      <button className={`rp-sort${on ? " on" : ""}`} onClick={() => onSort({ key: k, desc: on ? !sort.desc : true })}>
        {children}
        <RIcon name={on && !sort.desc ? "up" : "down"} size={13} />
      </button>
    </th>
  );
}

// ---------- A4 printing ----------

// Prints one A4 document: the shell is hidden and only the document is laid out (see reports.css).
export function usePrinter() {
  const [node, setNode] = useState<ReactNode>(null);
  useEffect(() => {
    if (!node) return;
    const style = document.createElement("style");
    style.textContent = "@page { size: A4 portrait; margin: 12mm 11mm 14mm; }";
    document.head.appendChild(style);
    const root = document.documentElement;
    root.classList.add("rp-printing");
    const end = () => {
      root.classList.remove("rp-printing");
      style.remove();
      setNode(null);
    };
    window.addEventListener("afterprint", end, { once: true });
    const timer = setTimeout(() => window.print(), 80);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("afterprint", end);
      root.classList.remove("rp-printing");
      style.remove();
    };
  }, [node]);
  return {
    print: (doc: ReactNode) => setNode(doc),
    portal: node ? createPortal(<div className="rp-print-root">{node}</div>, document.body) : null,
  };
}

export function PrintButton({ onClick, label }: { onClick: () => void; label?: string }) {
  const { t } = useT();
  return (
    <button onClick={onClick}>
      <RIcon name="print" /> {label ?? t("rep_print")}
    </button>
  );
}

export function CsvButton({ onClick }: { onClick: () => void }) {
  const { t } = useT();
  return (
    <button onClick={onClick}>
      <RIcon name="download" /> {t("rep_export_csv")}
    </button>
  );
}

// ---------- A4 document ----------

export function DocHeader({ company, title, subtitle, scope }: { company: Company; title: string; subtitle?: string; scope?: Scope | null }) {
  const { t } = useT();
  const ids = (["nif", "rc", "nis", "ai"] as const).filter((k) => company[k]);
  const where = [scope?.store, scope?.register && `${t("till_register")} : ${scope.register}`, scope?.cashier && `${t("till_cashier")} : ${scope.cashier}`]
    .filter(Boolean)
    .join(" · ");
  return (
    <header className="rp-doc-head">
      <div className="rp-doc-company">
        <strong>{company.name || "—"}</strong>
        {(company.legal_form || company.capital) && (
          <span>
            {company.legal_form}
            {company.capital ? ` — ${t("rep_capital")} : ${company.capital}` : ""}
          </span>
        )}
        {company.address && <span>{company.address}</span>}
        {(company.phone || company.email) && <span>{[company.phone, company.email].filter(Boolean).join(" · ")}</span>}
        {ids.length > 0 && (
          <span className="rp-doc-ids">
            {ids.map((k) => (
              <span key={k}>
                {t(`till_${k}`)} : <bdi>{company[k]}</bdi>
              </span>
            ))}
          </span>
        )}
      </div>
      <div className="rp-doc-title">
        <h1>{title}</h1>
        {subtitle && <span>{subtitle}</span>}
        {where && <span>{where}</span>}
        <span className="rp-doc-printed">{t("rep_printed_on", { date: fmtDay(today()) })}</span>
      </div>
    </header>
  );
}

export function periodText(t: (k: Key, v?: Record<string, string | number>) => string, from: string, to: string) {
  return from === to ? t("rep_on_day", { day: fmtDay(from) }) : t("rep_from_to", { from: fmtDay(from), to: fmtDay(to) });
}

export function Signature({ labels }: { labels: string[] }) {
  return (
    <div className="rp-sign">
      {labels.map((l) => (
        <div key={l} className="rp-sign-box">
          <span>{l}</span>
        </div>
      ))}
    </div>
  );
}

// Label / amount lines of a statement.
export function Lines({ rows }: { rows: ([string, ReactNode] | [string, ReactNode, "strong" | "sub" | "total"])[] }) {
  return (
    <table className="rp-lines">
      <tbody>
        {rows.map(([label, value, kind], i) => (
          <tr key={i} className={kind ? `rp-l-${kind}` : ""}>
            <td>{label}</td>
            <td className="num">{value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export const m = money;
// An amount without the currency, for wide A4 tables whose header says "DA".
export const da = (c: number) => `\u2066${(c / 100).toLocaleString("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}\u2069`;
// A deducted amount: the sign stays inside the left-to-right run, so Arabic pages show "-140,00 DA".
export const minus = (c: number) => (c ? money(-c) : money(0));
