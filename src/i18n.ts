import { createContext, useContext } from "react";
import * as admin from "./i18n/admin";
import * as business from "./i18n/business";
import * as catalog from "./i18n/catalog";
import * as core from "./i18n/core";
import * as customers from "./i18n/customers";
import * as devices from "./i18n/device";
import * as purchase from "./i18n/purchase";
import * as reports from "./i18n/reports";
import * as labels from "./i18n/labels";
import * as licence from "./i18n/licence";
import * as sheet from "./i18n/sheet";
import * as serial from "./i18n/serial";
import * as sav from "./i18n/sav";
import * as reservation from "./i18n/reservation";
import * as shop from "./i18n/shop";
import * as station from "./i18n/station";
import * as stock from "./i18n/stock";
import * as till from "./i18n/till";

export type Lang = "fr" | "ar";

const fr = { ...core.fr, ...admin.fr, ...catalog.fr, ...till.fr, ...stock.fr, ...shop.fr, ...purchase.fr, ...reports.fr, ...customers.fr, ...sheet.fr, ...labels.fr, ...serial.fr, ...sav.fr, ...reservation.fr, ...station.fr, ...devices.fr, ...licence.fr, ...business.fr };
type Dict = typeof fr;
const ar: Dict = { ...core.ar, ...admin.ar, ...catalog.ar, ...till.ar, ...stock.ar, ...shop.ar, ...purchase.ar, ...reports.ar, ...customers.ar, ...sheet.ar, ...labels.ar, ...serial.ar, ...sav.ar, ...reservation.ar, ...station.ar, ...devices.ar, ...licence.ar, ...business.ar };

export type Key = keyof Dict;

export function hasKey(k: string): k is Key {
  return k in fr;
}
const dicts: Record<Lang, Dict> = { fr, ar };

export function translate(lang: Lang, key: Key, vars: Record<string, string | number> = {}) {
  return (dicts[lang][key] ?? key).replace(/\{(\w+)\}/g, (_, k) => String(vars[k] ?? ""));
}

// "serial_unknown:356987…": the key is err_serial_unknown, the rest fills {x}.
export function errorText(lang: Lang, e: unknown) {
  const code = String(e);
  const key = `err_${code}` as Key;
  if (key in dicts[lang]) return translate(lang, key);
  const at = code.indexOf(":");
  const head = `err_${code.slice(0, at)}` as Key;
  if (at > 0 && head in dicts[lang]) return translate(lang, head, { x: code.slice(at + 1) });
  return translate(lang, "err_unknown", { msg: code });
}

export const LangContext = createContext<Lang>("fr");

export function useT() {
  const lang = useContext(LangContext);
  return {
    lang,
    t: (key: Key, vars?: Record<string, string | number>) => translate(lang, key, vars),
    err: (e: unknown) => errorText(lang, e),
  };
}

// Amounts travel as centimes (integers); the screen shows dinars.
// Isolated left-to-right run, so Arabic pages keep "75,00 DA" and not "DA 75,00".
export function money(centimes: number) {
  const amount = (centimes / 100).toLocaleString("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  return `\u2066${amount} DA\u2069`;
}

export function toCentimes(dinars: string) {
  const n = Number(dinars.replace(/\s/g, "").replace(",", "."));
  return Number.isFinite(n) ? Math.round(n * 100) : 0;
}
