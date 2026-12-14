import { ReactNode, useState } from "react";
import { Company, Scope } from "../../api/reports";
import { Losses as Data, stockApi } from "../../api/stock";
import { money, useT } from "../../i18n";
import { useLabels } from "../stock/common";
import {
  csvMoney, CsvButton, csvNum, DocHeader, downloadCsv, fmtPct, fmtPeriod, Kpi, PeriodPicker, periodText, pct, PrintButton, qtyText,
  ScopePicker, Segmented, useFilter, useLoad, usePrinter,
} from "./common";

type View = "reason" | "category" | "product" | "month";
type Row = { key: string; label: string; sub?: string; qty?: number; value: number; sales: number | null; moves?: number };

// Goods lost at cost (expired, breakage, waste, theft, internal use, testers, inventory gaps) next to the sales.
export default function Losses() {
  const { t, lang } = useT();
  const labels = useLabels();
  const f = useFilter("month");
  const [view, setView] = useState<View>("reason");
  const { data, error } = useLoad(() => stockApi.losses(f.filter), [JSON.stringify(f.filter)]);
  const printer = usePrinter();
  const ar = (fr: string | null, a: string | null | undefined) => (lang === "ar" && a) || fr || "";

  const rowsOf = (d: Data, v: View): Row[] => {
    switch (v) {
      case "reason":
        return d.by_reason.map((r) => ({ key: r.reason, label: labels.reason(r.reason), value: r.value, sales: null, moves: r.moves }));
      case "category":
        return d.by_category.map((c) => ({ key: String(c.category_id), label: ar(c.name, c.name_ar) || t("rep_no_category"), value: c.value, sales: c.sales }));
      case "product":
        return d.by_product.map((p) => ({
          key: String(p.product_id), label: ar(p.name, p.name_ar), sub: ar(p.category, p.category_ar), qty: p.qty, value: p.value, sales: p.sales,
        }));
      default:
        return d.by_month.map((m) => ({ key: m.month, label: fmtPeriod(m.month, lang), value: m.value, sales: m.sales }));
    }
  };
  const rows = data ? rowsOf(data, view) : [];
  const head = { reason: t("ls_reason"), category: t("rep_category"), product: t("product"), month: t("ls_month") }[view];
  const title = { reason: t("ls_by_reason"), category: t("ls_by_category"), product: t("ls_by_product"), month: t("ls_by_month") }[view];

  const csv = () =>
    data &&
    downloadCsv(`pertes_${view}_${f.filter.from}_${f.filter.to}.csv`, [
      [head, ...(view === "product" ? [t("rep_category"), t("qty")] : []), t("ls_value"), t("ls_share"),
        ...(view === "reason" ? [t("ls_moves")] : [t("ls_sales"), t("ls_rate")])],
      ...rows.map((r) => [
        r.label, ...(view === "product" ? [r.sub ?? "", csvNum(r.qty ?? 0)] : []), csvMoney(r.value),
        csvNum(Math.round((pct(r.value, data.total) ?? 0) * 10) / 10),
        ...(view === "reason" ? [r.moves ?? 0] : [csvMoney(r.sales ?? 0), r.sales ? csvNum(Math.round(pct(r.value, r.sales)! * 100) / 100) : ""]),
      ]),
      [t("total"), ...(view === "product" ? ["", ""] : []), csvMoney(data.total), "100", ...(view === "reason" ? [""] : [csvMoney(data.sales),
        data.sales ? csvNum(Math.round(pct(data.total, data.sales)! * 100) / 100) : ""])],
    ]);

  const table = (print: boolean) =>
    data && (
      <table className={print ? "rp-dtable rp-dense" : "table"}>
        <thead>
          <tr>
            <th>{head}</th>
            {view === "product" && <th className="num">{t("qty")}</th>}
            <th className="num">{t("ls_value")}</th>
            <th className="num">{t("ls_share")}</th>
            {view === "reason" ? <th className="num">{t("ls_moves")}</th> : (
              <>
                <th className="num">{t("ls_sales")}</th>
                <th className="num">{t("ls_rate")}</th>
              </>
            )}
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key}>
              <td>
                {r.label}
                {r.sub && <div className="muted small">{r.sub}</div>}
              </td>
              {view === "product" && <td className="num">{qtyText(r.qty ?? 0)}</td>}
              <td className={r.value < 0 ? "num" : "num debt"}>{money(r.value)}</td>
              <td className="num">{fmtPct(pct(r.value, data.total))}</td>
              {view === "reason" ? <td className="num">{r.moves}</td> : (
                <>
                  <td className="num">{money(r.sales ?? 0)}</td>
                  <td className="num">{fmtPct(r.sales ? pct(r.value, r.sales) : null, 2)}</td>
                </>
              )}
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td>{t("total")}</td>
            {view === "product" && <td />}
            <td className="num">{money(data.total)}</td>
            <td className="num">{fmtPct(data.total ? 100 : null)}</td>
            {view === "reason" ? <td /> : (
              <>
                <td className="num">{money(data.sales)}</td>
                <td className="num">{fmtPct(pct(data.total, data.sales), 2)}</td>
              </>
            )}
          </tr>
        </tfoot>
      </table>
    );

  return (
    <div className="page">
      <div className="toolbar">
        <PeriodPicker period={f.period} onChange={f.setPeriod} />
        <ScopePicker scope={f.scope} onChange={f.setScope} register={false} cashier={false} />
        <span className="spacer" />
        <CsvButton onClick={csv} />
        {data && (
          <PrintButton onClick={() => printer.print(
            <PrintDoc company={data.company} scope={data.scope} title={`${t("ls_title")} — ${title}`}>
              <p>{t("ls_total")} : <strong>{money(data.total)}</strong> · {t("ls_sales")} : {money(data.sales)} · {t("ls_rate")} : {fmtPct(pct(data.total, data.sales), 2)}</p>
              {table(true)}
            </PrintDoc>,
          )} />
        )}
      </div>
      <p className="muted">{t("ls_hint")}</p>
      {error && <p className="msg error">{error}</p>}
      {data && (
        <div className="rp-kpis">
          <Kpi label={t("ls_total")} value={money(data.total)} tone={data.total > 0 ? "danger" : undefined} />
          <Kpi label={t("ls_rate")} value={fmtPct(pct(data.total, data.sales), 2)} sub={`${t("ls_sales")} : ${money(data.sales)}`} />
        </div>
      )}
      <Segmented value={view} onChange={setView} items={[
        { id: "reason", label: t("ls_by_reason") },
        { id: "category", label: t("ls_by_category") },
        { id: "product", label: t("ls_by_product") },
        { id: "month", label: t("ls_by_month") },
      ]} />
      {data && rows.length === 0 && <p className="empty">{t("ls_none")}</p>}
      {rows.length > 0 && <div className="table-wrap">{table(false)}</div>}
      {printer.portal}
    </div>
  );
}

function PrintDoc({ company, scope, title, children }: { company: Company; scope: Scope; title: string; children: ReactNode }) {
  const { t } = useT();
  return (
    <article className="rp-doc">
      <DocHeader company={company} title={title} subtitle={periodText(t, scope.from, scope.to)} scope={scope} />
      {children}
    </article>
  );
}
