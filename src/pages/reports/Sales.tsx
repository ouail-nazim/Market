import { KeyboardEvent, useState } from "react";
import { Grouping, PeriodRow, reportsApi, Summary, TicketRow } from "../../api/reports";
import { TicketData } from "../../api/till";
import { Key, money, useT } from "../../i18n";
import { Modal } from "../till/common";
import { PrintArea, printSoon, TicketPaper } from "../till/Print";
import "../till/till.css";
import {
  csvMoney, CsvButton, downloadCsv, fmtDay, fmtPeriod, methodKey, monthEnd, PeriodPicker, RIcon, ScopePicker, Segmented, useFilter, useLoad, weekday,
  minus,
} from "./common";

const ELECTRONIC = ["card", "edahabia", "baridimob"];
const pay = (s: Summary, k: string) => s.sales_payments[k] ?? 0;
const electronic = (s: Summary) => ELECTRONIC.reduce((a, k) => a + pay(s, k), 0);
const OPTIONAL = ["credit", "voucher", "points"] as const;

// Payment columns are gross sales; refunds (paid back in cash) have their own column, so the row adds up to the total.
export default function Sales() {
  const { t, lang } = useT();
  const f = useFilter("month");
  const [granularity, setGranularity] = useState<Grouping>("day");
  const [day, setDay] = useState<string | null>(null);
  const { data, error } = useLoad(() => reportsApi.journal(f.filter, granularity), [JSON.stringify(f.filter), granularity]);

  // Credit, voucher and points columns only when used in the period.
  const extra = OPTIONAL.filter((k) => data && pay(data.total, k) !== 0);

  if (day) return <DayTickets day={day} scope={f.scope} onBack={() => setDay(null)} />;

  // A day opens its tickets; a month, a register or a cashier opens its days.
  const open = (r: PeriodRow) => {
    if (granularity === "day") return setDay(r.period);
    if (granularity === "month") f.setPeriod({ preset: "custom", from: `${r.period}-01`, to: monthEnd(r.period) });
    if (granularity === "register") f.setScope({ ...f.scope, register_id: Number(r.period) });
    if (granularity === "cashier") f.setScope({ ...f.scope, user_id: Number(r.period) });
    setGranularity("day");
  };
  const rowLabel = (r: PeriodRow) =>
    granularity === "hour" ? `${r.period}:00 – ${r.period}:59`
      : granularity === "register" || granularity === "cashier" ? r.label ?? "—"
      : fmtPeriod(r.period, lang);
  const clickable = granularity !== "hour";
  const hint: Record<Grouping, Key | null> = {
    day: "rep_click_day", month: "rep_click_month", register: "rep_click_group", cashier: "rep_click_group", hour: null,
  };

  const csv = () => {
    if (!data) return;
    downloadCsv(`ventes_${f.filter.from}_${f.filter.to}.csv`, [
      [t("period"), t("rep_tickets"), t("till_refunds_count"), t("till_method_cash"), t("till_electronic"), t("till_method_credit"),
        t("till_method_voucher"), t("till_method_points"), t("rep_refunds"), t("till_stamp_duty"), t("total")],
      ...[...data.rows, { period: "", label: t("total"), summary: data.total }].map(({ summary: s, ...r }) => [
        !r.period ? t("total") : granularity === "day" || granularity === "month" ? r.period : rowLabel({ ...r, summary: s }), s.tickets, s.refunds_count, csvMoney(pay(s, "cash")), csvMoney(electronic(s)), csvMoney(pay(s, "credit")),
        csvMoney(pay(s, "voucher")), csvMoney(pay(s, "points")), csvMoney(s.refunds), csvMoney(s.stamp_duty), csvMoney(s.collected),
      ]),
    ]);
  };

  return (
    <div className="page">
      <div className="toolbar">
        <Segmented value={granularity} onChange={setGranularity}
          items={[
            { id: "day", label: t("by_day") }, { id: "month", label: t("by_month") }, { id: "hour", label: t("rep_by_hour_short") },
            { id: "register", label: t("rep_by_register") }, { id: "cashier", label: t("rep_by_cashier") },
          ]} />
        <PeriodPicker period={f.period} onChange={f.setPeriod} />
        <ScopePicker scope={f.scope} onChange={f.setScope} />
        <span className="spacer" />
        <CsvButton onClick={csv} />
      </div>
      {error && <p className="msg error">{error}</p>}
      {data && data.rows.length === 0 && <p className="empty">{t("rep_no_sales")}</p>}
      {data && data.rows.length > 0 && (
        <>
          {hint[granularity] && <p className="muted rp-hint">{t(hint[granularity]!)}</p>}
          <div className="table-wrap">
            <table className={clickable ? "table rp-click" : "table"}>
              <thead>
                <tr>
                  <th>{t(granularity === "register" ? "till_register" : granularity === "cashier" ? "till_cashier" : "period")}</th>
                  <th className="num">{t("rep_tickets")}</th>
                  <th className="num">{t("till_refunds_count")}</th>
                  <th className="num">{t("till_method_cash")}</th>
                  <th className="num">{t("till_electronic")}</th>
                  {extra.map((k) => <th key={k} className="num">{t(methodKey(k))}</th>)}
                  <th className="num">{t("rep_refunds")}</th>
                  <th className="num">{t("till_stamp_duty")}</th>
                  <th className="num">{t("total")}</th>
                </tr>
              </thead>
              <tbody>
                {data.rows.map((r) => (
                  <tr key={r.period} {...(clickable ? { onClick: () => open(r), tabIndex: 0, onKeyDown: (e: KeyboardEvent) => e.key === "Enter" && open(r) } : {})}>
                    <td className="nowrap">
                      {granularity === "day" && <span className="muted rp-wd">{weekday(r.period, lang)}</span>}
                      {rowLabel(r)}
                    </td>
                    <Cells s={r.summary} extra={extra} />
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <td>{t("total")}</td>
                  <Cells s={data.total} extra={extra} />
                </tr>
              </tfoot>
            </table>
          </div>
        </>
      )}
    </div>
  );
}

function Cells({ s, extra }: { s: Summary; extra: readonly string[] }) {
  return (
    <>
      <td className="num">{s.tickets}</td>
      <td className="num">{s.refunds_count}</td>
      <td className="num">{money(pay(s, "cash"))}</td>
      <td className="num" title={`CIB ${money(pay(s, "card"))} · Edahabia ${money(pay(s, "edahabia"))} · BaridiMob ${money(pay(s, "baridimob"))}`}>
        {money(electronic(s))}
      </td>
      {extra.map((k) => <td key={k} className="num">{money(pay(s, k))}</td>)}
      <td className={s.refunds ? "num debt" : "num"}>{minus(s.refunds)}</td>
      <td className="num">{money(s.stamp_duty)}</td>
      <td className="num"><strong>{money(s.collected)}</strong></td>
    </>
  );
}

function DayTickets({ day, scope, onBack }: { day: string; scope: { store_id: number | null; register_id: number | null; user_id: number | null }; onBack: () => void }) {
  const { t, lang, err } = useT();
  const [kind, setKind] = useState<"all" | "sale" | "refund">("all");
  const [ticket, setTicket] = useState<TicketData | null>(null);
  const [error, setError] = useState("");
  const { data, error: loadError } = useLoad(() => reportsApi.tickets({ from: day, to: day, ...scope }), [day, JSON.stringify(scope)]);
  const rows = (data ?? []).filter((r) => kind === "all" || r.kind === kind);
  const openTicket = (r: TicketRow) => reportsApi.ticket(r.id).then(setTicket, (e) => setError(err(e)));

  return (
    <div className="page">
      <div className="toolbar">
        <button className="ghost" onClick={onBack}>
          <RIcon name="back" /> {t("back")}
        </button>
        <h2 className="rp-title">{t("rep_tickets_of", { day: `${weekday(day, lang)} ${fmtDay(day)}` })}</h2>
        <span className="spacer" />
        <Segmented value={kind} onChange={setKind}
          items={[{ id: "all", label: t("rep_all") }, { id: "sale", label: t("rep_sales_only") }, { id: "refund", label: t("rep_refunds") }]} />
      </div>
      {(error || loadError) && <p className="msg error">{error || loadError}</p>}
      {data && rows.length === 0 && <p className="empty">{t("rep_no_sales")}</p>}
      {rows.length > 0 && (
        <div className="table-wrap">
          <table className="table rp-click">
            <thead>
              <tr>
                <th>{t("rep_ticket_no")}</th>
                <th>{t("rep_time")}</th>
                <th>{t("till_register")}</th>
                <th>{t("till_cashier")}</th>
                <th>{t("customer")}</th>
                <th className="num">{t("rep_lines")}</th>
                <th>{t("rep_payment")}</th>
                <th className="num">{t("total")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.id} onClick={() => openTicket(r)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && openTicket(r)}>
                  <td className="nowrap">
                    #{r.id}
                    {r.kind === "refund" && <span className="badge warn">{t("rep_refund")}</span>}
                  </td>
                  <td className="nowrap">{r.date.slice(11, 16)}</td>
                  <td>{r.register ?? "—"}</td>
                  <td>{r.cashier ?? "—"}</td>
                  <td>{r.customer ?? <span className="muted">{t("no_customer")}</span>}</td>
                  <td className="num">{r.lines}</td>
                  <td>{(r.methods ?? []).map((m) => t(methodKey(m))).join(" + ")}</td>
                  <td className={r.total < 0 ? "num debt" : "num"}><strong>{money(r.total)}</strong></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {ticket && (
        <Modal title={ticket.kind === "refund" ? `${t("rep_refund")} #${ticket.id}` : t("till_ticket", { id: ticket.id })} onClose={() => setTicket(null)}>
          <div className="rp-paper-wrap">
            <TicketPaper ticket={ticket} />
          </div>
          <button className="primary" onClick={printSoon}>
            <RIcon name="print" /> {t("rep_print_80")}
          </button>
          <PrintArea ticket={ticket} />
        </Modal>
      )}
    </div>
  );
}
