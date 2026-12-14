import { FormEvent, useState } from "react";
import { customersApi, CustomerRow, PAYMENT_METHODS, PaymentMethod } from "../../api/customers";
import { toCentimes, useT } from "../../i18n";
import { Balance, methodKey, Modal, todayIso } from "./common";
import { InvoicePaper, printPaper } from "./print";
import { CashDestination } from "../till/common";

type C = Pick<CustomerRow, "id" | "name" | "balance">;

// A payment on the notebook. With an open till session, cash goes into the drawer.
export function PaymentDialog({ c, onDone, onClose }: { c: C; onDone: () => void; onClose: () => void }) {
  const { t, err } = useT();
  const [amount, setAmount] = useState(c.balance > 0 ? String(c.balance / 100).replace(".", ",") : "");
  const [method, setMethod] = useState<PaymentMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const value = toCentimes(amount);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (busy) return;
    setBusy(true);
    try {
      await customersApi.payment(c.id, value, method, note.trim() || null, method === "cash" ? till : null);
      onDone();
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal title={t("cli_payment_title")} onClose={onClose}>
      <form className="modal-form cli-dialog" onSubmit={submit}>
        <p className="cli-dialog-who">
          <strong>{c.name}</strong>
          <span>
            {t("cli_owes")} : <Balance value={c.balance} />
          </span>
        </p>
        <label>
          {t("amount")}
          <input autoFocus className="big-input" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
        </label>
        <label>
          {t("cli_method")}
          <select value={method} onChange={(e) => setMethod(e.target.value as PaymentMethod)}>
            {PAYMENT_METHODS.map((m) => (
              <option key={m} value={m}>
                {t(methodKey(m))}
              </option>
            ))}
          </select>
        </label>
        {method === "cash" && <CashDestination value={till} onChange={setTill} />}
        <label>
          {t("cli_note")}
          <input value={note} onChange={(e) => setNote(e.target.value)} placeholder={t("cli_note_hint")} />
        </label>
        {value > 0 && (
          <p className="muted">
            {t("cli_after_payment")} <Balance value={c.balance - value} />
          </p>
        )}
        {value > c.balance && c.balance >= 0 && value > 0 && <p className="msg warn">{t("cli_payment_advance")}</p>}
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>
            {t("cancel")}
          </button>
          <button className="primary" type="submit" disabled={busy || value <= 0}>
            {t("cli_payment_do")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

// Debt copied from the paper notebook (with its date), or a correction of the balance.
export function AdjustDialog({ c, onDone, onClose }: { c: C; onDone: () => void; onClose: () => void }) {
  const { t, err } = useT();
  const [mode, setMode] = useState<"opening" | "more" | "less">("opening");
  const [amount, setAmount] = useState("");
  const [date, setDate] = useState(todayIso());
  const [note, setNote] = useState(t("cli_opening_note"));
  const [error, setError] = useState("");
  const value = toCentimes(amount);

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      const signed = mode === "less" ? -value : value;
      await customersApi.adjust(c.id, signed, note.trim(), mode === "opening", mode === "opening" ? date : null);
      onDone();
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <Modal title={t("cli_adjust_title")} onClose={onClose}>
      <form className="modal-form cli-dialog" onSubmit={submit}>
        <p className="cli-dialog-who">
          <strong>{c.name}</strong>
          <span>
            {t("cli_owes")} : <Balance value={c.balance} />
          </span>
        </p>
        <div className="segmented cli-wrap" role="tablist">
          {(["opening", "more", "less"] as const).map((m) => (
            <button
              type="button"
              key={m}
              className={mode === m ? "active" : ""}
              onClick={() => {
                setMode(m);
                setNote(m === "opening" ? t("cli_opening_note") : "");
              }}
            >
              {t(m === "opening" ? "cli_adjust_opening" : m === "more" ? "cli_adjust_more" : "cli_adjust_less")}
            </button>
          ))}
        </div>
        <p className="hint">{t(mode === "opening" ? "cli_adjust_opening_hint" : "cli_adjust_hint")}</p>
        <label>
          {t("amount")}
          <input autoFocus className="big-input" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
        </label>
        {mode === "opening" && (
          <label>
            {t("cli_debt_date")}
            <input type="date" max={todayIso()} value={date} onChange={(e) => setDate(e.target.value)} />
          </label>
        )}
        <label>
          {t("cli_reason")}
          <input required value={note} onChange={(e) => setNote(e.target.value)} />
        </label>
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>
            {t("cancel")}
          </button>
          <button className="primary" type="submit" disabled={value <= 0 || !note.trim()}>
            {t("save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function PointsDialog({ c, points, onDone, onClose }: { c: C; points: number; onDone: () => void; onClose: () => void }) {
  const { t, err } = useT();
  const [sign, setSign] = useState<1 | -1>(1);
  const [value, setValue] = useState("");
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const n = Math.max(0, Math.round(Number(value) || 0));

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      await customersApi.loyaltyAdjust(c.id, sign * n, note.trim());
      onDone();
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <Modal title={t("cli_points_adjust_title")} onClose={onClose}>
      <form className="modal-form cli-dialog" onSubmit={submit}>
        <p className="cli-dialog-who">
          <strong>{c.name}</strong>
          <span>{t("cli_points_n", { n: points })}</span>
        </p>
        <div className="segmented" role="tablist">
          <button type="button" className={sign === 1 ? "active" : ""} onClick={() => setSign(1)}>
            {t("cli_points_add")}
          </button>
          <button type="button" className={sign === -1 ? "active" : ""} onClick={() => setSign(-1)}>
            {t("cli_points_remove")}
          </button>
        </div>
        <label>
          {t("points")}
          <input autoFocus type="number" min={1} inputMode="numeric" value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
        <label>
          {t("cli_reason")}
          <input required value={note} onChange={(e) => setNote(e.target.value)} />
        </label>
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>
            {t("cancel")}
          </button>
          <button className="primary" type="submit" disabled={n <= 0 || !note.trim()}>
            {t("save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}

// Makes (or gives again) the invoice of a ticket and prints it on A4.
export async function printInvoice(lang: "fr" | "ar", saleId: number, customerId: number | null = null) {
  const inv = await customersApi.invoice(saleId, customerId);
  await printPaper(lang, <InvoicePaper inv={inv} />);
  return inv;
}

// For a ticket made without a business customer: pick the company to invoice.
export function InvoiceForDialog({ saleId, onDone, onClose }: { saleId: number; onDone: (n: number, date: string) => void; onClose: () => void }) {
  const { t, err, lang } = useT();
  const [query, setQuery] = useState("");
  const [list, setList] = useState<CustomerRow[]>([]);
  const [error, setError] = useState("");

  async function search(q: string) {
    setQuery(q);
    try {
      const rows = await customersApi.list(q);
      setList(rows.filter((c) => c.nif));
    } catch (x) {
      setError(err(x));
    }
  }

  async function pick(c: CustomerRow) {
    try {
      const inv = await printInvoice(lang, saleId, c.id);
      onDone(inv.number, inv.date);
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <Modal title={t("cli_invoice_for", { id: saleId })} onClose={onClose}>
      <div className="modal-form cli-dialog">
        <p className="hint">{t("cli_invoice_pick_hint")}</p>
        <input autoFocus placeholder={t("cli_search")} value={query} onChange={(e) => search(e.target.value)} />
        <div className="cli-pick">
          {list.map((c) => (
            <button key={c.id} type="button" onClick={() => pick(c)}>
              <strong>{c.name}</strong>
              <small className="muted">
                {t("cli_nif")} {c.nif}
                {c.phone ? <> · <bdi dir="ltr">{c.phone}</bdi></> : ""}
              </small>
            </button>
          ))}
          {query && list.length === 0 && <p className="muted">{t("cli_no_company")}</p>}
        </div>
        {error && <p className="msg error">{error}</p>}
      </div>
    </Modal>
  );
}

