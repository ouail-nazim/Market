import { useContext, useState } from "react";
import { Company, Daily, reportsApi, Summary, ZRow } from "../../api/reports";
import { useAuth } from "../../auth";
import { Report, TvaRow } from "../../api/till";
import { Key, money, useT } from "../../i18n";
import { Modal } from "../till/common";
import { PrintArea, printSoon, ReportPaper } from "../till/Print";
import "../till/till.css";
import {
  DocHeader, FiltersContext, fmtDay, Lines, METHOD_ORDER, methodKey, PeriodPicker, PrintButton, RIcon, ScopePicker, Segmented, Signature,
  today, useFilter, useLoad, usePrinter, weekday,
  minus, da,
} from "./common";

export default function ZReports() {
  const { t } = useT();
  const all = useAuth().allowed("report.sales");
  const [view, setView] = useState<"z" | "daily">("z");
  return (
    <div className="page">
      {all && (
        <Segmented value={view} onChange={setView}
          items={[{ id: "z", label: t("rep_z_reports") }, { id: "daily", label: t("rep_daily_report") }]} />
      )}
      {view === "z" ? <ZList /> : <DailyReport />}
    </div>
  );
}

function ZList() {
  const { t, err } = useT();
  const f = useFilter("month");
  const { data, error } = useLoad(() => reportsApi.zList(f.filter), [JSON.stringify(f.filter)]);
  const [open, setOpen] = useState<{ report: Report; company: Company } | null>(null);
  const [msg, setMsg] = useState("");
  const printer = usePrinter();
  const show = (r: ZRow) => reportsApi.z(r.number).then(setOpen, (e) => setMsg(err(e)));

  return (
    <>
      <div className="toolbar">
        <PeriodPicker period={f.period} onChange={f.setPeriod} />
        <ScopePicker scope={f.scope} onChange={f.setScope} />
      </div>
      {(error || msg) && <p className="msg error">{error || msg}</p>}
      {data && data.length === 0 && <p className="empty">{t("rep_no_z")}</p>}
      {data && data.length > 0 && (
        <div className="table-wrap">
          <table className="table rp-click">
            <thead>
              <tr>
                <th>N°</th>
                <th>{t("rep_closed_at")}</th>
                <th>{t("till_store")}</th>
                <th>{t("till_register")}</th>
                <th>{t("till_cashier")}</th>
                <th className="num">{t("rep_tickets")}</th>
                <th className="num">{t("total")}</th>
                <th className="num">{t("rep_counted_cash")}</th>
                <th className="num">{t("till_gap")}</th>
              </tr>
            </thead>
            <tbody>
              {data.map((r) => (
                <tr key={r.number} onClick={() => show(r)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && show(r)}>
                  <td><strong>Z{r.number}</strong></td>
                  <td className="nowrap">{fmtDay(r.date)}</td>
                  <td>{r.store}</td>
                  <td>{r.register}</td>
                  <td>{r.cashier}</td>
                  <td className="num">{r.tickets}</td>
                  <td className="num"><strong>{money(r.net_total)}</strong></td>
                  <td className="num">{money(r.counted_cash ?? 0)}</td>
                  <td className="num">
                    {r.gap ? <span className={`badge ${r.gap < 0 ? "danger" : "warn"}`}>{money(r.gap)}</span> : <span className="badge ok">{money(0)}</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {open && (
        <Modal title={t("till_z_title", { number: open.report.number ?? "" })} onClose={() => setOpen(null)} wide>
          <div className="rp-paper-wrap">
            <ReportPaper report={open.report} />
          </div>
          <div className="rp-actions">
            <button className="primary" onClick={() => printer.print(<ZDoc report={open.report} company={open.company} />)}>
              <RIcon name="print" /> {t("rep_print_a4")}
            </button>
            <button onClick={printSoon}>
              <RIcon name="print" /> {t("rep_print_80")}
            </button>
          </div>
          <PrintArea report={open.report} />
        </Modal>
      )}
      {printer.portal}
    </>
  );
}

export function TvaTable({ rows }: { rows: TvaRow[] }) {
  const { t } = useT();
  if (!rows.length) return null;
  return (
    <table className="rp-dtable">
      <thead>
        <tr>
          <th>{t("till_tva_rate")}</th>
          <th className="num">{t("till_tva_base")} (DA)</th>
          <th className="num">{t("till_tva_amount")} (DA)</th>
          <th className="num">{t("till_ttc")} (DA)</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.rate}>
            <td className="nowrap">{`⁦${r.rate} %⁩`}</td>
            <td className="num">{da(r.base)}</td>
            <td className="num">{da(r.tva)}</td>
            <td className="num">{da(r.total)}</td>
          </tr>
        ))}
      </tbody>
      {rows.length > 1 && (
        <tfoot>
          <tr>
            <td>{t("total")}</td>
            <td className="num">{da(rows.reduce((s, r) => s + r.base, 0))}</td>
            <td className="num">{da(rows.reduce((s, r) => s + r.tva, 0))}</td>
            <td className="num">{da(rows.reduce((s, r) => s + r.total, 0))}</td>
          </tr>
        </tfoot>
      )}
    </table>
  );
}

export function ZDoc({ report: r, company }: { report: Report; company: Company }) {
  const { t } = useT();
  const methods = METHOD_ORDER.filter((k) => r.payments[k]);
  return (
    <article className="rp-doc">
      <DocHeader company={company} title={t("till_z_title", { number: r.number ?? "" })}
        subtitle={`${r.store} · ${t("till_register")} : ${r.register} · ${t("till_cashier")} : ${r.cashier}`} />
      <div className="rp-dcols">
        <section className="rp-dsection">
          <h2>{t("rep_session")}</h2>
          <Lines rows={[
            [t("till_opened"), fmtDay(r.opened)],
            [t("till_closed"), fmtDay(r.closed)],
            [t("rep_tickets"), r.tickets],
            [t("till_sales_total"), money(r.sales_total)],
            [`${t("till_refunds")} (${r.refunds_count})`, money(r.refunds_total)],
            [t("till_net_total"), money(r.net_total), "total"],
            ...(r.promotions ? [[t("rep_promotions"), money(r.promotions)] as [string, string]] : []),
            [t("till_discounts"), money(r.discounts)],
            [t("till_stamp_duty"), money(r.stamp_duty)],
            [t("till_cancellations"), r.cancellations],
            [t("till_deleted_lines"), r.deleted_lines],
            [t("till_drawer_openings"), r.drawer_openings],
          ]} />
        </section>
        <section className="rp-dsection">
          <h2>{t("till_by_method")}</h2>
          <Lines rows={methods.map((k) => [t(methodKey(k)), money(r.payments[k])] as [string, string])} />
          <h2>{t("till_cash_drawer")}</h2>
          <Lines rows={[
            [t("till_float"), money(r.opening_float)],
            [t("till_method_cash"), money(r.payments.cash - r.cash_refunds)],
            [t("till_cash_refunds"), money(r.cash_refunds)],
            [t("till_cash_in"), money(r.cash_in)],
            [t("till_cash_out"), minus(r.cash_out)],
            [t("till_customer_payments"), money(r.customer_payments)],
            ...(r.expected_cash != null ? [[t("till_expected"), money(r.expected_cash), "strong"] as [string, string, "strong"]] : []),
            ...(r.counted_cash != null ? [[t("till_counted"), money(r.counted_cash)] as [string, string]] : []),
            ...(r.gap != null ? [[t("till_gap"), money(r.gap), "total"] as [string, string, "total"]] : []),
          ]} />
          {r.gap_approved_by && <p className="rp-dnote">{t("till_gap_approved", { name: r.gap_approved_by })}</p>}
        </section>
      </div>
      <section className="rp-dsection">
        <h2>{t("till_tva_summary")}</h2>
        <TvaTable rows={r.tva} />
      </section>
      <Signature labels={[t("till_cashier"), t("rep_manager")]} />
    </article>
  );
}

// ---------- daily report: all registers of one day ----------

type Line = { key: Key; get: (s: Summary) => number; strong?: boolean; minus?: boolean };
const DAILY_LINES: Line[] = [
  { key: "rep_tickets", get: (s) => s.tickets },
  { key: "rep_gross_sales", get: (s) => s.gross },
  { key: "rep_promotions", get: (s) => s.promotions, minus: true },
  { key: "rep_discounts", get: (s) => s.discounts, minus: true },
  { key: "rep_refunds", get: (s) => s.refunds, minus: true },
  { key: "rep_net_sales", get: (s) => s.net_ttc, strong: true },
  { key: "till_stamp_duty", get: (s) => s.stamp_duty },
  { key: "rep_collected", get: (s) => s.collected, strong: true },
];

function DailyReport() {
  const { t, lang } = useT();
  const filters = useContext(FiltersContext);
  const [day, setDay] = useState(today());
  const [store, setStore] = useState<number | null>(null);
  const { data, error } = useLoad(() => reportsApi.daily(day, store), [day, store]);
  const printer = usePrinter();
  return (
    <>
      <div className="toolbar">
        <input type="date" className="rp-day" aria-label={t("till_date")} value={day} max={today()} onChange={(e) => e.target.value && setDay(e.target.value)} />
        <span className="muted">{weekday(day, lang)}</span>
        {filters.stores.length > 1 && (
          <select aria-label={t("store")} value={store ?? ""} onChange={(e) => setStore(e.target.value ? Number(e.target.value) : null)}>
            <option value="">{t("till_all_stores")}</option>
            {filters.stores.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
          </select>
        )}
        <span className="spacer" />
        {data && <PrintButton onClick={() => printer.print(<DailyDoc d={data} />)} />}
      </div>
      {error && <p className="msg error">{error}</p>}
      {data && data.registers.length === 0 && data.z.length === 0 && <p className="empty">{t("rep_no_sales")}</p>}
      {data && (data.registers.length > 0 || data.z.length > 0) && (
        <div className="rp-sheet">
          <DailyDoc d={data} />
        </div>
      )}
      {printer.portal}
    </>
  );
}

export function DailyDoc({ d }: { d: Daily }) {
  const { t, lang } = useT();
  const cols = d.registers.length > 1 ? [...d.registers, { register_id: -1, register: t("total"), summary: d.total }] : d.registers;
  const methods = METHOD_ORDER.filter((k) => d.total.payments[k]);
  const name = (r: (typeof cols)[number]) => r.register ?? t("rep_no_register");
  return (
    <article className="rp-doc">
      <DocHeader company={d.company} title={t("rep_daily_report")} subtitle={`${weekday(d.day, lang)} ${fmtDay(d.day)}`} scope={d.scope} />
      <section className="rp-dsection">
        <h2>{t("rep_sales_by_register")}</h2>
        <table className="rp-dtable">
          <thead>
            <tr>
              <th />
              {cols.map((c) => <th key={c.register_id} className="num">{name(c)}</th>)}
            </tr>
          </thead>
          <tbody>
            {DAILY_LINES.map((l) => (
              <tr key={l.key} className={l.strong ? "strong" : ""}>
                <td>{t(l.key)}</td>
                {cols.map((c) => (
                  <td key={c.register_id} className="num">
                    {l.key === "rep_tickets" ? l.get(c.summary) : l.minus ? minus(l.get(c.summary)) : money(l.get(c.summary))}
                  </td>
                ))}
              </tr>
            ))}
            <tr className="group"><td colSpan={cols.length + 1}>{t("till_by_method")}</td></tr>
            {methods.map((k) => (
              <tr key={k}>
                <td>{t(methodKey(k))}</td>
                {cols.map((c) => <td key={c.register_id} className="num">{money(c.summary.payments[k] ?? 0)}</td>)}
              </tr>
            ))}
            <tr className="group"><td colSpan={cols.length + 1}>{t("till_cash_drawer")}</td></tr>
            <tr>
              <td>{t("till_cash_in")}</td>
              {cols.map((c) => <td key={c.register_id} className="num">{money(c.summary.cash_in)}</td>)}
            </tr>
            <tr>
              <td>{t("till_cash_out")}</td>
              {cols.map((c) => <td key={c.register_id} className="num">{minus(c.summary.cash_out)}</td>)}
            </tr>
            <tr>
              <td>{t("till_customer_payments")}</td>
              {cols.map((c) => <td key={c.register_id} className="num">{money(c.summary.customer_payments)}</td>)}
            </tr>
          </tbody>
        </table>
      </section>
      <div className="rp-dcols">
        <section className="rp-dsection">
          <h2>{t("till_tva_summary")}</h2>
          <TvaTable rows={d.total.tva} />
        </section>
        <section className="rp-dsection">
          <h2>{t("rep_margin")}</h2>
          <Lines rows={[
            [t("rep_net_sales_ht"), money(d.total.ht)],
            [t("rep_cogs"), minus(d.total.cogs)],
            [t("rep_gross_margin"), money(d.total.margin), "total"],
          ]} />
        </section>
      </div>
      <section className="rp-dsection">
        <h2>{t("rep_z_of_day")}</h2>
        {d.z.length === 0 ? (
          <p className="rp-dnote">{t("rep_no_z_day")}</p>
        ) : (
          <table className="rp-dtable">
            <thead>
              <tr>
                <th>N°</th>
                <th>{t("till_register")}</th>
                <th>{t("till_cashier")}</th>
                <th>{t("till_opened")}</th>
                <th>{t("till_closed")}</th>
                <th className="num">{t("till_expected")}</th>
                <th className="num">{t("rep_counted_cash")}</th>
                <th className="num">{t("till_gap")}</th>
              </tr>
            </thead>
            <tbody>
              {d.z.map((z) => (
                <tr key={z.number}>
                  <td>Z{z.number}</td>
                  <td>{z.register}</td>
                  <td>{z.cashier}</td>
                  <td className="nowrap">{fmtDay(z.opened)}</td>
                  <td className="nowrap">{fmtDay(z.closed)}</td>
                  <td className="num">{money(z.expected_cash ?? 0)}</td>
                  <td className="num">{money(z.counted_cash ?? 0)}</td>
                  <td className="num">{money(z.gap ?? 0)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {d.open_tills.length > 0 && d.day === today() && <p className="rp-dnote">{t("rep_tills_still_open", { names: d.open_tills.map((o) => o.register).join(", ") })}</p>}
      </section>
      <Signature labels={[t("rep_manager")]} />
    </article>
  );
}
