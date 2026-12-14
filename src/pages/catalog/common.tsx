import { InputHTMLAttributes, useState } from "react";
import { Key, Lang, useT } from "../../i18n";
import { fr as catalogFr } from "../../i18n/catalog";

// Server codes look like "barcode_taken:6130001000014": the key is cat_err_<code>, the rest fills {x}.
export function useCatT() {
  const { t, err, lang } = useT();
  const text = (prefix: string, code: string) => {
    const at = code.indexOf(":");
    const [c, x] = at < 0 ? [code, ""] : [code.slice(0, at), code.slice(at + 1)];
    const k = `${prefix}${c}`;
    return k in catalogFr ? t(k as Key, { x }) : null;
  };
  return {
    t,
    lang,
    catErr: (e: unknown) => text("cat_err_", String(e)) ?? err(e),
    warn: (w: string) => text("cat_warn_", w) ?? w,
  };
}

export function eanBad(code: string) {
  const c = code.trim();
  if (!/^\d{13}$/.test(c)) return false;
  const sum = [...c.slice(0, 12)].reduce((s, d, i) => s + Number(d) * (i % 2 ? 3 : 1), 0);
  return (10 - (sum % 10)) % 10 !== Number(c[12]);
}

const dinars = (c: number | null) => (c === null || c === undefined ? "" : String(c / 100).replace(".", ","));

// Amount typed in dinars, given back in centimes; empty gives null.
export function MoneyInput({
  value,
  onChange,
  ...rest
}: { value: number | null; onChange: (centimes: number | null) => void } & Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "value" | "onChange"
>) {
  const [text, setText] = useState(dinars(value));
  return (
    <input
      inputMode="decimal"
      value={text}
      onChange={(e) => {
        setText(e.target.value);
        const n = Number(e.target.value.replace(/\s/g, "").replace(",", "."));
        onChange(e.target.value.trim() === "" || !Number.isFinite(n) ? null : Math.round(n * 100));
      }}
      {...rest}
    />
  );
}

export function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result).split("base64,")[1] ?? "");
    r.onerror = () => reject(r.error);
    r.readAsDataURL(file);
  });
}

// In Arabic the Arabic name comes first (the French one under it); in French the other way round.
export function twoNames(lang: Lang, r: { name: string; name_ar?: string | null }) {
  const ar = lang === "ar" && !!r.name_ar;
  return { main: ar ? r.name_ar! : r.name, other: ar ? r.name : r.name_ar ?? null, otherDir: (ar ? "ltr" : "rtl") as "ltr" | "rtl" };
}

export function inLang(lang: Lang, fr: string | null | undefined, ar: string | null | undefined) {
  return (lang === "ar" && ar) || fr || "";
}
