import { useEffect, useState } from "react";
import { Lot, stockApi } from "../../api/stock";
import { useAuth } from "../../auth";
import { Key, useT } from "../../i18n";
import { label, qty } from "./common";

export default function Lots() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [list, setList] = useState<Lot[]>([]);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");

  const reload = () => stockApi.lots().then(setList, (x) => setError(err(x)));
  useEffect(() => {
    reload();
  }, []);

  async function run(action: () => Promise<string>) {
    try {
      setMsg(await action());
      setError("");
      reload();
    } catch (x) {
      setMsg("");
      setError(err(x));
    }
  }

  const expired = list.filter((l) => l.level === "expired");
  const soon = list.filter((l) => l.level === "d3" || l.level === "d7");

  return (
    <>
      {(expired.length > 0 || soon.length > 0) && (
        <p className={`msg ${expired.length ? "error" : "ok"}`}>{t("stk_alerts", { expired: expired.length, soon: soon.length })}</p>
      )}
      {expired.length > 0 && allowed("stock.adjust") && (
        <div className="toolbar">
          <button
            className="primary"
            onClick={() =>
              window.confirm(t("stk_confirm_remove_expired")) &&
              run(async () => t("stk_removed", { n: await stockApi.removeExpired() }))
            }
          >
            {t("stk_remove_expired")}
          </button>
        </div>
      )}
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("product")}</th>
                <th>{t("stk_lot")}</th>
                <th>{t("stk_expiry")}</th>
                <th className="num">{t("qty")}</th>
                <th>{t("stk_status")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {list.map((l) => (
                <tr key={l.lot_id}>
                  <td>{label(lang, l)}</td>
                  <td>{l.code}</td>
                  <td>{l.expiry}</td>
                  <td className="num">{l.qty === null ? <span className="muted">{t("stk_blind_on")}</span> : qty(l.qty)}</td>
                  <td>
                    {l.level !== "ok" && <span className={`badge ${l.level}`}>{t(`stk_level_${l.level}` as Key)}</span>}
                    {l.days_left !== null && l.level !== "expired" && <span className="muted">{t("stk_days_left", { n: l.days_left })}</span>}
                  </td>
                  <td className="actions">
                    {l.level === "expired" && l.qty !== null && allowed("stock.adjust") && (
                      <button
                        className="ghost"
                        onClick={() => run(async () => (await stockApi.adjust(l.product_id, l.qty!, "expired", l.lot_id), t("stk_saved")))}
                      >
                        {t("stk_remove")}
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
