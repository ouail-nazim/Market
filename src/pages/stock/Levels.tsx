import { FormEvent, useEffect, useState } from "react";
import { ADJUST_REASONS, AdjustReason, LevelFilter, Named, StockLevel, stockApi } from "../../api/stock";
import { catalogApi, Season } from "../../api/catalog";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { label, qty, toQty, useLabels } from "./common";

type Edit = { kind: "adjust" | "minmax"; p: StockLevel; reason: AdjustReason | ""; qty: string; min: string; max: string };

export default function Levels({ onHistory }: { onHistory: (productId: number) => void }) {
  const { t, err, lang } = useT();
  const { allowed, me } = useAuth();
  const labels = useLabels();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<LevelFilter>("");
  const [stores, setStores] = useState<Named[]>([]);
  const [storeId, setStoreId] = useState<number | null>(me.store_id);
  const [list, setList] = useState<StockLevel[]>([]);
  const [seasons, setSeasons] = useState<Season[]>([]);
  const [seasonId, setSeasonId] = useState<number | null>(null);
  const [edit, setEdit] = useState<Edit | null>(null);
  const [error, setError] = useState("");
  const own = storeId === me.store_id;

  const reload = () => stockApi.levels(query, filter, storeId, seasonId).then(setList, (x) => setError(err(x)));
  useEffect(() => {
    stockApi.stores().then(setStores, () => {});
    catalogApi.listSeasons().then(setSeasons, () => {});
  }, []);
  useEffect(() => {
    reload();
  }, [query, filter, storeId, seasonId]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!edit) return;
    try {
      if (edit.kind === "adjust") {
        if (!edit.reason) throw "reason_required";
        await stockApi.adjust(edit.p.product_id, toQty(edit.qty), edit.reason);
      } else {
        await stockApi.saveReorder(edit.p.product_id, toQty(edit.min || "0"), toQty(edit.max || "0"));
      }
      setEdit(null);
      setError("");
      reload();
    } catch (x) {
      setError(err(x));
    }
  }

  const open = (kind: Edit["kind"], p: StockLevel) =>
    setEdit({ kind, p, reason: "", qty: "", min: String(p.min_qty || ""), max: String(p.max_qty || "") });
  const set = (patch: Partial<Edit>) => setEdit((e) => ({ ...e!, ...patch }));
  const total = list.reduce((s, p) => s + (p.value ?? 0), 0);

  return (
    <>
      <div className="toolbar">
        <input placeholder={t("search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <select value={filter} onChange={(e) => setFilter(e.target.value as LevelFilter)} aria-label={t("stk_status")}>
          <option value="">{t("stk_all")}</option>
          <option value="negative">{t("stk_f_negative")}</option>
          <option value="below_min">{t("stk_f_below_min")}</option>
          <option value="expiring">{t("stk_f_expiring")}</option>
        </select>
        {seasons.length > 0 && (
          <select value={seasonId ?? ""} onChange={(e) => setSeasonId(e.target.value === "" ? null : Number(e.target.value))} aria-label={t("stk_season")}>
            <option value="">{t("stk_all_seasons")}</option>
            <option value="0">{t("stk_no_season")}</option>
            {seasons.map((s) => (
              <option key={s.id} value={s.id}>{label(lang, s)}</option>
            ))}
          </select>
        )}
        {stores.length > 1 && (
          <select value={storeId ?? ""} onChange={(e) => setStoreId(Number(e.target.value))} aria-label={t("store")}>
            {stores.map((s) => (
              <option key={s.id} value={s.id}>{s.name}</option>
            ))}
          </select>
        )}
      </div>
      {!own && <p className="msg ok">{t("stk_other_store")}</p>}
      {list.some((p) => p.blind) && <p className="msg ok">{t("stk_blind_levels")}</p>}
      {error && <p className="msg error">{error}</p>}

      {edit && (
        <form className="card form" onSubmit={submit}>
          <p className="hint">
            <strong>{label(lang, edit.p)}</strong>
            {edit.p.qty !== null && <> · {t("stock")} {qty(edit.p.qty)}</>}
          </p>
          {edit.kind === "adjust" ? (
            <>
              <label>
                {t("stk_reason")}
                <select required value={edit.reason} onChange={(e) => set({ reason: e.target.value as AdjustReason })} autoFocus>
                  <option value="">{t("stk_pick_reason")}</option>
                  {ADJUST_REASONS.map((r) => (
                    <option key={r} value={r}>{labels.reason(r)}</option>
                  ))}
                </select>
              </label>
              <label>
                {edit.reason === "correction" ? t("stk_qty_signed") : t("stk_qty_out")}
                <input required inputMode="decimal" value={edit.qty} onChange={(e) => set({ qty: e.target.value })} />
              </label>
              <p className="hint">{t("stk_correction_hint")}</p>
            </>
          ) : (
            <>
              <label>
                {t("stk_min")}
                <input inputMode="decimal" value={edit.min} onChange={(e) => set({ min: e.target.value })} autoFocus />
              </label>
              <label>
                {t("stk_max")}
                <input inputMode="decimal" value={edit.max} onChange={(e) => set({ max: e.target.value })} />
              </label>
            </>
          )}
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
            <button type="button" className="ghost" onClick={() => setEdit(null)}>{t("cancel")}</button>
          </div>
        </form>
      )}

      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table levels">
            <thead>
              <tr>
                <th>{t("product")}</th>
                <th className="wide">{t("barcode")}</th>
                <th className="num">{t("qty")}</th>
                <th className="num wide">{t("stk_cost")}</th>
                <th className="num">{t("stk_value")}</th>
                <th className="num">{t("stk_minmax")}</th>
                <th>{t("stk_status")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {list.map((p) => (
                <tr key={p.product_id}>
                  <td>{label(lang, p)}</td>
                  <td className="muted wide">{p.barcode}</td>
                  <td className={`num ${p.qty !== null && p.qty < 0 ? "neg" : ""}`}>
                    {p.qty === null ? <span className="badge off">{t("stk_blind_on")}</span> : qty(p.qty)}
                    {p.qty !== null && (p.reserved ?? 0) > 0 && (
                      <div className="muted small">{t("stk_reserved", { r: qty(p.reserved!), a: qty(p.qty - p.reserved!) })}</div>
                    )}
                  </td>
                  <td className="num wide">{money(p.cost_price)}</td>
                  <td className="num">{p.value === null ? "" : money(p.value)}</td>
                  <td className="num muted">{p.min_qty || p.max_qty ? <>{qty(p.min_qty)} / {qty(p.max_qty)}</> : ""}</td>
                  <td>
                    {p.qty !== null && p.qty < 0 && <span className="badge danger">{t("stk_f_negative")}</span>}
                    {p.qty !== null && p.min_qty > 0 && p.qty <= p.min_qty && <span className="badge warn">{t("stk_f_below_min")}</span>}
                    {p.expiring > 0 && <span className="badge d3">{t("stk_f_expiring")}</span>}
                  </td>
                  <td className="actions">
                    <button className="ghost" onClick={() => onHistory(p.product_id)}>{t("stk_tab_history")}</button>
                    {own && allowed("stock.adjust") && (
                      <>
                        <button className="ghost" onClick={() => open("adjust", p)}>{t("stk_adjust")}</button>
                        <button className="ghost" onClick={() => open("minmax", p)}>{t("stk_minmax")}</button>
                      </>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td>{t("total")}</td>
                <td className="wide"></td>
                <td></td>
                <td className="wide"></td>
                <td className="num">{money(total)}</td>
                <td colSpan={3}></td>
              </tr>
            </tfoot>
          </table>
        </div>
      )}
    </>
  );
}
