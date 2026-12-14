import { FormEvent, useEffect, useState } from "react";
import { ADJUST_REASONS, AdjustReason, Adjustment, stockApi } from "../../api/stock";
import { serialApi } from "../../api/serial";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { label, Picked, ProductSearch, qty, toQty, useLabels } from "./common";

export default function Adjustments() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const labels = useLabels();
  const [list, setList] = useState<Adjustment[]>([]);
  const [product, setProduct] = useState<Picked | null>(null);
  const [reason, setReason] = useState<AdjustReason | "">("");
  const [amount, setAmount] = useState("");
  // Articles followed by serial number: the codes, one per line; the quantity is their number.
  const [codes, setCodes] = useState("");
  const [inStock, setInStock] = useState<string[]>([]);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");

  const reload = () => stockApi.adjustments().then(setList, (x) => setError(err(x)));
  useEffect(() => {
    reload();
  }, []);

  const serials = !!product?.track_serials;
  const codeList = codes.split(/\s+/).filter(Boolean);
  useEffect(() => {
    setCodes("");
    setInStock([]);
    if (product?.track_serials) serialApi.available(product.product_id).then((l) => setInStock(l.map((s) => s.code)), () => {});
  }, [product]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      if (!reason) throw "reason_required";
      if (serials) await stockApi.adjust(product!.product_id, codeList.length || 1, reason, null, codeList);
      else await stockApi.adjust(product!.product_id, toQty(amount), reason);
      setProduct(null);
      setAmount("");
      setReason("");
      setError("");
      setMsg(t("stk_saved"));
      reload();
    } catch (x) {
      setMsg("");
      setError(err(x));
    }
  }

  return (
    <>
      {allowed("stock.adjust") && (
        <div className="toolbar">
          <ProductSearch onPick={setProduct} />
        </div>
      )}
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {product && (
        <form className="card form" onSubmit={submit}>
          <p className="hint">
            <strong>{label(lang, product)}</strong>
            {product.qty !== undefined && <> · {t("stock")} {qty(product.qty)}</>}
          </p>
          <label>
            {t("stk_reason")}
            <select required value={reason} onChange={(e) => setReason(e.target.value as AdjustReason)} autoFocus>
              <option value="">{t("stk_pick_reason")}</option>
              {ADJUST_REASONS.map((r) => (
                <option key={r} value={r}>{labels.reason(r)}</option>
              ))}
            </select>
          </label>
          {serials ? (
            <>
              <label>
                {t("ser_codes")}
                <textarea rows={3} value={codes} onChange={(e) => setCodes(e.target.value)} />
              </label>
              <p className="hint">
                {t("ser_qty_from_codes", { n: codeList.length })} · {t(reason === "correction" ? "ser_correction_hint" : "ser_out_hint")}
              </p>
              {reason !== "correction" && inStock.length > 0 && (
                <div className="toolbar">
                  <span className="muted">{t("ser_pick_in_stock")}</span>
                  {inStock.filter((c) => !codeList.includes(c)).map((c) => (
                    <button type="button" key={c} onClick={() => setCodes([...codeList, c].join("\n"))}>{c}</button>
                  ))}
                </div>
              )}
            </>
          ) : (
            <>
              <label>
                {reason === "correction" ? t("stk_qty_signed") : t("stk_qty_out")}
                <input required inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
              </label>
              <p className="hint">{t("stk_correction_hint")}</p>
            </>
          )}
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
            <button type="button" className="ghost" onClick={() => setProduct(null)}>{t("cancel")}</button>
          </div>
        </form>
      )}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("stk_date")}</th>
                <th>{t("product")}</th>
                <th>{t("stk_reason")}</th>
                <th>{t("stk_lot")}</th>
                <th className="num">{t("qty")}</th>
                <th className="num">{t("stk_value")}</th>
                <th>{t("stk_user")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((m) => (
                <tr key={m.id}>
                  <td className="muted">{m.date}</td>
                  <td>{label(lang, m)}</td>
                  <td>{labels.reason(m.reason)}</td>
                  <td>{m.lot_code}</td>
                  <td className={`num ${m.qty < 0 ? "neg" : "pos"}`}>{qty(m.qty)}</td>
                  <td className="num">{m.unit_cost !== null ? money(Math.round(m.qty * m.unit_cost)) : ""}</td>
                  <td className="muted">{m.user_name}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
