import { useEffect, useRef, useState } from "react";
import { CustomerRow, customersApi, LoyaltySettings } from "../../api/customers";
import { ExchangeBack, LineIn, Method, METHODS, PaymentIn, Quote, SaleResult, tillApi } from "../../api/till";
import { useAuth } from "../../auth";
import { useBusiness } from "../../business";
import { money, toCentimes, useT } from "../../i18n";
import { methodKey, Modal } from "./common";

const KEYS: Record<string, Method> = { F2: "cash", F3: "card", F4: "edahabia", F5: "baridimob", F6: "credit", F7: "voucher", F8: "points" };
const keyOf = (m: Method) => Object.keys(KEYS).find((k) => KEYS[k] === m)!;

// Non-cash payments first, the rest in cash (+ stamp duty, computed by the server).
// In an exchange (`back`: the goods given back), only the difference is paid here.
export default function Payment({
  uid,
  lines,
  customer,
  discount,
  back,
  onPaid,
  onClose,
}: {
  uid: string;
  lines: LineIn[];
  customer: CustomerRow | null;
  discount: number;
  back?: ExchangeBack;
  onPaid: (r: SaleResult) => void;
  onClose: () => void;
}) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const { on } = useBusiness();
  const [payments, setPayments] = useState<PaymentIn[]>([]);
  const [method, setMethod] = useState<Method>("cash");
  const [input, setInput] = useState("");
  const [quote, setQuote] = useState<Quote | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const [loyalty, setLoyalty] = useState<LoyaltySettings | null>(null);
  useEffect(() => {
    if (customer) customersApi.loyaltySettings().then(setLoyalty, () => {});
  }, []);

  useEffect(() => {
    const cid = customer?.id ?? null;
    (back
      ? tillApi.exchangeQuote(back, lines, cid, discount, payments).then((q) => ({ ...q, goods: Math.max(0, q.difference) }))
      : tillApi.quote(lines, cid, discount, payments)
    ).then(setQuote, (e) => setError(err(e)));
  }, [payments]);
  // The field shows once the first quote is in: focus it then, or the amount typed is lost.
  useEffect(() => field.current?.focus(), [method, payments, !!quote]);

  // Customer credit and loyalty points switched off (Administration › Activité): their keys are not offered.
  const usable = METHODS.filter((m) => (m !== "credit" || (allowed("pos.credit_sale") && on("credit")))
    && (m !== "points" || (loyalty?.enabled !== false && on("loyalty"))));
  const paid = payments.reduce((s, p) => s + p.amount, 0);
  const remaining = quote ? quote.goods - paid : 0;
  const tendered = input.trim() ? toCentimes(input) : quote?.cash_due ?? 0;
  // Points the customer can still spend on this ticket, in centimes.
  const usedPoints = payments.filter((p) => p.method === "points").reduce((s, p) => s + p.amount, 0);
  const pointsWorth = customer && loyalty ? Math.max(0, customer.points * loyalty.points_value - usedPoints) : 0;
  const pointsOk = !!customer && !!loyalty && customer.points >= loyalty.min_redeem;
  const creditAfter = customer ? customer.balance + payments.filter((p) => p.method === "credit").reduce((s, p) => s + p.amount, 0) : 0;
  const overLimit = !!customer && (!customer.credit_allowed || (customer.credit_limit > 0 && creditAfter > customer.credit_limit));

  function pick(m: Method) {
    if (!usable.includes(m)) return;
    if ((m === "credit" || m === "points") && !customer) return setError(t("till_customer_needed"));
    setError("");
    setMethod(m);
    setInput("");
  }

  async function finish(cash: number) {
    if (!quote || busy) return;
    setBusy(true);
    try {
      const all = quote.cash_part > 0 ? [...payments, { method: "cash" as const, amount: 0, tendered: cash }] : payments;
      const sale = { uid, lines, customer_id: customer?.id ?? null, discount, payments: all };
      onPaid(await (back ? tillApi.exchange(uid, back, sale) : tillApi.createSale(sale)));
    } catch (e) {
      setError(err(e));
    }
    setBusy(false);
  }

  function enter() {
    if (method === "cash") return finish(tendered);
    let amount = Math.min(input.trim() ? toCentimes(input) : remaining, remaining);
    if (method === "points" && loyalty) {
      // Whole points only: never more than the customer has.
      amount = Math.min(amount, pointsWorth);
      amount -= amount % loyalty.points_value;
    }
    if (amount <= 0) return;
    setPayments((ps) => [...ps, { method, amount }]);
    setMethod("cash");
    setInput("");
  }

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (KEYS[e.key]) pick(KEYS[e.key]);
      else if (e.key === "F9") finish(tendered);
      else return;
      e.preventDefault();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const quick = quote
    ? [...new Set([10000, 50000, 100000, 200000].map((n) => Math.ceil(quote.cash_due / n) * n))].filter((v) => v > quote.cash_due)
    : [];

  return (
    <Modal title={t("till_payment_title")} onClose={onClose} wide>
      {quote && (
        <div className="pay-grid">
          <div className="pay-methods">
            {usable.map((m) => (
              <button key={m} className={method === m ? "primary" : ""} onClick={() => pick(m)}>
                <kbd>{keyOf(m)}</kbd> {t(methodKey(m))}
              </button>
            ))}
          </div>
          <div className="pay-figures">
            <div className="paper-row">
              <span>{t(back ? "till_exchange_to_pay" : "till_goods")}</span>
              <strong>{money(quote.goods)}</strong>
            </div>
            {payments.map((p, i) => (
              <div key={i} className="paper-row">
                <span>
                  <button className="ghost small" onClick={() => setPayments((ps) => ps.filter((_, j) => j !== i))}>
                    ✕
                  </button>{" "}
                  {t(methodKey(p.method))}
                </span>
                <span>− {money(p.amount)}</span>
              </div>
            ))}
            <div className="paper-row">
              <span>{t("till_cash_part")}</span>
              <span>{money(quote.cash_part)}</span>
            </div>
            {quote.stamp_duty > 0 && (
              <div className="paper-row">
                <span>{t("till_stamp_duty")}</span>
                <span>+ {money(quote.stamp_duty)}</span>
              </div>
            )}
            {customer && (method === "points" || method === "credit") && (
              <div className={`msg ${method === "credit" && overLimit ? "warn" : "ok"} till-pay-info`}>
                {method === "points" &&
                  (pointsOk
                    ? t("till_points_available", { n: customer.points, x: money(pointsWorth) })
                    : t("till_points_min", { n: loyalty?.min_redeem ?? 0 }))}
                {method === "credit" &&
                  (customer.credit_allowed
                    ? t("till_credit_info", {
                        balance: money(customer.balance),
                        limit: customer.credit_limit ? money(customer.credit_limit) : t("till_no_limit"),
                      })
                    : t("till_credit_not_allowed"))}
                {method === "credit" && overLimit && customer.credit_allowed && ` · ${t("till_credit_over")}`}
              </div>
            )}
            <div className="pay-due">
              <span>{t("till_cash_due")}</span>
              <strong>{money(quote.cash_due)}</strong>
            </div>
            <form
              className="till-amount"
              onSubmit={(e) => {
                e.preventDefault();
                enter();
              }}
            >
              <label>
                {method === "cash" ? t("till_tendered") : t("till_amount_for", { method: t(methodKey(method)) })}
                <input
                  ref={field}
                  className="big-input"
                  inputMode="decimal"
                  placeholder={((method === "cash" ? quote.cash_due : remaining) / 100).toFixed(2).replace(".", ",")}
                  value={input}
                  onChange={(e) => setInput(e.target.value)}
                />
              </label>
              <button className="primary big" type="submit" disabled={busy}>
                {method === "cash" ? `F9 ${t("till_ok")}` : t("till_add_payment")}
              </button>
            </form>
            {method === "cash" && quote.cash_part > 0 && (
              <>
                <div className="quick-cash">
                  <button onClick={() => finish(quote.cash_due)}>{t("till_exact")}</button>
                  {quick.map((v) => (
                    <button key={v} onClick={() => finish(v)}>
                      {money(v)}
                    </button>
                  ))}
                </div>
                <div className="pay-change">
                  <span>{t("till_change_due")}</span>
                  <strong>{money(Math.max(0, tendered - quote.cash_due))}</strong>
                </div>
              </>
            )}
          </div>
        </div>
      )}
      {error && <p className="msg error">{error}</p>}
    </Modal>
  );
}
