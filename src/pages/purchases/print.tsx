import { ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { api, Company } from "../../api";
import { Order, Register, RegisterRow, Statement, SupplierRow } from "../../api/purchase";
import { Receipt } from "../../api/stock";
import { Invoice } from "../stock/invoice";
import { Lang, LangContext, money, useT } from "../../i18n";
import { label, qty } from "../stock/common";
import { dateText, kindText, nowText, pct, termsText } from "./common";

// A4 documents are printed from their own frame, so the app's styles (and the till's 80 mm ticket rules)
// never mix with them. Paper is always black on white, whatever the app theme.
const PAPER_CSS = `
@page { size: A4; margin: 14mm 12mm; }
:root { --ink: #111; --soft: #555; --line: #bbb; --fill: #f1f1f1; }
* { box-sizing: border-box; }
body { margin: 0; color: var(--ink); background: #fff; font: 11pt/1.4 "Inter Variable", "Noto Sans Arabic Variable", "Segoe UI", Tahoma, sans-serif; }
h1 { margin: 0; font-size: 18pt; }
.top { display: flex; justify-content: space-between; gap: 24px; align-items: flex-start; margin-bottom: 18px; }
.box { border: 1px solid var(--line); border-radius: 6px; padding: 10px 12px; min-width: 42%; }
.box strong { font-size: 12.5pt; }
.soft { color: var(--soft); }
.meta { display: flex; flex-wrap: wrap; gap: 4px 24px; margin: 12px 0 14px; }
table { width: 100%; border-collapse: collapse; font-size: 10pt; }
th, td { padding: 5px 6px; border-bottom: 1px solid var(--line); text-align: start; vertical-align: top; }
th { background: var(--fill); font-size: 9pt; text-transform: uppercase; letter-spacing: 0.03em; }
.num { text-align: end; white-space: nowrap; font-variant-numeric: tabular-nums; }
tfoot td { font-weight: 700; border-bottom: none; border-top: 2px solid var(--ink); }
tr { page-break-inside: avoid; }
.note { margin-top: 12px; }
.sign { margin-top: 36px; display: flex; justify-content: space-between; gap: 24px; }
.sign div { width: 45%; border-top: 1px solid var(--line); padding-top: 6px; min-height: 70px; }
.foot { margin-top: 18px; font-size: 8.5pt; color: var(--soft); }
.sum { margin-top: 12px; margin-inline-start: auto; width: 55%; }
.sum div { display: flex; justify-content: space-between; gap: 16px; padding: 3px 0; }
.sum span:last-child { white-space: nowrap; font-variant-numeric: tabular-nums; }
.sum .big { margin-top: 4px; padding-top: 6px; border-top: 2px solid var(--ink); font-size: 13pt; font-weight: 700; }
.sum .gap { color: var(--ink); font-weight: 700; border: 1.5px solid var(--ink); border-radius: 4px; padding: 3px 6px; margin-top: 6px; }
.dense table { font-size: 8.5pt; }
.dense th, .dense td { padding: 4px 4px; }
.two { display: flex; gap: 24px; align-items: flex-start; }
.two > * { flex: 1; }
`;

export async function printPaper(lang: Lang, paper: ReactNode) {
  const frame = document.createElement("iframe");
  frame.setAttribute("aria-hidden", "true");
  frame.style.cssText = "position:fixed;width:0;height:0;border:0;inset-inline-start:-10000px";
  document.body.appendChild(frame);
  const doc = frame.contentDocument!;
  doc.open();
  doc.write(`<!doctype html><html lang="${lang}" dir="${lang === "ar" ? "rtl" : "ltr"}"><head><meta charset="utf-8"><style>${PAPER_CSS}</style></head><body><div id="paper"></div></body></html>`);
  doc.close();
  const root = createRoot(doc.getElementById("paper")!);
  flushSync(() => root.render(<LangContext.Provider value={lang}>{paper}</LangContext.Provider>));
  // Give the fonts a moment, then print; the frame goes away once the dialog is closed.
  await new Promise((r) => setTimeout(r, 150));
  frame.contentWindow!.focus();
  frame.contentWindow!.print();
  setTimeout(() => {
    root.unmount();
    frame.remove();
  }, 1000);
}

export async function company(): Promise<Company | null> {
  return api.getCompany().catch(() => null);
}

function Ids({ x }: { x: { nif?: string | null; rc?: string | null; nis?: string | null; ai?: string | null } }) {
  const { t } = useT();
  const ids = (["nif", "rc", "nis", "ai"] as const).filter((k) => x[k]);
  if (!ids.length) return null;
  // Numbers and RC stay left to right on an Arabic page.
  return (
    <div className="soft">
      {ids.map((k, i) => (
        <span key={k}>
          {i > 0 && " · "}
          {t(`pur_${k}`)} : <bdi dir="ltr">{x[k]}</bdi>
        </span>
      ))}
    </div>
  );
}

export function CompanyBox({ c, store }: { c: Company | null; store: string }) {
  if (!c) return <div className="box"><strong>{store}</strong></div>;
  return (
    <div className="box">
      <strong>{c.name}{c.legal_form ? ` ${c.legal_form}` : ""}</strong>
      {c.address && <div>{c.address}</div>}
      {c.phone && <div><bdi dir="ltr">{c.phone}</bdi></div>}
      <Ids x={c} />
      {store && <div className="soft">{store}</div>}
    </div>
  );
}

function SupplierBox({ s }: { s: SupplierRow }) {
  const { t } = useT();
  return (
    <div className="box">
      <div className="soft">{t("pur_supplier")}</div>
      <strong>{s.name}</strong>
      {(s.address || s.wilaya) && <div>{[s.address, s.wilaya].filter(Boolean).join(" — ")}</div>}
      {(s.phone || s.phone2) && <div><bdi dir="ltr">{[s.phone, s.phone2].filter(Boolean).join(" / ")}</bdi></div>}
      {s.contact && <div>{t("pur_contact")} : {s.contact}</div>}
      <Ids x={s} />
    </div>
  );
}

export function OrderPaper({ o, c, store, by }: { o: Order; c: Company | null; store: string; by: string }) {
  const { t, lang } = useT();
  const total = o.lines.reduce((s, l) => s + Math.round(l.qty * l.unit_price), 0);
  const tva = o.lines.reduce((s, l) => s + Math.round((l.qty * l.unit_price * (l.tva_rate ?? 0)) / 100), 0);
  return (
    <>
      <div className="top">
        <CompanyBox c={c} store={store} />
        <SupplierBox s={o.supplier} />
      </div>
      <h1>{t("pur_order_title")} n° {o.id}</h1>
      <div className="meta">
        <span>{t("stk_date")} : {dateText(lang, o.sent ?? o.created)}</span>
        {o.expected_date && <span>{t("pur_expected_date")} : {dateText(lang, o.expected_date)}</span>}
        <span>{t("pur_terms")} : {termsText(t, o.supplier.payment_days)}</span>
        {by && <span>{t("pur_ordered_by")} : {by}</span>}
      </div>
      <table>
        <thead>
          <tr>
            <th>#</th>
            <th>{t("pur_ref")}</th>
            <th>{t("product")}</th>
            <th>{t("barcode")}</th>
            <th className="num">{t("pur_pack")}</th>
            <th className="num">{t("qty")}</th>
            <th className="num">{t("pur_price_ht")}</th>
            <th className="num">{t("pur_tva")}</th>
            <th className="num">{t("pur_total_ht")}</th>
          </tr>
        </thead>
        <tbody>
          {o.lines.map((l, i) => (
            <tr key={i}>
              <td>{i + 1}</td>
              <td>{l.ref}</td>
              <td>{label(lang, l)}</td>
              <td>{l.barcode}</td>
              <td className="num">{l.pack_qty > 1 ? t("pur_packs", { n: qty(l.qty / l.pack_qty) }) : ""}</td>
              <td className="num">{qty(l.qty)}</td>
              <td className="num">{money(l.unit_price)}</td>
              <td className="num">{l.tva_rate ?? 0} %</td>
              <td className="num">{money(Math.round(l.qty * l.unit_price))}</td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td colSpan={8}>{t("pur_total_ht")}</td>
            <td className="num">{money(total)}</td>
          </tr>
          <tr>
            <td colSpan={8}>{t("pur_tva")}</td>
            <td className="num">{money(tva)}</td>
          </tr>
          <tr>
            <td colSpan={8}>{t("pur_total_ttc")}</td>
            <td className="num">{money(total + tva)}</td>
          </tr>
        </tfoot>
      </table>
      {o.note && <p className="note">{t("stk_note")} : {o.note}</p>}
      <div className="sign">
        <div>{t("pur_ordered_by")}</div>
        <div>{t("pur_signature")}</div>
      </div>
      <p className="foot">{t("pur_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}

export function StatementPaper({ s, c, store }: { s: Statement; c: Company | null; store: string }) {
  const { t, lang } = useT();
  return (
    <>
      <div className="top">
        <CompanyBox c={c} store={store} />
        <SupplierBox s={s.supplier} />
      </div>
      <h1>{t("pur_statement_title")}</h1>
      <div className="meta">
        <span>
          {s.from || s.to
            ? `${s.from ? `${t("pur_from")} ${dateText(lang, s.from)}` : ""} ${s.to ? `${t("pur_to")} ${dateText(lang, s.to)}` : ""}`
            : t("pur_period_all")}
        </span>
        <span>{t("pur_terms")} : {termsText(t, s.supplier.payment_days)}</span>
      </div>
      <table>
        <thead>
          <tr>
            <th>{t("stk_date")}</th>
            <th>{t("pur_label")}</th>
            <th>{t("stk_reference")}</th>
            <th className="num">{t("pur_debit")}</th>
            <th className="num">{t("pur_credit")}</th>
            <th className="num">{t("stk_balance")}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td></td>
            <td><strong>{t("pur_opening")}</strong></td>
            <td></td>
            <td></td>
            <td></td>
            <td className="num"><strong>{money(s.opening)}</strong></td>
          </tr>
          {s.lines.map((l, i) => (
            <tr key={i}>
              <td>{dateText(lang, l.date)}</td>
              <td>{kindText(t, l)}</td>
              <td>{l.ref}</td>
              <td className="num">{l.debit ? money(l.debit) : ""}</td>
              <td className="num">{l.credit ? money(l.credit) : ""}</td>
              <td className="num">{money(l.balance)}</td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td colSpan={3}>{t("pur_closing")}</td>
            <td className="num">{money(s.debit)}</td>
            <td className="num">{money(s.credit)}</td>
            <td className="num">{money(s.closing)}</td>
          </tr>
        </tfoot>
      </table>
      <p className="foot">{t("pur_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}

export function ReceiptPaper({ r, inv, supplier, supplierName, c, store }: {
  r: Receipt; inv: Invoice; supplier: SupplierRow | null; supplierName: string; c: Company | null; store: string;
}) {
  const { t, lang } = useT();
  const done = r.state === "done";
  const old = done && !r.with_tva;
  const taxes = done ? r.taxes : inv.taxes;
  const ttc = done ? r.total : inv.ttc;
  const gap = r.paper_total != null ? r.paper_total - ttc : 0;
  return (
    <>
      <div className="top">
        <CompanyBox c={c} store={store} />
        {supplier ? <SupplierBox s={supplier} /> : (
          <div className="box">
            <div className="soft">{t("pur_supplier")}</div>
            <strong>{supplierName || "—"}</strong>
          </div>
        )}
      </div>
      <h1>{t("pur_receipt_title")} n° {r.id}</h1>
      <div className="meta">
        <span>{t("stk_date")} : {dateText(lang, r.validated ?? r.date, true)}</span>
        {r.invoice_number && <span>{t("pur_invoice_number")} : {r.invoice_number}</span>}
        {r.invoice_date && <span>{t("pur_invoice_date")} : {dateText(lang, r.invoice_date)}</span>}
        {r.reference && <span>{t("pur_delivery_ref")} : {r.reference}</span>}
        {r.order_id && <span>{t("pur_order_n", { n: r.order_id })}</span>}
        <span>{t("stk_status")} : {t(`stk_state_${r.state}`)}</span>
      </div>
      <div className="dense">
        <table>
          <thead>
            <tr>
              <th>#</th>
              <th>{t("product")}</th>
              <th className="num">{t("qty")}</th>
              <th className="num">{t("pur_free")}</th>
              <th className="num">{t("pur_price_ht")}</th>
              <th className="num">{t("pur_line_discount")}</th>
              <th className="num">{t("pur_tva")}</th>
              <th className="num">{t("pur_total_ht")}</th>
              <th className="num">{t("pur_real_cost")}</th>
            </tr>
          </thead>
          <tbody>
            {r.lines.filter((l) => l.qty > 0 || l.free_qty > 0).map((l, i) => (
              <tr key={i}>
                <td>{i + 1}</td>
                <td>
                  {label(lang, l)}
                  {(l.barcode || l.lot_code) && <div className="soft">{[l.barcode, l.lot_code && `${t("stk_lot")} ${l.lot_code}`].filter(Boolean).join(" · ")}</div>}
                </td>
                <td className="num">
                  {qty(l.qty)}
                  {l.packs != null && l.pack_size ? <div className="soft">{t("pur_packs", { n: qty(l.packs) })}</div> : null}
                </td>
                <td className="num">{l.free_qty ? qty(l.free_qty) : ""}</td>
                <td className="num">{money(l.price)}</td>
                <td className="num">{l.discount ? pct(l.discount) : ""}</td>
                <td className="num">{l.tva_rate} %</td>
                <td className="num">{money(inv.lineHt[r.lines.indexOf(l)] ?? 0)}</td>
                <td className="num">{money(done ? l.unit_cost : Math.round(inv.unitCost[r.lines.indexOf(l)] ?? 0))}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="sum">
        {!old && <div><span>{t("pur_lines_ht")}</span><span>{money(inv.linesHt)}</span></div>}
        {!old && inv.discount > 0 && <div><span>{t("pur_global_discount")}</span><span>− {money(inv.discount)}</span></div>}
        {!old && inv.costs > 0 && <div><span>{r.costs_label || t("pur_costs")}</span><span>+ {money(inv.costs)}</span></div>}
        <div><strong>{t("pur_total_ht")}</strong><strong>{money(done ? r.total_ht : inv.ht)}</strong></div>
        {taxes.filter((x) => x.rate > 0).map((x) => (
          <div key={x.rate}><span>{t("pur_tva_line", { rate: x.rate, base: money(x.base) })}</span><span>{money(x.tva)}</span></div>
        ))}
        {(done ? r.stamp : inv.stamp) > 0 && <div><span>{t("pur_stamp")}</span><span>{money(done ? r.stamp : inv.stamp)}</span></div>}
        <div className="big"><span>{old ? t("total") : t("pur_total_ttc")}</span><span>{money(ttc)}</span></div>
        {!old && !r.costs_on_invoice && r.costs > 0 && <div className="soft"><span>{r.costs_label || t("pur_costs")}</span><span>{t("pur_costs_apart", { x: money(r.costs) })}</span></div>}
        {r.paper_total != null && <div><span>{t("pur_paper_total")}</span><span>{money(r.paper_total)}</span></div>}
        {r.paper_total != null && Math.abs(gap) > 100 && (
          <div className="gap"><span>{t("pur_gap_print")}</span><span>{gap > 0 ? "+" : "−"} {money(Math.abs(gap))}</span></div>
        )}
      </div>
      <div className="sign">
        <div>{t("pur_received_by")}{r.user_name ? ` : ${r.user_name}` : ""}</div>
        <div>{t("pur_delivered_by")}</div>
      </div>
      <p className="foot">{t("pur_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}

export function registerKind(t: ReturnType<typeof useT>["t"], row: RegisterRow) {
  if (row.kind === "receipt") return t("pur_kind_receipt", { n: row.id });
  if (row.kind === "return") return t("pur_kind_return", { n: row.id });
  return `${t("pur_credit_note")} · ${t(`pur_reason_${row.reason ?? "other"}`)}`;
}

export function RegisterPaper({ g, c, store }: { g: Register; c: Company | null; store: string }) {
  const { t, lang } = useT();
  const z = (n: number) => (n ? money(n) : "");
  return (
    <>
      <div className="top">
        <CompanyBox c={c} store={store} />
        <div className="box">
          <div className="soft">{t("pur_register_period")}</div>
          <strong>{t("pur_from")} {dateText(lang, g.from)} {t("pur_to")} {dateText(lang, g.to)}</strong>
        </div>
      </div>
      <h1>{t("pur_register_title")}</h1>
      <div className="dense">
        <table>
          <thead>
            <tr>
              <th>{t("stk_date")}</th>
              <th>{t("pur_supplier")}</th>
              <th>{t("pur_nif")}</th>
              <th>{t("pur_doc")}</th>
              <th className="num">{t("pur_total_ht")}</th>
              <th className="num">{t("pur_tva_n", { n: 9 })}</th>
              <th className="num">{t("pur_tva_n", { n: 19 })}</th>
              <th className="num">{t("pur_stamp")}</th>
              <th className="num">{t("pur_total_ttc")}</th>
            </tr>
          </thead>
          <tbody>
            {g.rows.map((x, i) => (
              <tr key={i}>
                <td>{dateText(lang, x.date)}</td>
                <td>{x.supplier}</td>
                <td>{x.nif}</td>
                <td>{x.number}<div className="soft">{registerKind(t, x)}</div></td>
                <td className="num">{money(x.ht)}</td>
                <td className="num">{z(x.tva_9)}</td>
                <td className="num">{z(x.tva_19)}</td>
                <td className="num">{z(x.stamp)}</td>
                <td className="num">{money(x.ttc)}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <td colSpan={4}>{t("total")}</td>
              <td className="num">{money(g.totals.ht)}</td>
              <td className="num">{money(g.totals.tva_9)}</td>
              <td className="num">{money(g.totals.tva_19)}</td>
              <td className="num">{money(g.totals.stamp)}</td>
              <td className="num">{money(g.totals.ttc)}</td>
            </tr>
          </tfoot>
        </table>
      </div>
      <div className="sum">
        <div><span>{t("pur_base_n", { n: 0 })}</span><span>{money(g.totals.base_0)}</span></div>
        <div><span>{t("pur_base_n", { n: 9 })}</span><span>{money(g.totals.base_9)}</span></div>
        <div><span>{t("pur_base_n", { n: 19 })}</span><span>{money(g.totals.base_19)}</span></div>
        {g.totals.untaxed !== 0 && <div><span>{t("pur_untaxed")}</span><span>{money(g.totals.untaxed)}</span></div>}
        <div className="big"><span>{t("pur_tva_deductible")}</span><span>{money(g.totals.tva)}</span></div>
      </div>
      <p className="foot">{t("pur_printed", { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}
