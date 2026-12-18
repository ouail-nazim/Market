import { ReactNode, useMemo, useState } from "react";
import SeasonSales from "../catalog/SeasonSales";
import { Company, ProductRow, reportsApi, Scope, SlowRow } from "../../api/reports";
import { money, useT } from "../../i18n";
import {
  csvMoney, CsvButton, csvNum, daysBetween, DocHeader, downloadCsv, fmtDay, fmtPct, PeriodPicker, periodText, marginPct, PrintButton, qtyText,
  ScopePicker, Segmented, Sort, SortTh, sumOf, today, useFilter, useLoad, usePrinter,
} from "./common";

type Key = "name" | "category" | "qty" | "net_ttc" | "ht" | "cost" | "margin" | "rate";
const rate = (r: ProductRow) => marginPct(r.margin, r.ht) ?? -Infinity;

export default function Products() {
  const { t } = useT();
  const [view, setView] = useState<"products" | "categories" | "slow" | "seasons">("products");
  return (
    <div className="page">
      <Segmented value={view} onChange={setView} items={[
        { id: "products", label: t("rep_by_product") },
        { id: "categories", label: t("rep_by_category") },
        { id: "slow", label: t("rep_slow_movers") },
        { id: "seasons", label: t("col_sales_title") },
      ]} />
      {view === "slow" ? <SlowMovers /> : view === "seasons" ? <Seasons /> : <Sold byCategory={view === "categories"} />}
    </div>
  );
}

function Seasons() {
  const f = useFilter("year");
  return (
    <>
      <div className="toolbar">
        <PeriodPicker period={f.period} onChange={f.setPeriod} />
      </div>
      <SeasonSales filter={f.filter} />
    </>
  );
}

