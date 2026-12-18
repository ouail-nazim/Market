import { catalogApi } from "../../api/catalog";
import type { Filter } from "../../api/reports";
import { money } from "../../i18n";
import { BarList } from "../reports/charts";
import { fmtPct, marginPct, qtyText, sumOf, useLoad } from "../reports/common";
import { inLang, useCatT } from "./common";

// "Ventes par saison": the product report's figures grouped by season, for the given filter (period, store…).
// Self-contained so the product report can show it too: <SeasonSales filter={f.filter} />.
export default function SeasonSales({ filter }: { filter: Filter }) {
  const { t, lang } = useCatT();
  const { data, error } = useLoad(() => catalogApi.seasonSales(filter), [JSON.stringify(filter)]);
  const rows = data ?? [];
  const label = (r: { id: number | null; name: string; name_ar: string | null }) => (r.id === null ? t("cat_no_season") : inLang(lang, r.name, r.name_ar));
  const total = { qty: sumOf(rows, (r) => r.qty), net: sumOf(rows, (r) => r.net_ttc), ht: sumOf(rows, (r) => r.ht), margin: sumOf(rows, (r) => r.margin) };
  return (
    <section className="card season-sales">
      <h3>{t("col_sales_title")}</h3>
      {error && <p className="msg error">{error}</p>}
      <BarList items={rows.map((r) => ({ key: String(r.id), label: label(r), value: r.net_ttc }))} format={money} empty={t("col_sales_empty")} />
      {rows.length > 0 && (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("cat_season")}</th>
                <th className="num">{t("qty")}</th>
                <th className="num">{t("rep_net_sales")}</th>
                <th className="num">{t("col_sales_share")}</th>
                <th className="num">{t("rep_margin")}</th>
                <th className="num">{t("rep_margin_rate")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={String(r.id)}>
                  <td className={r.id === null ? "muted" : ""}>{label(r)}</td>
                  <td className="num">{qtyText(r.qty)}</td>
                  <td className="num">{money(r.net_ttc)}</td>
                  <td className="num">{fmtPct(r.share)}</td>
                  <td className={`num ${r.margin < 0 ? "neg" : ""}`}>{money(r.margin)}</td>
                  <td className="num">{fmtPct(marginPct(r.margin, r.ht))}</td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <th>{t("col_total")}</th>
                <td className="num">{qtyText(total.qty)}</td>
                <td className="num">{money(total.net)}</td>
                <td className="num">{total.net ? fmtPct(100) : ""}</td>
                <td className="num">{money(total.margin)}</td>
                <td className="num">{fmtPct(marginPct(total.margin, total.ht))}</td>
              </tr>
            </tfoot>
          </table>
        </div>
      )}
    </section>
  );
}
