import { useEffect, useState } from "react";
import { purchaseApi, Summary, SupplierRow } from "../../api/purchase";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { BalanceText, dateText, Kpis, termsText } from "./common";
import SupplierSheet from "./SupplierSheet";

export default function Suppliers({ onOrder }: { onOrder: (supplierId: number) => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [query, setQuery] = useState("");
  const [inactive, setInactive] = useState(false);
  const [list, setList] = useState<SupplierRow[] | null>(null);
  const [summary, setSummary] = useState<Summary | null>(null);
  const [open, setOpen] = useState<number | "new" | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    if (open !== null) return;
    let live = true;
    const timer = setTimeout(() => {
      purchaseApi.suppliers(query, inactive).then((l) => live && setList(l), (x) => setError(err(x)));
    }, 150);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [query, inactive, open]);

  useEffect(() => {
    if (open === null) purchaseApi.summary().then(setSummary, () => {});
  }, [open]);

  if (open !== null)
    return <SupplierSheet id={open === "new" ? null : open} onBack={() => setOpen(null)} onCreated={(id) => setOpen(id)} onOrder={onOrder} />;

  return (
    <>
      <Kpis s={summary} />
      <div className="toolbar">
        <input className="pur-search" value={query} placeholder={t("pur_search_supplier")} onChange={(e) => setQuery(e.target.value)} />
        <label className="pur-field pur-check">
          <input type="checkbox" checked={inactive} onChange={(e) => setInactive(e.target.checked)} />
          {t("pur_show_inactive")}
        </label>
        <span className="spacer" />
        {allowed("purchase.edit") && <button className="primary" onClick={() => setOpen("new")}>{t("pur_new_supplier")}</button>}
      </div>
      {error && <p className="msg error">{error}</p>}
      {list === null ? null : list.length === 0 ? (
        <p className="empty">{query ? t("pur_nothing_found") : t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("pur_supplier")}</th>
                <th>{t("phone")}</th>
                <th>{t("pur_wilaya")}</th>
                <th>{t("pur_terms")}</th>
                <th className="num">{t("pur_products")}</th>
                <th>{t("pur_last_delivery")}</th>
                <th className="num">{t("pur_balance")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((s) => (
                <tr key={s.id} className="clickable" onClick={() => setOpen(s.id)}>
                  <td>
                    <strong>{s.name}</strong>
                    {!s.active && <span className="badge off">{t("pur_inactive")}</span>}
                    {s.contact && <span className="sub">{s.contact}</span>}
                  </td>
                  <td className="nowrap"><bdi dir="ltr">{s.phone}</bdi></td>
                  <td>{s.wilaya}</td>
                  <td className="nowrap">{termsText(t, s.payment_days)}</td>
                  <td className="num">{s.products}</td>
                  <td className="muted nowrap">{dateText(lang, s.last_receipt)}</td>
                  <td className="num">
                    <BalanceText value={s.balance} />
                    {s.overdue > 0 && <span className="badge warn">{t("pur_overdue")}</span>}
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
