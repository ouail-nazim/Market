import { FormEvent, useEffect, useState } from "react";
import { catalogApi, SellThrough } from "../../api/catalog";
import { useAuth } from "../../auth";
import { money } from "../../i18n";
import { PeriodPicker, useFilter } from "../reports/common";
import "../reports/reports.css";
import { qty } from "../stock/common";
import { inLang, useCatT } from "./common";
import SeasonSales from "./SeasonSales";

type Draft = { id: number | null; name: string; name_ar: string };

// Collections (seasons) of a clothing, shoes or bags shop: sell-through, stock left at cost, archive a whole collection.
export default function Collections({ onOpen }: { onOpen: (seasonId: number, archived: boolean) => void }) {
  const { t, catErr, lang } = useCatT();
  const { allowed } = useAuth();
  const editable = allowed("product.edit");
  const [rows, setRows] = useState<SellThrough[] | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [fromNames, setFromNames] = useState<{ name: string; templates: number }[]>([]);
  const [ok, setOk] = useState("");
  const [error, setError] = useState("");
  const sales = useFilter("year");

  const reload = () => {
    catalogApi.sellThrough().then(setRows, (x) => setError(catErr(x)));
    if (editable) catalogApi.seasonsFromNames(false).then(setFromNames, () => setFromNames([]));
  };
  useEffect(reload, []);

  async function save(e: FormEvent) {
    e.preventDefault();
    if (!draft) return;
    try {
      await catalogApi.saveSeason(draft.id, draft.name, draft.name_ar.trim() || null);
      setDraft(null);
      setError("");
      setOk(t("col_saved"));
      reload();
    } catch (x) {
      setError(catErr(x));
    }
  }

  async function archive(r: SellThrough) {
    if (r.id === null) return;
    if (r.active && !window.confirm(t("col_confirm_archive", { name: r.name, n: r.templates }))) return;
    try {
      const n = await catalogApi.archiveSeason(r.id, !r.active);
      setError("");
      setOk(t(r.active ? "col_archived_n" : "col_restored_n", { n }));
      reload();
    } catch (x) {
      setError(catErr(x));
    }
  }

  async function sortByNames() {
    try {
      const done = await catalogApi.seasonsFromNames(true);
      setError("");
      setOk(t("col_from_names_done", { n: done.reduce((s, g) => s + g.templates, 0) }));
      reload();
    } catch (x) {
      setError(catErr(x));
    }
  }

  const shown = (rows ?? []).filter((r) => showArchived || r.active || r.id === null);
  const named = (rows ?? []).filter((r) => r.id !== null);
  const label = (r: SellThrough) => (r.id === null ? t("cat_no_season") : inLang(lang, r.name, r.name_ar));
  const waiting = fromNames.reduce((s, g) => s + g.templates, 0);

  return (
    <div className="collections">
      <div className="toolbar">
        {editable && (
          <button className="primary" onClick={() => setDraft({ id: null, name: "", name_ar: "" })}>
            {t("col_new")}
          </button>
        )}
        <label className="check">
          <input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} />
          {t("col_show_archived")}
        </label>
      </div>
      {error && <p className="msg error" role="alert">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      {editable && waiting > 0 && (
        <div className="msg warn from-names">
          <span>{t("col_from_names_help", { n: waiting, list: fromNames.map((g) => `${g.name} (${g.templates})`).join(", ") })}</span>
          <button onClick={sortByNames}>{t("col_from_names")}</button>
        </div>
      )}

      {draft && (
        <form className="card form" onSubmit={save}>
          <label>
            {t("col_name")}
            <input autoFocus required value={draft.name} placeholder={t("col_name_placeholder")} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
          </label>
          <label>
            {t("col_name_ar")}
            <input dir="rtl" value={draft.name_ar} onChange={(e) => setDraft({ ...draft, name_ar: e.target.value })} />
          </label>
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
            <button type="button" className="ghost" onClick={() => setDraft(null)}>{t("cancel")}</button>
          </div>
        </form>
      )}

      {rows === null ? (
        <p className="empty">{t("till_loading")}</p>
      ) : named.length === 0 ? (
        <p className="empty">{t("col_empty")}</p>
      ) : (
        <section className="card">
          <p className="help">{t("col_help")}</p>
          <div className="table-wrap">
            <table className="table sell-through">
              <thead>
                <tr>
                  <th>{t("cat_season")}</th>
                  <th className="num">{t("col_articles")}</th>
                  <th className="num">{t("col_received")}</th>
                  <th className="num">{t("col_sold")}</th>
                  <th className="st-col">{t("col_sold_pct")}</th>
                  <th className="num">{t("col_stock_left")}</th>
                  <th className="num">{t("col_stock_cost")}</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {shown.map((r) => (
                  <tr key={String(r.id)} className={(r.active ? "" : "off") + (r.id === null ? " no-season" : "")}>
                    <td>
                      {r.id !== null ? (
                        <button type="button" className="link" onClick={() => onOpen(r.id!, !r.active)} title={t("col_open_articles")}>
                          {label(r)}
                        </button>
                      ) : (
                        <span className="muted">{label(r)}</span>
                      )}
                      {!r.active && <span className="badge off">{t("col_archived")}</span>}
                      {r.id !== null && r.name_ar && lang !== "ar" && <div className="muted small" dir="rtl">{r.name_ar}</div>}
                    </td>
                    <td className="num">{r.templates}</td>
                    <td className="num">{qty(r.received)}</td>
                    <td className="num">{qty(r.sold)}</td>
                    <td className="st-col">
                      {r.sold_pct === null ? (
                        <span className="muted">—</span>
                      ) : (
                        <span className="st-bar" title={`${qty(r.sold)} / ${qty(r.received)}`}>
                          <span className="st-track"><span className="st-fill" style={{ width: `${Math.min(100, Math.max(0, r.sold_pct))}%` }} /></span>
                          <strong>{`⁦${r.sold_pct.toLocaleString("fr-FR")} %⁩`}</strong>
                        </span>
                      )}
                    </td>
                    <td className="num">{r.stock_qty === null ? t("stk_blind_on") : qty(r.stock_qty)}</td>
                    <td className="num">{r.stock_cost === null ? "—" : money(r.stock_cost)}</td>
                    <td className="actions">
                      {editable && r.id !== null && (
                        <>
                          <button className="ghost" onClick={() => setDraft({ id: r.id, name: r.name, name_ar: r.name_ar ?? "" })}>
                            {t("col_rename")}
                          </button>
                          <button className="ghost" onClick={() => archive(r)}>
                            {t(r.active ? "col_archive" : "col_restore")}
                          </button>
                        </>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}

      {allowed("report.sales") && named.length > 0 && (
        <>
          <div className="toolbar">
            <PeriodPicker period={sales.period} onChange={sales.setPeriod} />
          </div>
          <SeasonSales filter={sales.filter} />
        </>
      )}
    </div>
  );
}
