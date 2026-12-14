import { useEffect, useState } from "react";
import { CashSource, PAYMENT_METHODS, PaymentMethod, purchaseApi, StatementLine, Summary } from "../../api/purchase";
import { Key, Lang, money, toCentimes, useT } from "../../i18n";

type T = (key: Key, vars?: Record<string, string | number>) => string;

export function nowText() {
  const d = new Date();
  return `${todayIso()} ${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export function todayIso() {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

// "2026-12-11" or "2026-12-11 10:05:00" → 11/12/2026 (10:05 with the time), the same in French and Arabic.
export function dateText(_lang: Lang, s: string | null | undefined, time = false) {
  if (!s) return "";
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/.exec(s);
  if (!m) return s;
  const text = `${m[3]}/${m[2]}/${m[1]}${time && m[4] ? ` ${m[4]}:${m[5]}` : ""}`;
  return `\u2066${text}\u2069`;
}

// What to tell after cancelling a payment, whether its cash went back into a till or not.
export function cancelledText(t: T, r: { till_back: boolean | null }) {
  if (r.till_back === true) return t("pur_cancel_till_back");
  if (r.till_back === false) return t("pur_cancel_till_closed");
  return t("pur_payment_cancelled");
}

export function termsText(t: T, days: number) {
  return days > 0 ? t("pur_terms_days", { n: days }) : t("pur_terms_cash");
}

export function kindText(t: T, l: Pick<StatementLine, "kind" | "doc_id">) {
  if (l.kind === "receipt") return t("pur_kind_receipt", { n: l.doc_id ?? "" });
  if (l.kind === "return") return t("pur_kind_return", { n: l.doc_id ?? "" });
  if (l.kind === "credit") return t("pur_credit_note");
  return t(`pur_kind_${l.kind}` as Key);
}

// Price change against the supplier's last price: "▲ 5,2 %" (dearer) or "▼ 3 %" (cheaper).
export function priceChange(price: number, last: number | null | undefined) {
  if (!last || last <= 0 || price === last) return null;
  const pct = ((price - last) / last) * 100;
  const text = `${pct > 0 ? "▲" : "▼"} ⁦${Math.abs(pct).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %⁩`;
  return { up: pct > 0, text };
}

// Margin on the purchase price, in %.
export function margin(sale: number, cost: number) {
  if (cost <= 0) return null;
  return ((sale - cost) / cost) * 100;
}

export function pct(n: number) {
  return `⁦${n.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %⁩`;
}

export function OrderBadge({ state }: { state: string }) {
  const { t } = useT();
  const tone = state === "received" ? "ok" : state === "partial" || state === "sent" ? "warn" : state === "cancelled" ? "danger" : "off";
  return <span className={`badge ${tone}`}>{t(`pur_state_${state}` as Key)}</span>;
}

export function BalanceText({ value }: { value: number }) {
  const { t } = useT();
  if (value < 0) return <span className="pur-advance">{money(-value)} <span className="badge ok">{t("pur_advance")}</span></span>;
  return <span className={value > 0 ? "debt" : "muted"}>{money(value)}</span>;
}

export function Kpis({ s }: { s: Summary | null }) {
  const { t } = useT();
  if (!s) return null;
  return (
    <div className="pur-kpis">
      <div className="card">
        <span className="muted">{t("pur_kpi_owed")}</span>
        <strong className={s.owed > 0 ? "debt" : ""}>{money(s.owed)}</strong>
        <span className="muted">{t("pur_kpi_suppliers_owed", { n: s.suppliers_owed })}</span>
      </div>
      <div className="card">
        <span className="muted">{t("pur_kpi_late")}</span>
        <strong className={s.late > 0 ? "debt" : ""}>{money(s.late)}</strong>
      </div>
      <div className="card">
        <span className="muted">{t("pur_kpi_month")}</span>
        <strong>{money(s.bought_month)}</strong>
        <span className="muted">{t("pur_kpi_paid")} : {money(s.paid_month)}</span>
      </div>
      <div className="card">
        <span className="muted">{t("pur_kpi_orders")}</span>
        <strong>{s.open_orders}</strong>
      </div>
    </div>
  );
}

// Records a payment to a supplier; `balance` is what we owe now, used to propose the amount.
export function PaymentDialog({
  supplierId,
  supplierName,
  balance,
  onClose,
  onDone,
}: {
  supplierId: number;
  supplierName: string;
  balance: number;
  onClose: () => void;
  onDone: () => void;
}) {
  const { t, err } = useT();
  const [amount, setAmount] = useState(balance > 0 ? String(balance / 100) : "");
  const [method, setMethod] = useState<PaymentMethod>("cash");
  const [reference, setReference] = useState("");
  const [date, setDate] = useState(todayIso());
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // Cash comes out of an open till (its session) or of the safe (null).
  const [tills, setTills] = useState<CashSource[]>([]);
  const [session, setSession] = useState<number | null>(null);
  const cents = toCentimes(amount);
  const till = method === "cash" ? tills.find((x) => x.session_id === session) : undefined;

  useEffect(() => {
    purchaseApi.cashSources().then(setTills, () => {});
  }, []);

  async function submit() {
    setBusy(true);
    try {
      await purchaseApi.pay({
        supplier_id: supplierId, amount: cents, method, reference: method === "cash" ? null : reference || null,
        date: till ? todayIso() : date || null, note: note || null, session_id: till?.session_id ?? null,
      });
      onDone();
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal pur-modal" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()}>
        <h2>{t("pur_new_payment")}</h2>
        <p className="muted">{supplierName} · {t("pur_balance_now", { x: money(balance) })}</p>
        <div className="form">
          <label>
            {t("pur_amount")}
            <input autoFocus inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
          </label>
          <label>
            {t("pur_payment_date")}
            <input type="date" value={till ? todayIso() : date} disabled={!!till} onChange={(e) => setDate(e.target.value)} />
          </label>
          <div className="pur-field pur-wide">
            <span>{t("pur_method")}</span>
            <div className="segmented">
              {PAYMENT_METHODS.map((m) => (
                <button key={m} type="button" className={m === method ? "active" : ""} onClick={() => setMethod(m)}>
                  {t(`pur_method_${m}`)}
                </button>
              ))}
            </div>
          </div>
          {method === "cash" && <CashSourcePick tills={tills} session={session} onChange={setSession} />}
          {method !== "cash" && (
            <label>
              {t("pur_payment_ref")}
              <input value={reference} onChange={(e) => setReference(e.target.value)} />
            </label>
          )}
          <label className="pur-wide">
            {t("stk_note")}
            <input value={note} onChange={(e) => setNote(e.target.value)} />
          </label>
        </div>
        {till && <p className="msg warn">{t("pur_till_out_hint")}</p>}
        {cents > 0 && <p className="muted">{t("pur_balance_after", { x: money(balance - cents) })}</p>}
        {error && <p className="msg error">{error}</p>}
        <div className="form-actions">
          <button className="primary" disabled={busy || cents <= 0} onClick={submit}>{t("pur_pay")}</button>
          <button className="ghost" onClick={onClose}>{t("cancel")}</button>
        </div>
      </div>
    </div>
  );
}

export const WILAYAS = [
  "Adrar", "Chlef", "Laghouat", "Oum El Bouaghi", "Batna", "Béjaïa", "Biskra", "Béchar", "Blida", "Bouira",
  "Tamanrasset", "Tébessa", "Tlemcen", "Tiaret", "Tizi Ouzou", "Alger", "Djelfa", "Jijel", "Sétif", "Saïda",
  "Skikda", "Sidi Bel Abbès", "Annaba", "Guelma", "Constantine", "Médéa", "Mostaganem", "M'Sila", "Mascara", "Ouargla",
  "Oran", "El Bayadh", "Illizi", "Bordj Bou Arréridj", "Boumerdès", "El Tarf", "Tindouf", "Tissemsilt", "El Oued", "Khenchela",
  "Souk Ahras", "Tipaza", "Mila", "Aïn Defla", "Naâma", "Aïn Témouchent", "Ghardaïa", "Relizane", "Timimoun", "Bordj Badji Mokhtar",
  "Ouled Djellal", "Béni Abbès", "In Salah", "In Guezzam", "Touggourt", "Djanet", "El M'Ghair", "El Meniaa",
];

// Where the cash of a supplier payment comes from: the safe / bank (null) or an open till of the store.
export function CashSourcePick({ tills, session, onChange }: { tills: CashSource[]; session: number | null; onChange: (session: number | null) => void }) {
  const { t } = useT();
  return (
    <div className="pur-field pur-wide">
      <span>{t("pur_pay_from")}</span>
      {tills.length === 0 ? (
        <span className="muted">{t("pur_no_open_till")}</span>
      ) : (
        <div className="segmented pur-sources">
          <button type="button" className={session === null ? "active" : ""} onClick={() => onChange(null)}>
            {t("pur_from_safe")}
          </button>
          {tills.map((x) => (
            <button key={x.session_id} type="button" className={x.session_id === session ? "active" : ""} onClick={() => onChange(x.session_id)}>
              {t("pur_from_till", { register: x.register, user: x.user_name, x: money(x.cash) })}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
