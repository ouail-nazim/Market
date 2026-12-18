import { dayText } from "../../api/serial";
import { Barcode } from "../catalog/barcode";
import { Report, SessionHeader, TicketData, TvaRow } from "../../api/till";
import { lastBusiness } from "../../business";
import { Key, money, useT } from "../../i18n";
import { articleCount, methodKey } from "./common";

const qtyText = (q: number) => (Number.isInteger(q) ? String(q) : q.toFixed(3).replace(".", ","));

function Head({ h }: { h: Partial<SessionHeader> }) {
  const { t } = useT();
  const ids = (["nif", "rc", "nis", "ai"] as const).filter((k) => h[k]);
  return (
    <div className="paper-head">
      <strong className="paper-company">{h.company}</strong>
      {h.company_address && <div>{h.company_address}</div>}
      {ids.map((k) => (
        <div key={k}>
          {t(`till_${k}`)} : <bdi>{h[k]}</bdi>
        </div>
      ))}
      {h.store && (
        <div>
          {h.store}
          {h.store_address ? ` — ${h.store_address}` : ""}
        </div>
      )}
      {h.register && (
        <div>
          {t("till_register")} : {h.register} · {t("till_cashier")} : {h.cashier}
        </div>
      )}
    </div>
  );
}

function Tva({ rows }: { rows: TvaRow[] }) {
  const { t } = useT();
  if (!rows.length) return null;
  return (
    <table className="paper-table">
      <thead>
        <tr>
          <th>{t("till_tva_rate")}</th>
          <th className="num">{t("till_tva_base")}</th>
          <th className="num">{t("till_tva_amount")}</th>
          <th className="num">{t("till_ttc")}</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.rate}>
            <td>{r.rate} %</td>
            <td className="num">{money(r.base)}</td>
            <td className="num">{money(r.tva)}</td>
            <td className="num">{money(r.total)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Row({ label, value, strong }: { label: string; value: string | number; strong?: boolean }) {
  return (
    <div className={strong ? "paper-row strong" : "paper-row"}>
      <span>{label}</span>
      {/* Isolated so dates, codes and signed figures keep their order in Arabic. */}
      <bdi>{value}</bdi>
    </div>
  );
}

function Lines({ lines }: { lines: TicketData["lines"] }) {
  const { t, lang } = useT();
  return (
    <>
      {lines.map((l) => (
        <div key={l.id} className="paper-line">
          <div>{(lang === "ar" && l.name_ar) || l.name}</div>
          <div className="paper-row">
            <span>
              {qtyText(l.qty)} × {money(l.unit_price)}
              {l.discount ? ` − ${money(l.discount)}` : ""}
            </span>
            <span>{money(l.total)}</span>
          </div>
          {!!l.promo_discount && (
            <div className="paper-row">
              <span>  {t("till_promo")} <bdi>{l.promotion}</bdi></span>
              <span>− {money(l.promo_discount)}</span>
            </div>
          )}
          {l.serials?.map((s) => (
            <div key={s.code}>
              <div>  {t("ser_imei", { x: s.code })}</div>
              {s.warranty_until && <div>  {t("ser_warranty_until", { d: dayText(s.warranty_until) })}</div>}
            </div>
          ))}
        </div>
      ))}
    </>
  );
}

// TVA of an exchange: the new goods minus the goods given back, by rate.
function netTva(a: TvaRow[], b: TvaRow[]) {
  const by = new Map<number, TvaRow>();
  for (const r of [...a, ...b]) {
    const x = by.get(r.rate) ?? { rate: r.rate, total: 0, base: 0, tva: 0 };
    by.set(r.rate, { rate: r.rate, total: x.total + r.total, base: x.base + r.base, tva: x.tva + r.tva });
  }
  return [...by.values()].filter((r) => r.total !== 0).sort((x, y) => x.rate - y.rate);
}

export function TicketPaper({ ticket }: { ticket: TicketData }) {
  const { t, lang } = useT();
  // The line of the shop under the receipt (Administration › Activité), in the receipt's language.
  const { receipt_footer, receipt_footer_ar } = lastBusiness().defaults;
  const footer = (lang === "ar" ? receipt_footer_ar || receipt_footer : receipt_footer || receipt_footer_ar).trim();
  const change = ticket.payments.reduce((s, p) => s + (p.tendered != null ? p.tendered - p.amount : 0), 0);
  const promos = ticket.lines.reduce((s, l) => s + (l.promo_discount ?? 0), 0);
  // An exchange prints the goods given back, the new goods and the difference on one ticket.
  const back = ticket.returned;
  const goods = ticket.total - ticket.stamp_duty;
  const diff = back ? goods + back.total : 0;
  return (
    <div className="paper">
      <Head h={ticket} />
      <div className="paper-sep" />
      <Row
        label={back ? t("till_exchange_paper", { id: ticket.id }) : ticket.kind === "refund" ? `${t("till_refund")} #${ticket.id}` : t("till_ticket", { id: ticket.id })}
        value={ticket.date}
        strong
      />
      {back ? (
        back.origin_id && <div>{t("till_exchange_of", { id: back.origin_id })}</div>
      ) : (
        ticket.origin_id && <div>{t("till_refund_of", { id: ticket.origin_id })}</div>
      )}
      {ticket.customer && <Row label={t("customer")} value={ticket.customer} />}
      {back && (
        <>
          <div className="paper-sep" />
          <strong>{t("till_exchange_returned")}</strong>
          <Lines lines={back.lines} />
          <Row label={t("till_exchange_value_back")} value={money(back.total)} />
          <div className="paper-sep" />
          <strong>{t("till_exchange_new")}</strong>
        </>
      )}
      {!back && <div className="paper-sep" />}
      <Lines lines={ticket.lines} />
      <div>{t("till_units", { n: articleCount(ticket.lines), l: ticket.lines.length })}</div>
      <div className="paper-sep" />
      {ticket.discount > 0 && (
        <>
          <Row label={t("till_subtotal")} value={money(ticket.subtotal)} />
          <Row label={t("till_ticket_discount")} value={`− ${money(ticket.discount)}`} />
        </>
      )}
      {back && (
        <>
          <Row label={t("till_exchange_new")} value={money(goods)} />
          <Row label={t("till_exchange_value_back")} value={money(back.total)} />
          <Row label={t("till_exchange_difference")} value={money(diff)} strong />
        </>
      )}
      {ticket.stamp_duty > 0 && <Row label={t("till_stamp_duty")} value={money(ticket.stamp_duty)} />}
      {!back && <Row label={t("total")} value={money(ticket.total)} strong />}
      {ticket.payments.map((p, i) => (
        <Row key={i} label={back && p.method === "voucher" ? t("till_exchange_voucher") : t(methodKey(p.method))} value={money(p.tendered ?? p.amount)} />
      ))}
      {/* What the exchange gave back: off the notebook, in cash, as points (the value carried over aside). */}
      {back?.payments
        .filter((p) => p.method !== "voucher" && p.amount !== 0)
        .map((p, i) => <Row key={`b${i}`} label={t(methodKey(p.method))} value={money(p.amount)} />)}
      {change > 0 && <Row label={t("till_change_due")} value={money(change)} strong />}
      {promos > 0 && <Row label={t("till_promos_total")} value={money(promos)} />}
      {ticket.customer_id != null && (
        <>
          <div className="paper-sep" />
          {(ticket.points_added || ticket.points_removed) ? (
            <Row label={t("till_points_ticket")} value={`+${ticket.points_added ?? 0} / −${ticket.points_removed ?? 0}`} />
          ) : null}
          {ticket.customer_points != null && <Row label={t("till_points_balance")} value={ticket.customer_points} />}
          {!!ticket.customer_balance && ticket.customer_balance > 0 && (
            <Row label={t("till_still_owes")} value={money(ticket.customer_balance)} strong />
          )}
        </>
      )}
      {ticket.invoice != null && <div>{t("till_invoice_n", { n: ticket.invoice })}</div>}
      <div className="paper-sep" />
      <Tva rows={back ? netTva(ticket.tva, back.tva) : ticket.tva} />
      {/* Scanned at the till to find the ticket again (refund, exchange). */}
      {ticket.kind === "sale" && <Barcode code={String(ticket.id)} barHeight={28} className="paper-barcode" />}
      {footer && <p className="paper-foot">{footer}</p>}
      <p className="paper-foot">{t("till_thanks")}</p>
    </div>
  );
}

export function ReportPaper({ report }: { report: Report }) {
  const { t } = useT();
  const z = report.number != null;
  return (
    <div className="paper">
      <Head h={report} />
      <div className="paper-sep" />
      <Row label={z ? t("till_z_title", { number: report.number! }) : t("till_x_title")} value="" strong />
      <Row label={t("till_opened")} value={report.opened} />
      {report.closed && <Row label={t("till_closed")} value={report.closed} />}
      <div className="paper-sep" />
      <Row label={t("till_tickets")} value={report.tickets} />
      <Row label={t("till_sales_total")} value={money(report.sales_total)} />
      <Row label={`${t("till_refunds")} (${report.refunds_count})`} value={money(report.refunds_total)} />
      {!!report.exchanges && <Row label={t("till_exchanges")} value={report.exchanges} />}
      <Row label={t("till_net_total")} value={money(report.net_total)} strong />
      <Row label={t("till_discounts")} value={money(report.discounts)} />
      {!!report.promotions && <Row label={t("till_promos_total")} value={money(report.promotions)} />}
      <Row label={t("till_stamp_duty")} value={money(report.stamp_duty)} />
      <Row label={t("till_cancellations")} value={report.cancellations} />
      <Row label={t("till_deleted_lines")} value={report.deleted_lines} />
      <Row label={t("till_drawer_openings")} value={report.drawer_openings} />
      <div className="paper-sep" />
      <strong>{t("till_by_method")}</strong>
      {Object.entries(report.payments)
        .filter(([, v]) => v !== 0)
        .map(([m, v]) =>
          m === "voucher" && report.reservation_deposits ? (
            <div key={m}>
              {v !== report.reservation_deposits && <Row label={t(methodKey("voucher"))} value={money(v - report.reservation_deposits)} />}
              <Row label={t("till_reservation_deposits")} value={money(report.reservation_deposits)} />
            </div>
          ) : (
            <Row key={m} label={t(methodKey(m as keyof Report["payments"]))} value={money(v)} />
          ),
        )}
      {!!report.customer_payments_total && (
        <>
          <div className="paper-sep" />
          <strong>{t("till_customer_payments_by_method")}</strong>
          {Object.entries(report.customer_payments_by_method ?? {})
            .filter(([, v]) => !!v)
            .map(([m, v]) => (
              <Row key={m} label={t(`cli_method_${m}` as Key)} value={money(v!)} />
            ))}
          <Row label={t("total")} value={money(report.customer_payments_total)} strong />
        </>
      )}
      <div className="paper-sep" />
      <strong>{t("till_tva_summary")}</strong>
      <Tva rows={report.tva} />
      <div className="paper-sep" />
      <strong>{t("till_cash_drawer")}</strong>
      <Row label={t("till_float")} value={money(report.opening_float)} />
      {/* payments.cash is net of refunds: show the gross sales so the lines add up. */}
      <Row label={t("till_method_cash")} value={money(report.payments.cash - report.cash_refunds)} />
      <Row label={t("till_cash_refunds")} value={money(report.cash_refunds)} />
      <Row label={t("till_cash_in")} value={money(report.cash_in)} />
      <Row label={t("till_cash_out")} value={`− ${money(report.cash_out)}`} />
      <Row label={t("till_customer_payments")} value={money(report.customer_payments)} />
      {report.expected_cash != null && <Row label={t("till_expected")} value={money(report.expected_cash)} strong />}
      {report.counts
        ?.filter((c) => c.count > 0)
        .sort((a, b) => b.denomination - a.denomination)
        .map((c) => (
          <Row key={c.denomination} label={`  ${c.count} × ${money(c.denomination)}`} value={money(c.count * c.denomination)} />
        ))}
      {report.counted_cash != null && <Row label={t("till_counted")} value={money(report.counted_cash)} />}
      {report.gap != null && <Row label={t("till_gap")} value={money(report.gap)} strong />}
      {report.gap_approved_by && <div>{t("till_gap_approved", { name: report.gap_approved_by })}</div>}
      {report.closed_by && <div>{t(report.taken_in_use ? "till_taken_over_by" : "till_closed_by", { name: report.closed_by })}</div>}
    </div>
  );
}

// Only this block is printed (80 mm roll); see till.css.
export function PrintArea({ ticket, report }: { ticket?: TicketData | null; report?: Report | null }) {
  return (
    <div className="print-area">
      {ticket && <TicketPaper ticket={ticket} />}
      {report && <ReportPaper report={report} />}
    </div>
  );
}

// Waits for React to render the print area before opening the print dialog.
export const printSoon = () => setTimeout(() => window.print(), 50);
