import { useState } from "react";
import { Income as Data, reportsApi } from "../../api/reports";
import { Key, money, useT } from "../../i18n";
import {
  csvMoney, CsvButton, DocHeader, downloadCsv, fmtPct, fmtPeriod, Lines, METHOD_ORDER, methodKey, PeriodPicker, periodText, marginPct, PrintButton,
  ScopePicker, Segmented, Signature, useFilter, useLoad, usePrinter,
  minus,
} from "./common";
import { TvaTable } from "./ZReports";

// Income statement ("état des recettes") of a period, printable for the accountant.
export default function Income() {
  const { t } = useT();
  const f = useFilter("month");
  const [granularity, setGranularity] = useState<"day" | "month">("day");
  const { data, error } = useLoad(() => reportsApi.income(f.filter, granularity), [JSON.stringify(f.filter), granularity]);
  const printer = usePrinter();

  const csv = () => {
    if (!data) return;
    downloadCsv(`etat_recettes_${f.filter.from}_${f.filter.to}.csv`, [
      [t("period"), t("rep_tickets"), t("rep_gross_sales"), t("rep_promotions"), t("rep_discounts"), t("rep_refunds"), t("rep_net_sales"), t("rep_ht_col"),
        t("rep_tva_col"), t("till_stamp_duty"), t("rep_collected"), t("rep_cogs"), t("rep_gross_margin"), t("rep_sav_revenue"), t("rep_sav_margin"),
        t("rep_expenses"), t("rep_result")],
      ...[...data.rows, { period: t("total"), summary: data.total, sav: data.sav, expenses: data.expenses, result: data.result }].map(({ period, summary: s, sav, expenses, result }) => [
        period, s.tickets, csvMoney(s.gross), csvMoney(s.promotions), csvMoney(s.discounts), csvMoney(s.refunds), csvMoney(s.net_ttc), csvMoney(s.ht),
        csvMoney(s.tva_total), csvMoney(s.stamp_duty), csvMoney(s.collected), csvMoney(s.cogs), csvMoney(s.margin), csvMoney(sav.revenue), csvMoney(sav.margin),
        csvMoney(expenses), csvMoney(result),
      ]),
    ]);
  };

  return (
    <div className="page">
      <div className="toolbar">
        <PeriodPicker period={f.period} onChange={f.setPeriod} />
        <ScopePicker scope={f.scope} onChange={f.setScope} />
        <Segmented value={granularity} onChange={setGranularity}
          items={[{ id: "day", label: t("by_day") }, { id: "month", label: t("by_month") }]} />
        <span className="spacer" />
        <CsvButton onClick={csv} />
        {data && <PrintButton onClick={() => printer.print(<IncomeDoc d={data} granularity={granularity} />)} />}
      </div>
      {error && <p className="msg error">{error}</p>}
      {data && (
        <div className="rp-sheet">
          <IncomeDoc d={data} granularity={granularity} />
        </div>
      )}
      {printer.portal}
    </div>
  );
}

