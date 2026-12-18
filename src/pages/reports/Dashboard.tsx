import { Dashboard as Data, reportsApi } from "../../api/reports";
import { money, useT } from "../../i18n";
import { BarList, ColumnChart } from "./charts";
import {
  compact, Delta, fmtDay, fmtPct, Kpi, METHOD_ORDER, methodKey, PeriodPicker, marginPct, qtyText, ScopePicker, today, useFilter, useLoad, weekday,
} from "./common";

export default function Dashboard() {
  const { t, lang } = useT();
  const { period, setPeriod, scope, setScope, filter } = useFilter("today");
  const { data, error, loading, reload } = useLoad(() => reportsApi.dashboard(filter), [JSON.stringify(filter)]);
  const one = period.from === period.to;
  const prevLabel = one ? (period.from === today() ? t("rep_vs_yesterday") : t("rep_vs_day_before")) : t("rep_vs_previous");

  return (
    <div className="page rp-dashboard">
      <div className="toolbar">
        <PeriodPicker period={period} onChange={setPeriod} />
        <ScopePicker scope={scope} onChange={setScope} cashier={false} />
        <span className="spacer" />
        <button className="ghost" onClick={reload} disabled={loading}>{t("rep_refresh")}</button>
      </div>
      {error && <p className="msg error">{error}</p>}
      {data && <Body data={data} prevLabel={prevLabel} one={one} lang={lang} />}
      {!data && !error && <p className="empty">{t("rep_loading")}</p>}
    </div>
  );
}

