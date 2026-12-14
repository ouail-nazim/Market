import { useEffect, useState } from "react";
import { Named, ShelfRow, stockApi, Zones } from "../../api/stock";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { dateText } from "../purchases/common";
import { label } from "./common";

// Where each article sits in this store ("R3-E2"): typed one by one or given to many articles at once.
export default function Shelves() {
  const { t, err, lang } = useT();
  const { can } = useAuth();
  const editable = can("product.edit") || can("stock.adjust");
  const [rows, setRows] = useState<ShelfRow[]>([]);
  const [categories, setCategories] = useState<Named[]>([]);
  const [zones, setZones] = useState<Zones>({ aisles: [], shelves: [] });
  const [query, setQuery] = useState("");
  const [categoryId, setCategoryId] = useState("");
  const [zone, setZone] = useState("");
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [bulk, setBulk] = useState("");
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");

  const load = () =>
    stockApi.shelves(query, categoryId ? Number(categoryId) : null, zone).then(setRows, (x) => setError(err(x)));
  useEffect(() => {
    stockApi.categories().then(setCategories, () => {});
    stockApi.zones().then(setZones, () => {});
  }, []);
  useEffect(() => {
    const timer = setTimeout(load, 200);
    return () => clearTimeout(timer);
  }, [query, categoryId, zone]);

  async function save(ids: number[], shelf: string) {
    try {
      const n = await stockApi.saveShelf(ids, shelf.trim() || null);
      setMsg(t("stk_shelf_saved", { n }));
      setError("");
      setSelected(new Set());
      await load();
      stockApi.zones().then(setZones, () => {});
    } catch (x) {
      setError(err(x));
    }
  }

  const allOn = rows.length > 0 && rows.every((r) => selected.has(r.product_id));

  return (
    <>
      <div className="toolbar">
        <input placeholder={t("stk_search_product")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <select value={categoryId} onChange={(e) => setCategoryId(e.target.value)} aria-label={t("stk_category")}>
          <option value="">{t("stk_category")} : {t("stk_all")}</option>
          {categories.map((c) => <option key={c.id} value={c.id}>{label(lang, c)}</option>)}
        </select>
        <select value={zone} onChange={(e) => setZone(e.target.value)} aria-label={t("stk_zone")}>
          <option value="">{t("stk_all_zones")}</option>
          <option value="-">{t("stk_no_zone")}</option>
          {zones.aisles.map((a) => <option key={a.zone} value={a.zone}>{a.zone} ({a.products})</option>)}
          {zones.shelves.filter((s) => s.shelf.includes("-")).map((s) => <option key={s.shelf} value={s.shelf}>{s.shelf} ({s.products})</option>)}
        </select>
      </div>
      <p className="hint">{t("stk_shelf_hint")}</p>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {editable && selected.size > 0 && (
        <form className="bulk-bar" onSubmit={(e) => (e.preventDefault(), save([...selected], bulk))}>
          <span className="badge ok">{t("stk_selected", { n: selected.size })}</span>
          <input className="shelf-input" value={bulk} placeholder="R3-E2" maxLength={20} aria-label={t("stk_shelf")}
            onChange={(e) => setBulk(e.target.value.toUpperCase())} />
          <button type="submit" className="primary">{t("stk_shelf_apply", { n: selected.size })}</button>
        </form>
      )}
      {rows.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                {editable && (
                  <th>
                    <input type="checkbox" checked={allOn} aria-label={t("stk_all")}
                      onChange={() => setSelected(allOn ? new Set() : new Set(rows.map((r) => r.product_id)))} />
                  </th>
                )}
                <th>{t("product")}</th>
                <th>{t("stk_category")}</th>
                <th>{t("stk_shelf")}</th>
                <th>{t("stk_last_counted")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.product_id}>
                  {editable && (
                    <td>
                      <input type="checkbox" checked={selected.has(r.product_id)} aria-label={label(lang, r)}
                        onChange={() => {
                          const next = new Set(selected);
                          if (next.has(r.product_id)) next.delete(r.product_id);
                          else next.add(r.product_id);
                          setSelected(next);
                        }} />
                    </td>
                  )}
                  <td>
                    <div>{label(lang, r)}</div>
                    <div className="muted small">{r.barcode}</div>
                  </td>
                  <td className="muted">{lang === "ar" && r.category_ar ? r.category_ar : r.category}</td>
                  <td>
                    {editable ? (
                      <input key={`${r.product_id}-${r.shelf}`} className="shelf-input" defaultValue={r.shelf ?? ""} maxLength={20}
                        placeholder="—" aria-label={t("stk_shelf")}
                        onBlur={(e) => {
                          const v = e.target.value.trim().toUpperCase();
                          if (v !== (r.shelf ?? "")) save([r.product_id], v);
                        }}
                        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
                    ) : (
                      r.shelf
                    )}
                  </td>
                  <td className="muted nowrap">{r.last_counted ? dateText(lang, r.last_counted) : t("stk_never_counted")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
