import { FormEvent, useEffect, useState } from "react";
import { AdjustReason, stockApi } from "../../api/stock";
import { SERIAL_STATES, SerialDetail, SerialRow, SerialState, serialApi } from "../../api/serial";
import { useAuth } from "../../auth";
import { Key, money, useT } from "../../i18n";
import { label, useLabels } from "./common";
import "./stock.css";

const BADGE: Record<SerialState, string> = { in_stock: "ok", sold: "off", returned_supplier: "off", defective: "warn", lost: "danger", in_transit: "warn" };

export function SerialBadge({ state }: { state: SerialState }) {
  const { t } = useT();
  return <span className={`badge ${BADGE[state]}`}>{t(`ser_state_${state}` as Key)}</span>;
}

export function Warranty({ s }: { s: Pick<SerialRow, "state" | "warranty_months" | "warranty_until" | "under_warranty"> }) {
  const { t } = useT();
  if (s.state !== "sold") return <span className="muted">{s.warranty_months ? `${s.warranty_months} m` : ""}</span>;
  if (!s.warranty_until) return <span className="muted">{t("ser_no_warranty")}</span>;
  return (
    <span>
      {s.warranty_until} <span className={`badge ${s.under_warranty ? "ok" : "off"}`}>{t(s.under_warranty ? "ser_under_warranty" : "ser_warranty_over")}</span>
    </span>
  );
}

