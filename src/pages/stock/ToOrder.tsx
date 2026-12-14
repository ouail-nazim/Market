import { useEffect, useState } from "react";
import { OrderLine, stockApi } from "../../api/stock";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { downloadCsv, label, qty } from "./common";

// Suggestions only: nothing is ordered automatically.
export default function ToOrder() {
  const { t, err, lang } = useT();
  const { me } = useAuth();
  const [list, setList] = useState<OrderLine[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    stockApi.toOrder().then(setList, (x) => setError(err(x)));
  }, []);

  function exportCsv() {
    const store = me.stores.find((s) => s.id === me.store_id)?.name ?? "";
    downloadCsv(`a-commander-${store}-${new Date().toISOString().slice(0, 10)}.csv`, [
      [t("product"), t("barcode"), t("stock"), t("stk_min"), t("stk_max"), t("stk_suggest"), t("stk_cost")],
      ...list.map((l) => [label(lang, l), l.barcode, l.qty, l.min_qty, l.max_qty, l.suggest, (l.cost_price / 100).toFixed(2)]),
    ]);
  }

  const total = list.reduce((s, l) => s + Math.round(l.suggest * l.cost_price), 0);

  return (
    <>
      <div className="toolbar">
        <button onClick={() => window.print()} disabled={!list.length}>{t("stk_print")}</button>
        <button onClick={exportCsv} disabled={!list.length}>{t("stk_export")}</button>
      </div>
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("product")}</th>
                <th>{t("barcode")}</th>
                <th className="num">{t("stock")}</th>
                <th className="num">{t("stk_minmax")}</th>
                <th className="num">{t("stk_suggest")}</th>
                <th className="num">{t("stk_estimated_total")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((l) => (
                <tr key={l.product_id}>
                  <td>{label(lang, l)}</td>
                  <td className="muted">{l.barcode}</td>
                  <td className={`num ${l.qty < 0 ? "neg" : ""}`}>{qty(l.qty)}</td>
                  <td className="num muted">{qty(l.min_qty)} / {qty(l.max_qty)}</td>
                  <td className="num"><strong>{qty(l.suggest)}</strong></td>
                  <td className="num">{money(Math.round(l.suggest * l.cost_price))}</td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={5}>{t("total")}</td>
                <td className="num">{money(total)}</td>
              </tr>
            </tfoot>
          </table>
        </div>
      )}
    </>
  );
}
