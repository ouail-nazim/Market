import { useEffect, useState } from "react";
import {
  CashSource, Expense, EXPENSE_CATEGORIES, ExpenseCategory, Expenses as Data, expensesApi, ExpenseSource, purchaseApi,
} from "../../api/purchase";
import { useAuth } from "../../auth";
import { Key, money, toCentimes, useT } from "../../i18n";
import { CashSourcePick, cancelledText, dateText, todayIso } from "./common";

export const EXPENSES_EDIT = "expenses.edit";
export const EXPENSES_VIEW = "expenses.view";

const monthOf = (iso: string) => iso.slice(0, 7);
const lastDay = (month: string) => {
  const [y, m] = month.split("-").map(Number);
  return `${month}-${String(new Date(y, m, 0).getDate()).padStart(2, "0")}`;
};
// The 12 months up to `month`, for the monthly totals.
const yearBefore = (month: string) => {
  const [y, m] = month.split("-").map(Number);
  const d = new Date(y, m - 12, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-01`;
};

// Charges of the shop (rent, electricity, wages, transport…) month by month.
export default function Expenses() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [month, setMonth] = useState(monthOf(todayIso()));
  const [data, setData] = useState<Data | null>(null);
  const [year, setYear] = useState<Data["months"]>([]);
  const [adding, setAdding] = useState(false);
  const [paying, setPaying] = useState<Expense | null>(null);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const [version, setVersion] = useState(0);
  const edit = allowed(EXPENSES_EDIT);

  useEffect(() => {
    expensesApi.list(`${month}-01`, lastDay(month)).then(setData, (x) => setError(err(x)));
    expensesApi.list(yearBefore(month), lastDay(month)).then((d) => setYear(d.months), () => {});
  }, [month, version]);

  const done = (text: string) => {
    setMsg(text);
    setError("");
    setVersion((v) => v + 1);
  };

  async function cancel(e: Expense) {
    if (!window.confirm(t("exp_cancel_confirm", { x: money(e.amount) }))) return;
    try {
      const r = await expensesApi.cancel(e.id);
      done(r.till_back === null ? t("exp_cancelled") : cancelledText(t, r));
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <>
      <div className="toolbar">
        <input type="month" aria-label={t("exp_month")} value={month} onChange={(e) => e.target.value && setMonth(e.target.value)} />
        <span className="spacer" />
        {edit && <button className="primary" onClick={() => setAdding(true)}>{t("exp_new")}</button>}
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {data && (
        <div className="pur-kpis">
          <div className="card">
            <span className="muted">{t("exp_month_total")}</span>
            <strong>{money(data.total)}</strong>
          </div>
          <div className="card">
            <span className="muted">{t("exp_unpaid_total")}</span>
            <strong className={data.unpaid > 0 ? "debt" : ""}>{money(data.unpaid)}</strong>
            <span className="muted">{t("exp_unpaid_hint")}</span>
          </div>
          {data.by_category.slice(0, 2).map((c) => (
            <div className="card" key={c.category}>
              <span className="muted">{t(`exp_cat_${c.category}` as Key)}</span>
              <strong>{money(c.amount)}</strong>
            </div>
          ))}
        </div>
      )}
      {data && data.expenses.length === 0 ? (
        <p className="empty">{t("exp_none")}</p>
      ) : (
        data && (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("exp_date")}</th>
                  <th>{t("exp_category")}</th>
                  <th>{t("exp_label")}</th>
                  <th>{t("exp_paid_from")}</th>
                  <th className="num">{t("pur_amount")}</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {data.expenses.map((e) => (
                  <tr key={e.id} className={e.cancelled ? "cancelled" : ""}>
                    <td className="nowrap">{dateText(lang, e.date)}</td>
                    <td>{t(`exp_cat_${e.category}` as Key)}</td>
                    <td>
                      {e.label}
                      {e.reference && <span className="sub">{e.reference}</span>}
                    </td>
                    <td>
                      <SourceText e={e} />
                      {e.cancelled ? <span className="badge off">{t("exp_cancelled_badge")}</span> : null}
                    </td>
                    <td className="num">{money(e.amount)}</td>
                    <td className="actions">
                      {edit && !e.cancelled && e.source === "unpaid" && (
                        <button className="primary" onClick={() => setPaying(e)}>{t("pur_pay")}</button>
                      )}
                      {edit && !e.cancelled && (
                        <button className="ghost" onClick={() => cancel(e)}>{t("exp_cancel")}</button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )
      )}
      {data && data.by_category.length > 0 && (
        <>
          <h3 className="pur-section-title">{t("exp_by_category")}</h3>
          <div className="table-wrap">
            <table className="table">
              <tbody>
                {data.by_category.map((c) => (
                  <tr key={c.category}>
                    <td>{t(`exp_cat_${c.category}` as Key)}</td>
                    <td className="num">{money(c.amount)}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <td>{t("total")}</td>
                  <td className="num">{money(data.total)}</td>
                </tr>
              </tfoot>
            </table>
          </div>
        </>
      )}
      {year.length > 0 && (
        <>
          <h3 className="pur-section-title">{t("exp_by_month")}</h3>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("exp_month")}</th>
                  <th className="num">{t("exp_month_total")}</th>
                  <th className="num">{t("exp_unpaid_col")}</th>
                </tr>
              </thead>
              <tbody>
                {year.map((m) => (
                  <tr key={m.month}>
                    <td className="nowrap">{`⁦${m.month.slice(5)}/${m.month.slice(0, 4)}⁩`}</td>
                    <td className="num">{money(m.total)}</td>
                    <td className="num">{m.unpaid ? money(m.unpaid) : ""}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
      {adding && <ExpenseDialog onClose={() => setAdding(false)} onDone={() => (setAdding(false), done(t("exp_saved")))} />}
      {paying && (
        <ExpenseDialog pay={paying} onClose={() => setPaying(null)} onDone={() => (setPaying(null), done(t("exp_paid")))} />
      )}
    </>
  );
}

function SourceText({ e }: { e: Expense }) {
  const { t, lang } = useT();
  if (e.source === "unpaid") return <span className="badge warn">{t("exp_source_unpaid")}</span>;
  const where = e.source === "till" ? e.till ?? t("exp_source_till") : t(`exp_source_${e.source}` as Key);
  return (
    <>
      {where}
      {e.paid_date && e.paid_date !== e.date && <span className="sub">{t("exp_paid_on", { d: dateText(lang, e.paid_date) })}</span>}
    </>
  );
}

// A new charge, or the payment of a charge entered as still to pay (`pay`).
function ExpenseDialog({ pay, onClose, onDone }: { pay?: Expense; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const [category, setCategory] = useState<ExpenseCategory>("rent");
  const [label, setLabel] = useState("");
  const [amount, setAmount] = useState("");
  const [date, setDate] = useState(todayIso());
  // Cash comes from the safe (no session) or an open till (CashSourcePick); "bank" and "unpaid" need no till.
  const [mode, setMode] = useState<"cash" | "bank" | "unpaid">("cash");
  const [reference, setReference] = useState("");
  const [tills, setTills] = useState<CashSource[]>([]);
  const [session, setSession] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const cents = pay ? pay.amount : toCentimes(amount);
  const till = mode === "cash" ? tills.find((x) => x.session_id === session) : undefined;
  const source: ExpenseSource = mode === "cash" ? (till ? "till" : "safe") : mode;
  const modes: (typeof mode)[] = pay ? ["cash", "bank"] : ["cash", "bank", "unpaid"];

  useEffect(() => {
    purchaseApi.cashSources().then((l) => {
      setTills(l);
    }, () => {});
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  async function submit() {
    setBusy(true);
    try {
      const paid = { source, reference: source === "bank" ? reference || null : null, session_id: till?.session_id ?? null };
      if (pay) await expensesApi.pay(pay.id, paid);
      else await expensesApi.add({ ...paid, category, label: label || null, amount: cents, date: source === "till" ? todayIso() : date || null });
      onDone();
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  const ready = cents > 0;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal pur-modal" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()}>
        <h2>{pay ? t("exp_pay_title") : t("exp_new")}</h2>
        {pay && (
          <p className="muted">
            {t(`exp_cat_${pay.category}` as Key)} {pay.label ? `· ${pay.label}` : ""} · {money(pay.amount)}
          </p>
        )}
        <div className="form">
          {!pay && (
            <>
              <label>
                {t("exp_category")}
                <select autoFocus value={category} onChange={(e) => setCategory(e.target.value as ExpenseCategory)}>
                  {EXPENSE_CATEGORIES.map((c) => (
                    <option key={c} value={c}>{t(`exp_cat_${c}` as Key)}</option>
                  ))}
                </select>
              </label>
              <label>
                {t("pur_amount")}
                <input inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
              </label>
              <label>
                {t("exp_label")}
                <input value={label} placeholder={t("exp_label_hint")} onChange={(e) => setLabel(e.target.value)} />
              </label>
              <label>
                {t("exp_date")}
                <input type="date" value={source === "till" ? todayIso() : date} disabled={source === "till"} onChange={(e) => setDate(e.target.value)} />
              </label>
            </>
          )}
          <div className="pur-field pur-wide">
            <span>{t("exp_paid_from")}</span>
            <div className="segmented">
              {modes.map((m) => (
                <button key={m} type="button" className={m === mode ? "active" : ""} onClick={() => setMode(m)}>
                  {t(`exp_source_${m}` as Key)}
                </button>
              ))}
            </div>
          </div>
          {mode === "cash" && <CashSourcePick tills={tills} session={session} onChange={setSession} />}
          {source === "bank" && (
            <label>
              {t("pur_payment_ref")}
              <input value={reference} onChange={(e) => setReference(e.target.value)} />
            </label>
          )}
        </div>
        {till && <p className="msg warn">{t("pur_till_out_hint")}</p>}
        {source === "unpaid" && <p className="muted">{t("exp_unpaid_hint")}</p>}
        {error && <p className="msg error">{error}</p>}
        <div className="form-actions">
          <button className="primary" disabled={busy || !ready} onClick={submit}>{pay ? t("pur_pay") : t("save")}</button>
          <button className="ghost" onClick={onClose}>{t("cancel")}</button>
        </div>
      </div>
    </div>
  );
}