export function IncomeDoc({ d, granularity }: { d: Data; granularity: "day" | "month" }) {
  const { t, lang } = useT();
  const s = d.total;
  const methods = METHOD_ORDER.filter((k) => s.payments[k]);
  const sav = d.with_expenses && d.sav.count > 0;
  return (
    <article className="rp-doc">
      <DocHeader company={d.company} title={t("rep_income_title")} subtitle={periodText(t, d.scope.from, d.scope.to)} scope={d.scope} />
      <div className="rp-dcols">
        <section className="rp-dsection">
          <h2>{t("rep_turnover")}</h2>
          <Lines rows={[
            [t("rep_tickets"), s.tickets],
            [t("rep_gross_sales"), money(s.gross)],
            ...(s.promotions ? [[t("rep_promotions"), minus(s.promotions)] as [string, string]] : []),
            [t("rep_discounts"), minus(s.discounts)],
            [`${t("rep_refunds")} (${s.refunds_count})`, minus(s.refunds)],
            [t("rep_net_sales"), money(s.net_ttc), "strong"],
            [t("rep_ht"), money(s.ht), "sub"],
            [t("rep_tva"), money(s.tva_total), "sub"],
            [t("till_stamp_duty"), money(s.stamp_duty)],
            [t("rep_collected"), money(s.collected), "total"],
          ]} />
        </section>
        <section className="rp-dsection">
          <h2>{t("rep_margin")}</h2>
          <Lines rows={[
            [t("rep_net_sales_ht"), money(s.ht)],
            [t("rep_cogs"), minus(s.cogs)],
            [t("rep_gross_margin"), money(s.margin), "total"],
            [t("rep_margin_rate"), fmtPct(marginPct(s.margin, s.ht))],
          ]} />
          {sav && (
            <>
              <h2>{t("rep_sav_title", { n: d.sav.count })}</h2>
              <Lines rows={[
                [t("rep_sav_labour"), money(d.sav.labour)],
                [t("rep_sav_parts"), money(d.sav.parts)],
                [t("rep_sav_parts_cost"), minus(d.sav.parts_cost)],
                [t("rep_sav_margin"), money(d.sav.margin), "total"],
              ]} />
            </>
          )}
          {d.with_expenses && (
            <>
              <h2>{t("rep_expenses")}</h2>
              <Lines rows={[
                ...d.expenses_by_category.map((c) => [t(`exp_cat_${c.category}` as Key), minus(c.amount)] as [string, string]),
                [t("rep_expenses_total"), minus(d.expenses), "strong"],
                ...(d.kept_deposits ? [[t("rep_kept_deposits"), money(d.kept_deposits)] as [string, string]] : []),
                [t(sav ? "rep_result_sav" : "rep_result"), money(d.result), "total"],
              ]} />
            </>
          )}
          <h2>{t("rep_cash_movements")}</h2>
          <Lines rows={[
            [t("till_cash_in"), money(s.cash_in)],
            [t("till_cash_out"), minus(s.cash_out)],
            [t("till_customer_payments"), money(s.customer_payments)],
          ]} />
        </section>
      </div>
      <div className="rp-dcols">
        <section className="rp-dsection">
          <h2>{t("till_tva_summary")}</h2>
          <TvaTable rows={s.tva} />
        </section>
        <section className="rp-dsection">
          <h2>{t("till_by_method")}</h2>
          <Lines rows={[
            ...methods.map((k) => [t(methodKey(k)), money(s.payments[k])] as [string, string]),
            [t("total"), money(s.collected), "total"],
          ]} />
          <p className="rp-dnote">{t("rep_methods_note")}</p>
        </section>
      </div>
      {d.rows.length > 1 && (
        <section className="rp-dsection rp-break-ok">
          <h2>{granularity === "day" ? t("rep_detail_by_day") : t("rep_detail_by_month")}</h2>
          <table className="rp-dtable rp-dense">
            <thead>
              <tr>
                <th>{t("period")}</th>
                <th className="num">{t("rep_tickets")}</th>
                <th className="num">{t("rep_net_sales")}</th>
                <th className="num">{t("rep_ht_col")}</th>
                <th className="num">{t("rep_tva_col")}</th>
                <th className="num">{t("till_stamp_duty")}</th>
                <th className="num">{t("rep_collected")}</th>
                <th className="num">{t("rep_cogs")}</th>
                <th className="num">{t("rep_gross_margin")}</th>
                {sav && <th className="num">{t("rep_sav_margin")}</th>}
                {d.with_expenses && <th className="num">{t("rep_expenses")}</th>}
                {d.with_expenses && <th className="num">{t("rep_result")}</th>}
              </tr>
            </thead>
            <tbody>
              {d.rows.map(({ period, summary: r, sav: repairs, expenses, result }) => (
                <tr key={period}>
                  <td className="nowrap">{fmtPeriod(period, lang)}</td>
                  <td className="num">{r.tickets}</td>
                  <td className="num">{money(r.net_ttc)}</td>
                  <td className="num">{money(r.ht)}</td>
                  <td className="num">{money(r.tva_total)}</td>
                  <td className="num">{money(r.stamp_duty)}</td>
                  <td className="num">{money(r.collected)}</td>
                  <td className="num">{money(r.cogs)}</td>
                  <td className="num">{money(r.margin)}</td>
                  {sav && <td className="num">{money(repairs.margin)}</td>}
                  {d.with_expenses && <td className="num">{money(expenses)}</td>}
                  {d.with_expenses && <td className="num">{money(result)}</td>}
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td>{t("total")}</td>
                <td className="num">{s.tickets}</td>
                <td className="num">{money(s.net_ttc)}</td>
                <td className="num">{money(s.ht)}</td>
                <td className="num">{money(s.tva_total)}</td>
                <td className="num">{money(s.stamp_duty)}</td>
                <td className="num">{money(s.collected)}</td>
                <td className="num">{money(s.cogs)}</td>
                <td className="num">{money(s.margin)}</td>
                {sav && <td className="num">{money(d.sav.margin)}</td>}
                {d.with_expenses && <td className="num">{money(d.expenses)}</td>}
                {d.with_expenses && <td className="num">{money(d.result)}</td>}
              </tr>
            </tfoot>
          </table>
        </section>
      )}
      <p className="rp-dnote">{t("rep_cogs_note")}</p>
      <Signature labels={[t("rep_manager"), t("rep_stamp_box")]} />
    </article>
  );
}
