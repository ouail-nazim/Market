import { useEffect, useState } from "react";
import { api } from "../../api";
import { Company, reportsApi, ZakatInput, ZakatResult, ZakatRow } from "../../api/reports";
import { Key, money, toCentimes, useT } from "../../i18n";
import { addDays, DocHeader, fmtDay, Lines, PrintButton, RIcon, Signature, today, useLoad, usePrinter, minus } from "./common";

const GRAMS = 85;
type Field = "stock_value" | "cash" | "bank" | "receivables" | "other_assets" | "supplier_debts" | "other_debts";
const ASSETS: { k: Field; label: Key; hint: Key }[] = [
  { k: "stock_value", label: "rep_z_stock", hint: "rep_z_stock_hint" },
  { k: "cash", label: "rep_z_cash", hint: "rep_z_cash_hint" },
  { k: "bank", label: "rep_z_bank", hint: "rep_z_bank_hint" },
  { k: "receivables", label: "rep_z_receivables", hint: "rep_z_receivables_hint" },
  { k: "other_assets", label: "rep_z_other_assets", hint: "rep_z_other_assets_hint" },
];
const DEBTS: { k: Field; label: Key; hint: Key }[] = [
  { k: "supplier_debts", label: "rep_z_supplier_debts", hint: "rep_z_supplier_debts_hint" },
  { k: "other_debts", label: "rep_z_other_debts", hint: "rep_z_other_debts_hint" },
];

type Form = { date: string; gold_price: string; note: string } & Record<Field, string>;
const field = (c: number | undefined) => (c ? String(c / 100).replace(".", ",") : "");
const EMPTY: Form = {
  date: today(), gold_price: "", note: "", stock_value: "", cash: "", bank: "", receivables: "", other_assets: "", supplier_debts: "", other_debts: "",
};

function toInput(f: Form): ZakatInput {
  return {
    date: f.date, gold_price: toCentimes(f.gold_price), stock_value: toCentimes(f.stock_value), cash: toCentimes(f.cash),
    bank: toCentimes(f.bank), receivables: toCentimes(f.receivables), other_assets: toCentimes(f.other_assets),
    supplier_debts: toCentimes(f.supplier_debts), other_debts: toCentimes(f.other_debts), note: f.note.trim() || null,
  };
}

// Same rule as the server (reports::zakat_compute): 2.5 % of the net when it reaches 85 g of gold.
// Hijri date (Umm al-Qura calendar of the browser), e.g. "3 joumada II 1448".
export function hijri(day: string, lang: string) {
  const [y, m, d] = day.split("-").map(Number);
  if (!y || !m || !d) return "";
  try {
    return new Date(y, m - 1, d, 12).toLocaleDateString(`${lang === "ar" ? "ar-DZ" : "fr-FR"}-u-ca-islamic-umalqura-nu-latn`, {
      day: "numeric", month: "long", year: "numeric",
    });
  } catch {
    return "";
  }
}

// Same Hijri day one lunar year later (354 or 355 days): the date of the next zakat.
export function nextHawl(day: string) {
  const parts = (s: string) => {
    const [y, m, d] = s.split("-").map(Number);
    const f = new Intl.DateTimeFormat("en-u-ca-islamic-umalqura-nu-latn", { day: "numeric", month: "numeric", year: "numeric" });
    const p = f.formatToParts(new Date(y, m - 1, d, 12));
    const n = (k: string) => Number(p.find((x) => x.type === k)?.value.replace(/\D/g, ""));
    return { y: n("year"), m: n("month"), d: n("day") };
  };
  try {
    const h = parts(day);
    for (let n = 352; n <= 358; n++) {
      const next = addDays(day, n);
      const x = parts(next);
      if (x.y === h.y + 1 && x.m === h.m && x.d >= h.d) return next;
    }
  } catch {
    // No Hijri calendar in this browser: one lunar year is about 354 days.
  }
  return addDays(day, 354);
}

export function compute(i: ZakatInput): ZakatResult {
  const nissab = i.gold_price * GRAMS;
  const assets = i.stock_value + i.cash + i.bank + i.receivables + i.other_assets;
  const debts = i.supplier_debts + i.other_debts;
  const net = assets - debts;
  const reached = i.gold_price > 0 && net > 0 && net >= nissab;
  return { nissab, assets, debts, net, reached, due: reached ? Math.floor((net * 25 + 500) / 1000) : 0 };
}