function Sold({ byCategory }: { byCategory: boolean }) {
  const { t, lang } = useT();
  const f = useFilter("month");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState<Sort<Key>>({ key: "net_ttc", desc: true });
  const { data, error } = useLoad(() => reportsApi.products(f.filter), [JSON.stringify(f.filter)]);
  const printer = usePrinter();
  const label = (r: ProductRow) => (byCategory ? (lang === "ar" && r.category_ar) || r.category || t("rep_no_category") : (lang === "ar" && r.name_ar) || r.name);
  const cat = (r: ProductRow) => (lang === "ar" && r.category_ar) || r.category || "";

  const rows = useMemo(() => {
    const all = (byCategory ? data?.categories : data?.products) ?? [];
    const q = query.trim().toLowerCase();
    const shown = q ? all.filter((r) => [r.name, r.name_ar, r.category, r.category_ar].some((v) => v?.toLowerCase().includes(q))) : all;
    const val = (r: ProductRow): string | number =>
      sort.key === "name" ? label(r) : sort.key === "category" ? cat(r) : sort.key === "rate" ? rate(r) : r[sort.key];
    return [...shown].sort((a, b) => {
      const x = val(a), y = val(b);
      const c = typeof x === "string" ? x.localeCompare(String(y), lang) : x - (y as number);
      return sort.desc ? -c : c;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data, byCategory, query, sort, lang]);

  const total = {
    qty: sumOf(rows, (r) => r.qty), net_ttc: sumOf(rows, (r) => r.net_ttc), ht: sumOf(rows, (r) => r.ht),
    cost: sumOf(rows, (r) => r.cost), margin: sumOf(rows, (r) => r.margin),
  };

  const csv = () =>
    downloadCsv(`${byCategory ? "categories" : "articles"}_${f.filter.from}_${f.filter.to}.csv`, [
      [byCategory ? t("rep_category") : t("product"), ...(byCategory ? [] : [t("rep_category")]), t("qty"), t("rep_net_sales"), t("rep_ht_col"),
        t("rep_cost"), t("rep_margin"), t("rep_margin_rate")],
      ...rows.map((r) => [
        label(r), ...(byCategory ? [] : [cat(r)]), csvNum(r.qty), csvMoney(r.net_ttc), csvMoney(r.ht), csvMoney(r.cost), csvMoney(r.margin),
        marginPct(r.margin, r.ht) == null ? "" : csvNum(Math.round(marginPct(r.margin, r.ht)! * 10) / 10),
      ]),
    ]);

  const table = (print: boolean) => (
    <table className={print ? "rp-dtable rp-dense" : "table"}>
      <thead>
        <tr>
          <SortTh k="name" sort={sort} onSort={setSort}>{byCategory ? t("rep_category") : t("product")}</SortTh>
          {!byCategory && <SortTh k="category" sort={sort} onSort={setSort}>{t("rep_category")}</SortTh>}
          <SortTh k="qty" sort={sort} onSort={setSort} num>{t("qty")}</SortTh>
          <SortTh k="net_ttc" sort={sort} onSort={setSort} num>{t("rep_net_sales")}</SortTh>
          <SortTh k="ht" sort={sort} onSort={setSort} num>{t("rep_ht_col")}</SortTh>
          <SortTh k="cost" sort={sort} onSort={setSort} num>{t("rep_cost")}</SortTh>
          <SortTh k="margin" sort={sort} onSort={setSort} num>{t("rep_margin")}</SortTh>
          <SortTh k="rate" sort={sort} onSort={setSort} num>{t("rep_margin_rate")}</SortTh>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => {
          const p = marginPct(r.margin, r.ht);
          return (
            <tr key={byCategory ? r.category_id ?? 0 : r.product_id}>
              <td>{label(r)}</td>
              {!byCategory && <td className="muted">{cat(r) || "—"}</td>}
              <td className="num">{qtyText(r.qty)}</td>
              <td className="num">{money(r.net_ttc)}</td>
              <td className="num">{money(r.ht)}</td>
              <td className="num">{money(r.cost)}</td>
              <td className={r.margin < 0 ? "num debt" : "num"}>{money(r.margin)}</td>
              <td className="num">
                {print ? fmtPct(p) : <span className={`badge ${p == null ? "off" : p < 0 ? "danger" : p < 10 ? "warn" : "ok"}`}>{fmtPct(p)}</span>}
              </td>
            </tr>
          );
        })}
      </tbody>
      <tfoot>
        <tr>
          <td>{t("total")}</td>
          {!byCategory && <td />}
          <td className="num">{qtyText(total.qty)}</td>
          <td className="num">{money(total.net_ttc)}</td>
          <td className="num">{money(total.ht)}</td>
          <td className="num">{money(total.cost)}</td>
          <td className="num">{money(total.margin)}</td>
          <td className="num">{fmtPct(marginPct(total.margin, total.ht))}</td>
        </tr>
      </tfoot>
    </table>
  );

  return (
    <>
      <div className="toolbar">
        {!byCategory && <input type="search" placeholder={t("search")} value={query} onChange={(e) => setQuery(e.target.value)} />}
        <PeriodPicker period={f.period} onChange={f.setPeriod} />
        <ScopePicker scope={f.scope} onChange={f.setScope} />
        <span className="spacer" />
        <CsvButton onClick={csv} />
        {data && (
          <PrintButton onClick={() => printer.print(
            <PrintDoc company={data.company} scope={data.scope} title={byCategory ? t("rep_sales_by_category") : t("rep_sales_by_product")}>
              {table(true)}
            </PrintDoc>,
          )} />
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {data && rows.length === 0 && <p className="empty">{t("rep_no_sales")}</p>}
      {rows.length > 0 && <div className="table-wrap rp-sortable">{table(false)}</div>}
      {printer.portal}
    </>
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

type SlowKey = "name" | "qty" | "value" | "last_sale";

function SlowMovers() {
  const { t, lang } = useT();
  const [days, setDays] = useState(30);
  const f = useFilter("today");
  const [sort, setSort] = useState<Sort<SlowKey>>({ key: "value", desc: true });
  const { data, error } = useLoad(() => reportsApi.slowMovers(days, f.scope.store_id), [days, f.scope.store_id]);
  const name = (r: SlowRow) => (lang === "ar" && r.name_ar) || r.name;
  const idle = (r: SlowRow) => (r.last_sale ? daysBetween(r.last_sale.slice(0, 10), today()) : Infinity);
  const rows = useMemo(() => {
    const val = (r: SlowRow): string | number =>
      sort.key === "name" ? name(r) : sort.key === "last_sale" ? -idle(r) : r[sort.key];
    return [...(data ?? [])].sort((a, b) => {
      const x = val(a), y = val(b);
      const c = typeof x === "string" ? x.localeCompare(String(y), lang) : x - (y as number);
      return sort.desc ? -c : c;
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data, sort, lang]);
  const value = sumOf(rows, (r) => r.value);

  const csv = () =>
    downloadCsv(`sans_vente_${days}j.csv`, [
      [t("product"), t("stock"), t("rep_stock_value"), t("rep_last_sale"), t("rep_idle_days")],
      ...rows.map((r) => [name(r), csvNum(r.qty), csvMoney(r.value), r.last_sale?.slice(0, 10) ?? "", r.last_sale ? idle(r) : ""]),
    ]);

  return (
    <>
      <div className="toolbar">
        <label className="rp-inline">
          {t("rep_no_sale_since")}
          <select value={days} onChange={(e) => setDays(Number(e.target.value))}>
            {[7, 15, 30, 60, 90, 180, 365].map((d) => (
              <option key={d} value={d}>{t("rep_n_days", { n: d })}</option>
            ))}
          </select>
        </label>
        <ScopePicker scope={f.scope} onChange={f.setScope} register={false} cashier={false} />
        <span className="spacer" />
        {data && data.length > 0 && <span className="muted">{t("rep_slow_summary", { n: data.length, value: money(value) })}</span>}
        <CsvButton onClick={csv} />
      </div>
      {error && <p className="msg error">{error}</p>}
      {data && rows.length === 0 && <p className="empty">{t("rep_no_slow")}</p>}
      {rows.length > 0 && (
        <div className="table-wrap rp-sortable">
          <table className="table">
            <thead>
              <tr>
                <SortTh k="name" sort={sort} onSort={setSort}>{t("product")}</SortTh>
                <SortTh k="qty" sort={sort} onSort={setSort} num>{t("stock")}</SortTh>
                <SortTh k="value" sort={sort} onSort={setSort} num>{t("rep_stock_value")}</SortTh>
                <SortTh k="last_sale" sort={sort} onSort={setSort}>{t("rep_last_sale")}</SortTh>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.product_id}>
                  <td>{name(r)}</td>
                  <td className="num">{qtyText(r.qty)}</td>
                  <td className="num">{money(r.value)}</td>
                  <td className="nowrap">
                    {r.last_sale ? (
                      <>
                        {fmtDay(r.last_sale.slice(0, 10))} <span className="badge warn">{t("rep_n_days", { n: idle(r) })}</span>
                      </>
                    ) : (
                      <span className="badge danger">{t("rep_never_sold")}</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td>{t("total")}</td>
                <td />
                <td className="num">{money(value)}</td>
                <td />
              </tr>
            </tfoot>
          </table>
        </div>
      )}
    </>
  );
}
