import { useEffect, useState } from "react";
import { stockApi, Valuation as Data } from "../../api/stock";
import { money, useT } from "../../i18n";

// Quantity × weighted average cost; negative quantities count as zero.
export default function Valuation() {
  const { t, err } = useT();
  const [data, setData] = useState<Data | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    stockApi.valuation().then(setData, (x) => setError(err(x)));
  }, []);

  if (error) return <p className="msg error">{error}</p>;
  if (!data) return null;

  return (
    <div className="table-wrap">
      <table className="table">
        <thead>
          <tr>
            <th>{t("store")}</th>
            <th className="num">{t("stk_products_count")}</th>
            <th className="num">{t("stk_value")}</th>
          </tr>
        </thead>
        <tbody>
          {data.stores.map((s) => (
            <tr key={s.store_id}>
              <td>{s.name}</td>
              <td className="num">{s.products}</td>
              <td className="num">{money(s.value)}</td>
            </tr>
          ))}
          {data.transit !== 0 && (
            <tr>
              <td className="muted">{t("stk_transit")}</td>
              <td></td>
              <td className="num">{money(data.transit)}</td>
            </tr>
          )}
        </tbody>
        <tfoot>
          <tr>
            <td colSpan={2}>{t("total")}</td>
            <td className="num">{money(data.total)}</td>
          </tr>
        </tfoot>
      </table>
    </div>
  );
}
