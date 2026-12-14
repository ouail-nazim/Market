import { ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { api, Company } from "../../api";
import { AgedReport, CustomerRow, Invoice, Statement } from "../../api/customers";
import { dayText } from "../../api/serial";
import { Key, Lang, LangContext, money, useT } from "../../i18n";
import { dateText, entryKey, methodKey } from "./common";

// A4 documents print from their own frame: the app's styles and the till's 80 mm rules never mix with them.
// Paper is always black on white, whatever the theme.
const PAPER_CSS = `
@page { size: A4; margin: 14mm 12mm; }
:root { --ink: #111; --soft: #555; --line: #bbb; --fill: #f1f1f1; }
* { box-sizing: border-box; }
body { margin: 0; color: var(--ink); background: #fff; font: 10.5pt/1.4 "Inter Variable", "Noto Sans Arabic Variable", "Segoe UI", Tahoma, sans-serif; }
h1 { margin: 0 0 4px; font-size: 17pt; }
.top { display: flex; justify-content: space-between; gap: 24px; align-items: stretch; margin-bottom: 16px; }
.box { border: 1px solid var(--line); border-radius: 6px; padding: 10px 12px; width: 48%; }
.box strong { font-size: 12pt; }
.soft { color: var(--soft); }
.meta { display: flex; flex-wrap: wrap; gap: 4px 24px; margin: 8px 0 12px; }
table { width: 100%; border-collapse: collapse; font-size: 9.5pt; }
th, td { padding: 5px 6px; border-bottom: 1px solid var(--line); text-align: start; vertical-align: top; }
th { background: var(--fill); font-size: 8.5pt; text-transform: uppercase; letter-spacing: 0.03em; }
.num { text-align: end; white-space: nowrap; font-variant-numeric: tabular-nums; }
tfoot td { font-weight: 700; border-bottom: none; border-top: 2px solid var(--ink); }
tr { page-break-inside: avoid; }
.totals { margin-top: 12px; margin-inline-start: auto; width: 52%; }
.totals td { border-bottom: 1px solid var(--line); }
.totals tr.strong td { font-weight: 700; font-size: 11pt; border-top: 2px solid var(--ink); border-bottom: none; }
.words { margin-top: 14px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 6px; }
.due { margin-top: 14px; display: flex; justify-content: flex-end; gap: 16px; font-size: 13pt; font-weight: 700; }
.sign { margin-top: 30px; display: flex; justify-content: space-between; gap: 24px; }
.sign div { width: 45%; border-top: 1px solid var(--line); padding-top: 6px; min-height: 70px; }
.foot { margin-top: 18px; font-size: 8pt; color: var(--soft); }
`;

// css: page rules of another paper (shelf labels); A4 documents by default.
export async function printPaper(lang: Lang, paper: ReactNode, css = PAPER_CSS) {
  const frame = document.createElement("iframe");
  frame.setAttribute("aria-hidden", "true");
  frame.style.cssText = "position:fixed;width:0;height:0;border:0;inset-inline-start:-10000px";
  document.body.appendChild(frame);
  const doc = frame.contentDocument!;
  doc.open();
  doc.write(
    `<!doctype html><html lang="${lang}" dir="${lang === "ar" ? "rtl" : "ltr"}"><head><meta charset="utf-8"><style>${css}</style></head><body><div id="paper"></div></body></html>`,
  );
  doc.close();
  const root = createRoot(doc.getElementById("paper")!);
  flushSync(() => root.render(<LangContext.Provider value={lang}>{paper}</LangContext.Provider>));
  await new Promise((r) => setTimeout(r, 150));
  frame.contentWindow!.focus();
  frame.contentWindow!.print();
  setTimeout(() => {
    root.unmount();
    frame.remove();
  }, 1000);
}

export const company = (): Promise<Company | null> => api.getCompany().catch(() => null);

type Ids = { nif?: string | null; rc?: string | null; nis?: string | null; ai?: string | null };

function IdLines({ x }: { x: Ids }) {
  const { t } = useT();
  const ids = (["rc", "nif", "nis", "ai"] as const).filter((k) => x[k]);
  return (
    <>
      {ids.map((k) => (
        <div key={k}>
          {t(`cli_${k}` as Key)} : <bdi dir="ltr">{x[k]}</bdi>
        </div>
      ))}
    </>
  );
}

function CompanyBox({ c }: { c: Company | null }) {
  const { t } = useT();
  if (!c) return <div className="box" />;
  return (
    <div className="box">
      <strong>
        {c.name}
        {c.legal_form ? ` ${c.legal_form}` : ""}
      </strong>
      {c.capital && <div className="soft">{t("cli_capital", { x: c.capital.replace(/\s*(DA|DZD|دج)\.?\s*$/i, "") })}</div>}
      {c.address && <div>{c.address}</div>}
      {(c.phone || c.email) && <div><bdi dir="ltr">{[c.phone, c.email].filter(Boolean).join(" · ")}</bdi></div>}
      <IdLines x={c} />
    </div>
  );
}

function CustomerBox({ c }: { c: CustomerRow }) {
  const { t } = useT();
  return (
    <div className="box">
      <div className="soft">{t("customer")}</div>
      <strong>{c.name}</strong>
      {c.address && <div>{c.address}</div>}
      {c.phone && <div><bdi dir="ltr">{c.phone}</bdi></div>}
      <IdLines x={c} />
    </div>
  );
}

const nowText = () => new Date().toLocaleString("sv-SE").slice(0, 16);

export function StatementPaper({ s, c }: { s: Statement; c: Company | null }) {
  const { t, lang } = useT();
  return (
    <>
      <div className="top">
        <CompanyBox c={c} />
        <CustomerBox c={s.customer} />
      </div>
      <h1>{t("cli_statement_title")}</h1>
      <div className="meta">
        <span>
          {s.from || s.to
            ? `${s.from ? `${t("cli_from")} ${dateText(lang, s.from)}` : ""} ${s.to ? `${t("cli_to")} ${dateText(lang, s.to)}` : ""}`
            : t("cli_period_all")}
        </span>
      </div>
      <table>
        <thead>
          <tr>
            <th>{t("cli_date")}</th>
            <th>{t("cli_operation")}</th>
            <th className="num">{t("cli_debit")}</th>
            <th className="num">{t("cli_credit_col")}</th>
            <th className="num">{t("cli_running")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td></td>
            <td>
              <strong>{t("cli_opening_row")}</strong>
            </td>
            <td></td>
            <td></td>
            <td className="num">
              <strong>{money(s.opening)}</strong>
            </td>
          </tr>
          {s.entries.map((e) => (
            <tr key={e.id}>
              <td>{dateText(lang, e.date)}</td>
              <td>
                {t(entryKey(e.kind))}
                {e.sale_id ? ` · ${t("cli_ticket_n", { id: e.sale_id })}` : ""}
                {e.method ? ` · ${t(methodKey(e.method))}` : ""}
                {e.note ? ` · ${e.note}` : ""}
              </td>
              <td className="num">{e.amount > 0 ? money(e.amount) : ""}</td>
              <td className="num">{e.amount < 0 ? money(-e.amount) : ""}</td>
              <td className="num">{money(e.balance)}</td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td colSpan={2}>{t("cli_period_total")}</td>
            <td className="num">{money(s.debit)}</td>
            <td className="num">{money(s.credit)}</td>
            <td className="num">{money(s.closing)}</td>
          </tr>
        </tfoot>
      </table>
      <div className="due">
        <span>{s.closing < 0 ? t("cli_advance") : t("cli_still_due")}</span>
        <span>{money(Math.abs(s.closing))}</span>
      </div>
      <div className="sign">
        <div>{t("cli_customer_sign")}</div>
        <div>{t("cli_shop_sign")}</div>
      </div>
      <p className="foot">{t("cli_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}

export const invoiceNumber = (inv: { number: number; date: string }) => `${inv.date.slice(0, 4)}/${String(inv.number).padStart(5, "0")}`;

const ht = (ttc: number, rate: number) => Math.round((ttc * 100) / (100 + rate));

export function InvoicePaper({ inv }: { inv: Invoice }) {
  const { t, lang } = useT();
  const tk = inv.ticket;
  const base = tk.tva.reduce((s, r) => s + r.base, 0);
  const tva = tk.tva.reduce((s, r) => s + r.tva, 0);
  const goods = tk.tva.reduce((s, r) => s + r.total, 0);
  const qtyText = (q: number) => (Number.isInteger(q) ? String(q) : q.toFixed(3));
  return (
    <>
      <div className="top">
        <CompanyBox c={inv.company} />
        <CustomerBox c={inv.customer} />
      </div>
      <h1>{t(inv.credit_of ? "cli_credit_note_title" : "cli_invoice_title", { n: invoiceNumber(inv) })}</h1>
      <div className="meta">
        <span>{t("cli_invoice_date", { d: dateText(lang, inv.date) })}</span>
        {inv.credit_of && <strong>{t("cli_credit_note_of", { n: invoiceNumber(inv.credit_of), d: dateText(lang, inv.credit_of.date) })}</strong>}
        <span>{t("cli_invoice_ticket", { id: tk.id, d: dateText(lang, tk.date, true) })}</span>
        {tk.store && <span>{tk.store}</span>}
      </div>
      <table>
        <thead>
          <tr>
            <th>#</th>
            <th>{t("cli_designation")}</th>
            <th className="num">{t("qty")}</th>
            <th className="num">{t("cli_unit_ht")}</th>
            <th className="num">{t("cli_discount_ht")}</th>
            <th className="num">{t("cli_tva_rate")}</th>
            <th className="num">{t("cli_amount_ht")}</th>
          </tr>
        </thead>
        <tbody>
          {tk.lines.map((l, i) => (
            <tr key={l.id}>
              <td>{i + 1}</td>
              <td>
                {(lang === "ar" && l.name_ar) || l.name}
                {l.promotion ? <div className="soft">{l.promotion}</div> : null}
                {l.serials?.map((s) => (
                  <div key={s.code} className="soft">
                    {t("ser_imei", { x: s.code })}
                    {s.warranty_until ? ` · ${t("ser_warranty_until", { d: dayText(s.warranty_until) })}` : ""}
                  </div>
                ))}
              </td>
              <td className="num">{qtyText(l.qty)}</td>
              <td className="num">{money(ht(l.unit_price, l.tva_rate))}</td>
              <td className="num">{l.discount + (l.promo_discount ?? 0) ? money(ht(l.discount + (l.promo_discount ?? 0), l.tva_rate)) : ""}</td>
              <td className="num">{l.tva_rate} %</td>
              <td className="num">{money(ht(l.total, l.tva_rate))}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <table className="totals">
        <tbody>
          {tk.discount > 0 && (
            <tr>
              <td>{t("cli_ticket_discount_ttc")}</td>
              <td className="num">− {money(tk.discount)}</td>
            </tr>
          )}
          {tk.tva.map((r) => (
            <tr key={r.rate}>
              <td>{t("cli_tva_line", { rate: r.rate, base: money(r.base) })}</td>
              <td className="num">{money(r.tva)}</td>
            </tr>
          ))}
          <tr>
            <td>{t("cli_total_ht")}</td>
            <td className="num">{money(base)}</td>
          </tr>
          <tr>
            <td>{t("cli_total_tva")}</td>
            <td className="num">{money(tva)}</td>
          </tr>
          <tr>
            <td>{t("cli_total_ttc")}</td>
            <td className="num">{money(goods)}</td>
          </tr>
          {tk.stamp_duty > 0 && (
            <tr>
              <td>{t("cli_stamp_duty")}</td>
              <td className="num">{money(tk.stamp_duty)}</td>
            </tr>
          )}
          <tr className="strong">
            <td>{t(inv.credit_of ? "cli_net_to_refund" : "cli_net_to_pay")}</td>
            <td className="num">{money(tk.total)}</td>
          </tr>
        </tbody>
      </table>
      <p className="words">
        {t(inv.credit_of ? "cli_credit_words_intro" : "cli_words_intro")} <strong>{lang === "ar" ? inv.total_words_ar : inv.total_words}</strong>
      </p>
      <div className="meta">
        <span>
          {t(inv.credit_of ? "cli_refunded_by" : "cli_paid_by")} : {tk.payments.map((p) => `${t(methodKey(p.method))} ${money(inv.credit_of ? -p.amount : p.amount)}`).join(" · ")}
        </span>
      </div>
      <div className="sign">
        <div>{t("cli_customer_sign")}</div>
        <div>{t("cli_stamp_sign")}</div>
      </div>
      <p className="foot">{t("cli_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}

export function AgedPaper({ r, c }: { r: AgedReport; c: Company | null }) {
  const { t, lang } = useT();
  return (
    <>
      <div className="top">
        <CompanyBox c={c} />
      </div>
      <h1>{t("cli_aged_title")}</h1>
      <div className="meta">
        <span>{t("cli_as_of", { d: dateText(lang, nowText()) })}</span>
      </div>
      <table>
        <thead>
          <tr>
            <th>{t("customer")}</th>
            <th>{t("phone")}</th>
            <th className="num">{t("cli_d0_30")}</th>
            <th className="num">{t("cli_d31_60")}</th>
            <th className="num">{t("cli_d60")}</th>
            <th className="num">{t("cli_owes")}</th>
          </tr>
        </thead>
        <tbody>
          {r.rows.map((a) => (
            <tr key={a.id}>
              <td>{a.name}</td>
              <td><bdi dir="ltr">{a.phone}</bdi></td>
              <td className="num">{a.d0_30 ? money(a.d0_30) : ""}</td>
              <td className="num">{a.d31_60 ? money(a.d31_60) : ""}</td>
              <td className="num">{a.d60 ? money(a.d60) : ""}</td>
              <td className="num">{money(a.balance)}</td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td colSpan={2}>{t("total")}</td>
            <td className="num">{money(r.d0_30)}</td>
            <td className="num">{money(r.d31_60)}</td>
            <td className="num">{money(r.d60)}</td>
            <td className="num">{money(r.total)}</td>
          </tr>
        </tfoot>
      </table>
      <p className="foot">{t("cli_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}
