import { KeyboardEvent, RefObject, useEffect, useState } from "react";
import { StockLevel, stockApi } from "../../api/stock";
import { Key, Lang, useT } from "../../i18n";

// Isolated left-to-right run, like money(), so "-2,5" keeps its sign in Arabic pages.
export function qty(n: number | null | undefined) {
  if (n === null || n === undefined) return "";
  return `⁦${n.toLocaleString("fr-FR", { maximumFractionDigits: 3 })}⁩`;
}

export function toQty(s: string) {
  const n = Number(s.replace(/\s/g, "").replace(",", "."));
  return Number.isFinite(n) ? n : NaN;
}

export function label(lang: Lang, p: { name: string; name_ar?: string | null }) {
  return lang === "ar" && p.name_ar ? p.name_ar : p.name;
}

export function useLabels() {
  const { t } = useT();
  return {
    state: (s: string) => t(`stk_state_${s}` as Key),
    reason: (r: string) => {
      const k = `stk_reason_${r}` as Key;
      const v = t(k);
      return v === k ? r : v;
    },
  };
}

export function StateBadge({ state }: { state: string }) {
  const { state: text } = useLabels();
  return <span className={`badge state-${state}`}>{text(state)}</span>;
}

// A picked article; qty is undefined while a blind count hides it.
export type Picked = Omit<StockLevel, "qty"> & { qty: number | undefined };

// Typing searches the articles; Enter sends the text to onScan when given (barcode, carton barcode).
export function ProductSearch({
  onPick,
  onScan,
  placeholder,
  autoFocus,
  inputRef,
  hideQty,
}: {
  onPick: (p: Picked) => void;
  onScan?: (code: string) => Promise<void>;
  placeholder?: string;
  autoFocus?: boolean;
  inputRef?: RefObject<HTMLInputElement | null>;
  // Blind count: the stock quantity is not shown.
  hideQty?: boolean;
}) {
  const { t, lang } = useT();
  const [text, setText] = useState("");
  const [found, setFound] = useState<StockLevel[]>([]);

  useEffect(() => {
    const q = text.trim();
    if (q.length < 2) return setFound([]);
    let live = true;
    const timer = setTimeout(() => stockApi.levels(q).then((l) => live && setFound(l.slice(0, 20)), () => {}), 200);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [text]);

  function pick(p: StockLevel) {
    setText("");
    setFound([]);
    onPick({ ...p, qty: p.qty ?? undefined });
  }

  async function onKey(e: KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Escape") setText("");
    if (e.key !== "Enter" || !text.trim()) return;
    e.preventDefault();
    if (onScan) {
      const code = text.trim();
      setText("");
      setFound([]);
      await onScan(code);
    } else if (found.length) {
      pick(found[0]);
    }
  }

  return (
    <div className="search-box">
      <input
        ref={inputRef}
        value={text}
        autoFocus={autoFocus}
        placeholder={placeholder ?? (onScan ? t("stk_scan_hint") : t("stk_search_product"))}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onKey}
      />
      {found.length > 0 && (
        <ul className="results">
          {found.map((p) => (
            <li key={p.product_id} onClick={() => pick(p)}>
              <span>{label(lang, p)}</span>
              <span className="muted">{p.barcode}</span>
              <span className="muted">{hideQty ? "" : qty(p.qty)}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function downloadCsv(name: string, rows: (string | number | null)[][]) {
  const text = rows
    .map((r) => r.map((c) => `"${String(c ?? "").replace(/"/g, '""')}"`).join(";"))
    .join("\r\n");
  // BOM so that Excel reads the accents and the Arabic names.
  const url = URL.createObjectURL(new Blob(["﻿" + text], { type: "text/csv;charset=utf-8" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

// A short name for the device that sends a count: kept on this device.
export function deviceName() {
  let id = localStorage.getItem("device_id");
  if (!id) {
    id = Math.random().toString(16).slice(2, 6).toUpperCase();
    localStorage.setItem("device_id", id);
  }
  const ua = navigator.userAgent;
  const kind = /iPhone|iPad/.test(ua) ? "iPhone" : /Android/.test(ua) ? "Android" : /Windows/.test(ua) ? "Windows" : /Mac/.test(ua) ? "Mac" : "PC";
  return `${kind} ${id}`;
}