function Body({ data, prevLabel, one, lang }: { data: Data; prevLabel: string; one: boolean; lang: string }) {
  const { t } = useT();
  const c = data.current;
  const p = data.previous;
  const w = data.last_week;
  const basket = (s: typeof c) => (s.tickets ? Math.round(s.sales_ttc / s.tickets) : 0);
  const weekLabel = t("rep_vs_last_week");
  const methods = METHOD_ORDER.map((k) => ({ key: k, label: t(methodKey(k)), value: c.sales_payments[k] ?? 0 })).filter((x) => x.value !== 0);
  // Opening hours of a supérette, widened when sales happened outside them.
  const busy = data.hours.filter((h) => h.tickets || h.net).map((h) => h.hour);
  const hours = data.hours.slice(Math.min(7, ...busy), Math.max(21, ...busy) + 1);
  const accent = data.series.length ? data.series[data.series.length - 1].day : undefined;

  return (
    <>
      <section className="rp-kpis">
        <Kpi label={t("rep_net_sales")} value={money(c.net_ttc)} sub={t("rep_tickets_n", { n: c.tickets })}>
          <Delta cur={c.net_ttc} prev={p.net_ttc} label={prevLabel} />
          {w && <Delta cur={c.net_ttc} prev={w.net_ttc} label={weekLabel} />}
        </Kpi>
        <Kpi label={t("rep_tickets")} value={c.tickets}>
          <Delta cur={c.tickets} prev={p.tickets} label={prevLabel} />
          {w && <Delta cur={c.tickets} prev={w.tickets} label={weekLabel} />}
        </Kpi>
        <Kpi label={t("rep_avg_basket")} value={money(basket(c))}>
          <Delta cur={basket(c)} prev={basket(p)} label={prevLabel} />
        </Kpi>
        <Kpi label={t("rep_gross_margin")} value={money(c.margin)} sub={`${t("rep_margin_rate")} ${fmtPct(marginPct(c.margin, c.ht))}`}>
          <Delta cur={c.margin} prev={p.margin} label={prevLabel} />
        </Kpi>
        <Kpi label={t("rep_refunds")} value={money(c.refunds)} sub={t("rep_refunds_n", { n: c.refunds_count })} tone={c.refunds ? "warn" : undefined}>
          <Delta cur={c.refunds} prev={p.refunds} label={prevLabel} invert />
        </Kpi>
        <Kpi label={t("rep_expected_cash")} value={money(data.expected_cash)}
          sub={data.open_tills.length ? t("rep_open_tills_n", { n: data.open_tills.length }) : t("rep_no_open_till")} />
        <Kpi label={t("rep_stock_alerts")} tone={data.out_of_stock ? "danger" : data.below_min ? "warn" : "ok"}
          value={<span>{data.out_of_stock} <small className="muted">{t("rep_out_of_stock")}</small></span>}
          sub={t("rep_below_min_n", { n: data.below_min })} />
        <Kpi label={t("rep_customer_debts")} value={money(data.customer_debts)} sub={t("rep_debtors_n", { n: data.debtors })} />
      </section>

      <section className="rp-grid">
        <div className="card rp-wide">
          <div className="rp-card-head">
            <h2>{data.days >= 30 ? t("rep_sales_by_day") : t("rep_sales_30_days")}</h2>
            <span className="muted">{t("rep_net_ttc_note")}</span>
          </div>
          <ColumnChart
            data={data.series.map((d) => ({
              key: d.day, label: d.day.slice(8, 10), title: `${weekday(d.day, lang)} ${fmtDay(d.day)}`, value: d.net,
              note: `${t("rep_tickets_n", { n: d.tickets })} · ${t("rep_margin")} ${money(d.margin)}`,
            }))}
            format={money} axis={compact} accent={accent} height={230} empty={t("rep_no_sales")}
          />
        </div>
        <div className="card">
          <div className="rp-card-head">
            <h2>{one ? t("rep_by_hour_day") : t("rep_by_hour")}</h2>
          </div>
          <ColumnChart
            data={hours.map((h) => ({ key: String(h.hour), label: `${h.hour}h`, title: `${h.hour}:00 – ${h.hour}:59`, value: h.net, note: t("rep_tickets_n", { n: h.tickets }) }))}
            format={money} axis={compact} height={210} empty={t("rep_no_sales")}
          />
        </div>
        <div className="card">
          <div className="rp-card-head"><h2>{t("rep_by_method")}</h2></div>
          <BarList items={methods} format={money} empty={t("rep_no_sales")} />
        </div>
        <div className="card">
          <div className="rp-card-head"><h2>{t("rep_by_category")}</h2></div>
          <BarList
            items={data.categories.slice(0, 10).map((r) => ({
              key: String(r.category_id ?? 0),
              label: (lang === "ar" && r.category_ar) || r.category || t("rep_no_category"),
              value: r.net_ttc,
              note: `${t("rep_margin")} ${money(r.margin)} (${fmtPct(marginPct(r.margin, r.ht))})`,
            }))}
            format={money} empty={t("rep_no_sales")} total={c.net_ttc}
          />
        </div>
        <div className="card">
          <div className="rp-card-head"><h2>{t("rep_top_products")}</h2></div>
          <BarList
            items={data.top_products.map((r) => ({
              key: String(r.product_id),
              label: <>{(lang === "ar" && r.name_ar) || r.name} <small className="muted">× {qtyText(r.qty)}</small></>,
              value: r.net_ttc,
              note: `${t("rep_margin")} ${money(r.margin)} (${fmtPct(marginPct(r.margin, r.ht))})`,
            }))}
            format={money} empty={t("rep_no_sales")} total={c.net_ttc}
          />
        </div>
      </section>

      {data.open_tills.length > 0 && (
        <section className="card rp-flat">
          <div className="rp-card-head"><h2>{t("rep_open_tills")}</h2></div>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("till_register")}</th>
                  <th>{t("till_cashier")}</th>
                  <th>{t("rep_opened_at")}</th>
                  <th className="num">{t("rep_tickets")}</th>
                  <th className="num">{t("rep_expected_cash")}</th>
                </tr>
              </thead>
              <tbody>
                {data.open_tills.map((o) => (
                  <tr key={o.session_id}>
                    <td>{o.register}</td>
                    <td>{o.cashier}</td>
                    <td className="nowrap">{fmtDay(o.opened)}</td>
                    <td className="num">{o.tickets}</td>
                    <td className="num">{money(o.expected_cash)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </>
  );
}