export default function Zakat() {
  const { t, err, lang } = useT();
  const [form, setForm] = useState<Form>(EMPTY);
  const [saleValue, setSaleValue] = useState(0);
  const [savedId, setSavedId] = useState<number | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [company, setCompany] = useState<Company>({});
  const history = useLoad(() => reportsApi.zakatList(), []);
  const printer = usePrinter();
  const input = toInput(form);
  const r = compute(input);

  const prefill = () =>
    reportsApi.zakatPrefill().then(
      (p) => {
        setSavedId(null);
        setSaleValue(p.stock_value_sale ?? 0);
        setForm((f) => ({
          ...f, date: p.date ?? f.date, gold_price: f.gold_price || field(p.gold_price), stock_value: field(p.stock_value), cash: field(p.cash),
          receivables: field(p.receivables), supplier_debts: field(p.supplier_debts), other_debts: field(p.other_debts),
        }));
      },
      (e) => setMsg({ ok: false, text: err(e) }),
    );
  useEffect(() => {
    prefill();
    api.getCompany().then((c) => setCompany(c), () => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const set = (k: keyof Form, v: string) => {
    setSavedId(null);
    setForm((f) => ({ ...f, [k]: v }));
  };
  const save = () =>
    reportsApi.zakatSave(input).then(
      (id) => {
        setSavedId(id);
        setMsg({ ok: true, text: t("rep_z_saved") });
        history.reload();
      },
      (e) => setMsg({ ok: false, text: err(e) }),
    );
  const load = (z: ZakatRow) => {
    setForm({
      date: z.date, gold_price: field(z.gold_price), note: z.note ?? "", stock_value: field(z.stock_value), cash: field(z.cash), bank: field(z.bank),
      receivables: field(z.receivables), other_assets: field(z.other_assets), supplier_debts: field(z.supplier_debts), other_debts: field(z.other_debts),
    });
    setSavedId(z.id);
    setMsg(null);
    window.scrollTo?.(0, 0);
  };

  const amount = (f: { k: Field; label: Key; hint: Key }) => (
    <label key={f.k}>
      {t(f.label)}
      <input inputMode="decimal" value={form[f.k]} placeholder="0" onChange={(e) => set(f.k, e.target.value)} />
      <small className="rp-hint muted">{t(f.hint)}</small>
      {f.k === "stock_value" && saleValue > 0 && (
        <small className="rp-hint muted">
          {t("rep_z_stock_sale", { value: money(saleValue) })}{" "}
          <button type="button" className="ghost small" onClick={() => set("stock_value", field(saleValue))}>{t("rep_z_use")}</button>
        </small>
      )}
    </label>
  );
  const last = history.data?.[0];

  return (
    <div className="page rp-zakat">
      <section className="card rp-zakat-intro">
        <h2>{t("rep_z_title")}</h2>
        <p>{t("rep_z_intro_1")}</p>
        <p>{t("rep_z_intro_2")}</p>
        <p className="muted">{t("rep_z_intro_3")}</p>
      </section>
      {msg && <p className={`msg ${msg.ok ? "ok" : "error"}`}>{msg.text}</p>}
      <div className="rp-zakat-grid">
        <section className="card">
          <div className="form">
            <label>
              {t("rep_z_date")}
              <input type="date" value={form.date} onChange={(e) => set("date", e.target.value)} />
              {hijri(form.date, lang) && <small className="rp-hint muted">{t("rep_z_hijri", { date: hijri(form.date, lang) })}</small>}
            </label>
            <label>
              {t("rep_z_gold_price")}
              <input inputMode="decimal" value={form.gold_price} placeholder="0" onChange={(e) => set("gold_price", e.target.value)} />
              <small className="rp-hint muted">{t("rep_z_gold_hint")}</small>
            </label>
          </div>
          <h3 className="rp-zakat-h">{t("rep_z_assets")}</h3>
          <div className="form">{ASSETS.map(amount)}</div>
          <h3 className="rp-zakat-h">{t("rep_z_debts")}</h3>
          <div className="form">{DEBTS.map(amount)}</div>
          <div className="form rp-zakat-note">
            <label>
              {t("rep_z_note")}
              <input value={form.note} onChange={(e) => set("note", e.target.value)} />
            </label>
          </div>
          <div className="form-actions">
            <button className="ghost" onClick={prefill}>
              <RIcon name="refresh" /> {t("rep_z_prefill")}
            </button>
          </div>
        </section>
        <aside className="card rp-zakat-result">
          <h3>{t("rep_z_result")}</h3>
          <Lines rows={[
            [t("rep_z_assets_total"), money(r.assets)],
            [t("rep_z_debts_total"), minus(r.debts)],
            [t("rep_z_net"), money(r.net), "strong"],
            [t("rep_z_nissab", { g: GRAMS }), money(r.nissab), "sub"],
          ]} />
          {input.gold_price <= 0 ? (
            <p className="msg warn">{t("rep_z_need_gold")}</p>
          ) : (
            <div className={`rp-zakat-due${r.reached ? " on" : ""}`}>
              <span>{r.reached ? t("rep_z_due") : t("rep_z_not_due")}</span>
              <strong>{money(r.due)}</strong>
            </div>
          )}
          <div className="rp-actions">
            <button className="primary" onClick={save} disabled={input.gold_price <= 0 || savedId != null}>
              {savedId != null ? t("rep_z_saved_short") : t("save")}
            </button>
            <PrintButton onClick={() => printer.print(<ZakatDoc company={company} input={input} r={r} id={savedId} />)} />
          </div>
        </aside>
      </div>

      <h2 className="rp-title">{t("rep_z_history")}</h2>
      {last && (
        <p className="muted rp-hint">
          {t("rep_z_next", { date: fmtDay(nextHawl(last.date)), hijri: hijri(nextHawl(last.date), lang) })}
        </p>
      )}
      {history.error && <p className="msg error">{history.error}</p>}
      {history.data && history.data.length === 0 && <p className="empty">{t("rep_z_no_history")}</p>}
      {history.data && history.data.length > 0 && (
        <div className="table-wrap">
          <table className="table rp-click">
            <thead>
              <tr>
                <th>{t("rep_z_date")}</th>
                <th>{t("rep_z_hijri_short")}</th>
                <th className="num">{t("rep_z_net")}</th>
                <th className="num">{t("rep_z_nissab_short")}</th>
                <th className="num">{t("rep_z_due_short")}</th>
                <th>{t("rep_z_by")}</th>
                <th>{t("rep_z_note")}</th>
              </tr>
            </thead>
            <tbody>
              {history.data.map((z) => (
                <tr key={z.id} onClick={() => load(z)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && load(z)} className={z.id === savedId ? "rp-selected" : ""}>
                  <td className="nowrap">{fmtDay(z.date)}</td>
                  <td className="nowrap muted">{hijri(z.date, lang)}</td>
                  <td className="num">{money(z.net)}</td>
                  <td className="num">{money(z.nissab)}</td>
                  <td className="num">{z.due ? <strong>{money(z.due)}</strong> : <span className="badge off">{t("rep_z_not_due_short")}</span>}</td>
                  <td>{z.user ?? "—"}</td>
                  <td className="muted">{z.note ?? ""}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {printer.portal}
    </div>
  );
}

function ZakatDoc({ company, input, r, id }: { company: Company; input: ZakatInput; r: ZakatResult; id: number | null }) {
  const { t, lang } = useT();
  return (
    <article className="rp-doc">
      <DocHeader company={company} title={t("rep_z_title")} subtitle={`${t("rep_z_date")} : ${fmtDay(input.date)}${hijri(input.date, lang) ? ` (${hijri(input.date, lang)})` : ""}${id ? ` · N° ${id}` : ""}`} />
      <div className="rp-dcols">
        <section className="rp-dsection">
          <h2>{t("rep_z_assets")}</h2>
          <Lines rows={[
            ...ASSETS.map((a) => [t(a.label), money(input[a.k])] as [string, string]),
            [t("rep_z_assets_total"), money(r.assets), "total"],
          ]} />
        </section>
        <section className="rp-dsection">
          <h2>{t("rep_z_debts")}</h2>
          <Lines rows={[
            ...DEBTS.map((a) => [t(a.label), money(input[a.k])] as [string, string]),
            [t("rep_z_debts_total"), money(r.debts), "total"],
          ]} />
        </section>
      </div>
      <section className="rp-dsection">
        <h2>{t("rep_z_result")}</h2>
        <Lines rows={[
          [t("rep_z_net"), money(r.net), "strong"],
          [t("rep_z_gold_price"), money(input.gold_price)],
          [t("rep_z_nissab", { g: GRAMS }), money(r.nissab)],
          [r.reached ? t("rep_z_due") : t("rep_z_not_due"), money(r.due), "total"],
        ]} />
        {input.note && <p className="rp-dnote">{t("rep_z_note")} : {input.note}</p>}
        <p className="rp-dnote">{t("rep_z_intro_2")}</p>
      </section>
      <Signature labels={[t("rep_manager")]} />
    </article>
  );
}