// The serials of the shop, or of one article (product sheet); a click opens the whole story of the serial.
export default function Serials({ productId = null }: { productId?: number | null }) {
  const { t, err, lang } = useT();
  const [query, setQuery] = useState("");
  const [state, setState] = useState<SerialState | "">("");
  // null while loading: "no serial" only once the answer for the current filters is in.
  const [list, setList] = useState<SerialRow[] | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [error, setError] = useState("");

  const load = (live = () => true) =>
    serialApi.list(query, productId, state).then((l) => live() && (setList(l), setError("")), (x) => live() && setError(err(x)));
  const reload = () => load();
  useEffect(() => {
    // An older answer (other variant, other search) must not replace the current one.
    let live = true;
    const timer = setTimeout(() => load(() => live), 200);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [query, state, productId]);

  // A scanned IMEI that matches exactly opens at once.
  function onEnter() {
    const code = query.replace(/\s/g, "").toUpperCase();
    if (list?.some((s) => s.code === code)) setOpen(code);
  }

  return (
    <>
      <div className="toolbar">
        <input
          placeholder={t("ser_search")}
          value={query}
          autoFocus={!productId}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), onEnter())}
        />
        <select value={state} onChange={(e) => setState(e.target.value as SerialState | "")} aria-label={t("stk_status")}>
          <option value="">{t("ser_all_states")}</option>
          {SERIAL_STATES.map((s) => (
            <option key={s} value={s}>{t(`ser_state_${s}` as Key)}</option>
          ))}
        </select>
      </div>
      {error && <p className="msg error">{error}</p>}
      {open && <SerialCard code={open} onClose={() => setOpen(null)} onChanged={reload} />}
      {list === null ? null : list.length === 0 ? (
        <p className="empty">{t("ser_none")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("ser_code")}</th>
                {!productId && <th>{t("product")}</th>}
                <th>{t("stk_status")}</th>
                <th>{t("ser_store")}</th>
                <th>{t("ser_received")}</th>
                <th>{t("ser_sale")}</th>
                <th>{t("ser_warranty")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((s) => (
                <tr key={s.id} className="clickable" onClick={() => setOpen(s.code)}>
                  <td><strong className="nowrap">{s.code}</strong></td>
                  {!productId && <td>{label(lang, s)}</td>}
                  <td><SerialBadge state={s.state} /></td>
                  <td>{s.store}</td>
                  <td className="muted">{s.received?.slice(0, 10)} {s.supplier}</td>
                  <td className="muted">{s.sold_at?.slice(0, 10)} {s.customer}</td>
                  <td><Warranty s={s} /></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

// Changes made by hand go through a stock adjustment, so the stock follows and the change is audited.
function SerialCard({ code, onClose, onChanged }: { code: string; onClose: () => void; onChanged: () => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const labels = useLabels();
  const [s, setS] = useState<SerialDetail | null>(null);
  const [notes, setNotes] = useState("");
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");

  const load = () =>
    serialApi.get(code).then(
      (d) => (setS(d), setNotes(d.notes ?? "")),
      (x) => setError(err(x)),
    );
  useEffect(() => {
    load();
  }, [code]);

  async function change(qty: number, reason: AdjustReason) {
    if (!s || !window.confirm(t("ser_confirm", { code: s.code }))) return;
    try {
      await stockApi.adjust(s.product_id, qty, reason, null, [s.code]);
      setMsg(t("stk_saved"));
      setError("");
      load();
      onChanged();
    } catch (x) {
      setMsg("");
      setError(err(x));
    }
  }

  async function saveNotes(e: FormEvent) {
    e.preventDefault();
    try {
      await serialApi.notes(code, notes.trim() || null);
      setMsg(t("stk_saved"));
      setError("");
    } catch (x) {
      setError(err(x));
    }
  }

  const canAdjust = allowed("stock.adjust");
  return (
    <div className="card serial-card">
      <div className="toolbar">
        <h3>
          {code} {s && <SerialBadge state={s.state} />}
        </h3>
        <span className="spacer" />
        <button type="button" className="ghost" onClick={onClose} aria-label={t("cancel")}>✕</button>
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {s && (
        <>
          <div className="table-wrap">
            <table className="table">
              <tbody>
                <tr><th>{t("product")}</th><td>{label(lang, s)}</td></tr>
                <tr><th>{t("ser_store")}</th><td>{s.store}</td></tr>
                <tr>
                  <th>{t("ser_received")}</th>
                  <td>
                    {s.received ?? ""} {s.supplier && `· ${s.supplier}`} {s.unit_cost !== null && `· ${t("ser_cost")} ${money(s.unit_cost)}`}
                  </td>
                </tr>
                {s.sale_id && (
                  <tr>
                    <th>{t("ser_sale")}</th>
                    <td>
                      {s.sold_at} · {t("ser_ticket", { id: s.sale_id })} {s.sale_price !== null && `· ${money(s.sale_price)}`} {s.customer && `· ${s.customer}`}
                    </td>
                  </tr>
                )}
                <tr><th>{t("ser_warranty")}</th><td><Warranty s={s} /></td></tr>
              </tbody>
            </table>
          </div>
          {canAdjust && (
            <div className="toolbar">
              {s.state === "in_stock" && (
                <>
                  <button type="button" onClick={() => change(1, "breakage")}>{t("ser_act_defective")}</button>
                  <button type="button" onClick={() => change(1, "theft")}>{t("ser_act_lost")}</button>
                </>
              )}
              {["defective", "lost", "returned_supplier"].includes(s.state) && (
                <button type="button" onClick={() => change(1, "correction")}>{t("ser_act_back")}</button>
              )}
            </div>
          )}
          {canAdjust && (
            <form onSubmit={saveNotes}>
              <label>
                {t("ser_notes")}
                <textarea rows={2} value={notes} onChange={(e) => setNotes(e.target.value)} />
              </label>
              <div className="form-actions">
                <button type="submit">{t("save")}</button>
              </div>
            </form>
          )}
          {!canAdjust && s.notes && <p className="hint">{s.notes}</p>}
          <h4>{t("ser_history")}</h4>
          <div className="table-wrap">
            <table className="table">
              <tbody>
                {s.moves.map((m, i) => (
                  <tr key={i}>
                    <td className="muted nowrap">{m.date}</td>
                    <td>{labels.reason(m.reason)}</td>
                    <td><SerialBadge state={m.state} /></td>
                    <td className="muted">{m.sale_id ? t("ser_ticket", { id: m.sale_id }) : m.ref?.startsWith("receipt:") ? t("pur_kind_receipt", { n: m.ref.slice(8) }) : m.ref}</td>
                    <td className="muted">{m.user_name}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </div>
  );
}
