import { useEffect, useState } from "react";
import { MoveRow, Named, stockApi } from "../../api/stock";
import { money, useT } from "../../i18n";
import { label, Picked, ProductSearch, qty, useLabels } from "./common";

export default function History({ productId }: { productId: number | null }) {
  const { t, err, lang } = useT();
  const labels = useLabels();
  const [product, setProduct] = useState<{ id: number; name: string; name_ar: string | null } | null>(null);
  const [stores, setStores] = useState<Named[]>([]);
  const [storeId, setStoreId] = useState("");
  const [moves, setMoves] = useState<MoveRow[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    stockApi.stores().then(setStores, () => {});
  }, []);
  useEffect(() => {
    if (productId === null) return;
    // Name of the product opened from the stock levels.
    stockApi.levels("").then((all) => {
      const p = all.find((x) => x.product_id === productId);
      setProduct({ id: productId, name: p?.name ?? `#${productId}`, name_ar: p?.name_ar ?? null });
    }, () => setProduct({ id: productId, name: `#${productId}`, name_ar: null }));
  }, [productId]);
  useEffect(() => {
    if (!product) return;
    stockApi.history(product.id, storeId ? Number(storeId) : null).then(setMoves, (x) => setError(err(x)));
  }, [product, storeId]);

  const pick = (p: Picked) => setProduct({ id: p.product_id, name: p.name, name_ar: p.name_ar });

  return (
    <>
      <div className="toolbar">
        <ProductSearch onPick={pick} />
        {stores.length > 1 && (
          <select value={storeId} onChange={(e) => setStoreId(e.target.value)} aria-label={t("store")}>
            <option value="">{t("stk_all_stores")}</option>
            {stores.map((s) => (
              <option key={s.id} value={s.id}>{s.name}</option>
            ))}
          </select>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {!product ? (
        <p className="empty">{t("stk_pick_product_history")}</p>
      ) : (
        <>
          <div className="head">
            <h2>{label(lang, product)}</h2>
          </div>
          {moves.some((m) => m.blind) && <p className="msg ok">{t("stk_blind_levels")}</p>}
          {moves.length === 0 ? (
            <p className="empty">{t("nothing_yet")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("stk_date")}</th>
                    <th>{t("stk_location")}</th>
                    <th>{t("stk_reason")}</th>
                    <th>{t("stk_reference")}</th>
                    <th>{t("stk_lot")}</th>
                    <th className="num">{t("qty")}</th>
                    <th className="num">{t("stk_unit_cost")}</th>
                    <th className="num">{t("stk_balance")}</th>
                    <th>{t("stk_user")}</th>
                  </tr>
                </thead>
                <tbody>
                  {moves.map((m) => (
                    <tr key={m.id}>
                      <td className="muted">{m.date}</td>
                      <td>{m.location}</td>
                      <td>{labels.reason(m.reason)}</td>
                      <td className="muted">{m.ref}</td>
                      <td>{m.lot_code}</td>
                      <td className={`num ${m.qty < 0 ? "neg" : "pos"}`}>{qty(m.qty)}</td>
                      <td className="num">{m.unit_cost !== null ? money(m.unit_cost) : ""}</td>
                      <td className={`num ${m.balance !== null && m.balance < 0 ? "neg" : ""}`}>{qty(m.balance)}</td>
                      <td className="muted">{m.user_name}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
    </>
  );
}
