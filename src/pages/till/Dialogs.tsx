import { FormEvent, useEffect, useState } from "react";
import { customersApi, CustomerRow, PAYMENT_METHODS } from "../../api/customers";
import { ExchangeBack, ExchangeQuote, HeldRow, newUid, SaleResult, SaleRow, TicketData, tillApi } from "../../api/till";
import { useAuth } from "../../auth";
import { Key, money, toCentimes, useT } from "../../i18n";
import { Modal } from "./common";

// Search by name, phone or card (a scanned card picks the customer at once); a new neighbour is added here too.
export function CustomerPicker({ onPick, onClose }: { onPick: (c: CustomerRow | null) => void; onClose: () => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [query, setQuery] = useState("");
  const [list, setList] = useState<CustomerRow[]>([]);
  const [adding, setAdding] = useState(false);
  const [phone, setPhone] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    const id = setTimeout(() => customersApi.list(query).then(setList, () => {}), 120);
    return () => clearTimeout(id);
  }, [query]);

  async function enter() {
    const card = query.trim() ? await customersApi.byCard(query).catch(() => null) : null;
    if (card) return onPick(card);
    if (list.length === 1) onPick(list[0]);
  }

  async function add(e: FormEvent) {
    e.preventDefault();
    try {
      const id = await customersApi.save({
        id: null, name: query.trim(), phone: phone.trim() || null, address: null, loyalty_card: null, kind: "person", nif: null,
        rc: null, nis: null, ai: null, credit_allowed: false, credit_limit: 0, price_list_id: null, notes: null, active: true,
      });
      const found = (await customersApi.list(query.trim())).find((c) => c.id === id);
      if (found) onPick(found);
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <Modal title={t("customer")} onClose={onClose} wide>
      <input
        autoFocus
        className="big-input"
        placeholder={t("till_search_customer")}
        value={query}
        onChange={(e) => (setQuery(e.target.value), setAdding(false))}
        onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), enter())}
      />
      {adding ? (
        <form className="till-form" onSubmit={add}>
          <label>
            {t("phone")}
            <input autoFocus type="tel" inputMode="tel" value={phone} onChange={(e) => setPhone(e.target.value)} />
          </label>
          <p className="hint">{t("till_new_customer_hint")}</p>
          {error && <p className="msg error">{error}</p>}
          <button className="primary big" type="submit">
            {t("till_new_customer_do", { name: query.trim() })}
          </button>
        </form>
      ) : (
        <div className="pick-list">
          <button onClick={() => onPick(null)}>{t("till_walk_in")}</button>
          {list.map((c) => (
            <button key={c.id} onClick={() => onPick(c)}>
              <strong>
                {c.name}
                {c.kind !== "person" && <span className="badge ok">{t(`cli_kind_${c.kind}` as Key)}</span>}
                {c.over_limit && <span className="badge danger">{t("cli_over_limit")}</span>}
              </strong>
              <small className="muted">
                {c.phone ? `${c.phone} · ` : ""}
                {customerLine(t, c)}
              </small>
            </button>
          ))}
          {query.trim().length >= 2 && allowed("customer.create") && (
            <button className="ghost" onClick={() => setAdding(true)}>
              + {t("till_new_customer_do", { name: query.trim() })}
            </button>
          )}
        </div>
      )}
    </Modal>
  );
}

type CustomerShort = Pick<CustomerRow, "balance" | "credit_limit" | "points"> & Partial<Pick<CustomerRow, "credit_allowed">>;

export const customerLine = (t: ReturnType<typeof useT>["t"], c: CustomerShort) =>
  `${t("till_balance", {
    balance: money(c.balance),
    limit: c.credit_allowed === false ? t("cli_credit_no") : c.credit_limit ? money(c.credit_limit) : t("till_no_limit"),
  })} · ${t("till_points_of", { points: c.points })}`;

export function HeldList({ onResume, onClose }: { onResume: (id: number) => void; onClose: () => void }) {
  const { t } = useT();
  const [rows, setRows] = useState<HeldRow[] | null>(null);
  useEffect(() => {
    tillApi.held().then(setRows);
  }, []);
  return (
    <Modal title={t("till_held")} onClose={onClose}>
      {rows?.length === 0 && <p className="empty">{t("till_no_held")}</p>}
      <div className="pick-list">
        {rows?.map((h) => (
          <button key={h.id} onClick={() => onResume(h.id)}>
            <strong>
              {h.created.slice(11, 16)} · {h.label || t("till_walk_in")}
            </strong>
            <small className="muted">
              {t("till_units", { n: h.units ?? h.lines, l: h.lines })} · {h.user}
            </small>
          </button>
        ))}
      </div>
    </Modal>
  );
}

export function CashMove({ onDone, onClose }: { onDone: () => void; onClose: () => void }) {
  const { t, err } = useT();
  const [kind, setKind] = useState<"in" | "out">("out");
  const [amount, setAmount] = useState("");
  const [reason, setReason] = useState("");
  const [error, setError] = useState("");
  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      await tillApi.cashMovement(kind, toCentimes(amount), reason);
      onDone();
    } catch (x) {
      setError(err(x));
    }
  }
  return (
    <Modal title={t("till_cash_move")} onClose={onClose}>
      <form className="till-form" onSubmit={submit}>
        <div className="toolbar segmented">
          {(["in", "out"] as const).map((k) => (
            <button type="button" key={k} className={kind === k ? "primary" : ""} onClick={() => setKind(k)}>
              {t(k === "in" ? "till_cash_in" : "till_cash_out")}
            </button>
          ))}
        </div>
        <label>
          {t("amount")}
          <input autoFocus className="big-input" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
        </label>
        <label>
          {t("till_reason")}
          <input value={reason} onChange={(e) => setReason(e.target.value)} />
        </label>
        {error && <p className="msg error">{error}</p>}
        <button className="primary big" type="submit">
          {t("till_ok")}
        </button>
      </form>
    </Modal>
  );
}

export function CustomerPayment({ onDone, onClose }: { onDone: () => void; onClose: () => void }) {
  const { t, err } = useT();
  const [customer, setCustomer] = useState<CustomerRow | null>(null);
  const [amount, setAmount] = useState("");
  const [method, setMethod] = useState<string>("cash");
  const [error, setError] = useState("");
  if (!customer) return <CustomerPicker onPick={(c) => (c ? setCustomer(c) : onClose())} onClose={onClose} />;
  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      await tillApi.customerPayment(customer!.id!, toCentimes(amount), method);
      onDone();
    } catch (x) {
      setError(err(x));
    }
  }
  return (
    <Modal title={t("till_customer_payment")} onClose={onClose}>
      <form className="till-form" onSubmit={submit}>
        <p>
          <strong>{customer.name}</strong>
          <br />
          <span className="muted">{customerLine(t, customer)}</span>
        </p>
        <label>
          {t("amount")}
          <input autoFocus className="big-input" inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
        </label>
        <div className="segmented till-refund-to" role="tablist" aria-label={t("cli_method")}>
          {PAYMENT_METHODS.map((m) => (
            <button type="button" key={m} className={method === m ? "active" : ""} onClick={() => setMethod(m)}>
              {t(`cli_method_${m}` as Key)}
            </button>
          ))}
        </div>
        {error && <p className="msg error">{error}</p>}
        <button className="primary big" type="submit">
          {t("till_ok")}
        </button>
      </form>
    </Modal>
  );
}

// Refund of lines of an earlier ticket, paid back the way it was paid: credit first to the notebook.
// With onExchange, the lines chosen are the goods given back of an exchange: the new goods are scanned next.
export function Refund({ onDone, onClose, onExchange }: {
  onDone: (r: SaleResult) => void;
  onClose: () => void;
  onExchange?: (ticket: TicketData, back: ExchangeBack) => void;
}) {
  const { t, err, lang } = useT();
  const [number, setNumber] = useState("");
  const [recent, setRecent] = useState<SaleRow[]>([]);
  const [ticket, setTicket] = useState<TicketData | null>(null);
  const [qty, setQty] = useState<Record<number, number>>({});
  // Serial lines brought back broken: set aside as defective instead of back in stock.
  const [defective, setDefective] = useState<Record<number, boolean>>({});
  const [error, setError] = useState("");
  const [uid] = useState(newUid);
  // Credit above the customer's current debt: the amount, then the manager's choice (cash or advance).
  const [over, setOver] = useState(0);

  useEffect(() => {
    tillApi.sales().then((rows) => setRecent(rows.filter((r) => r.kind === "sale").slice(0, 12)));
  }, []);

  async function load(id: number) {
    setError("");
    try {
      const found = await tillApi.ticket(id);
      if (onExchange && found.kind === "sale" && found.lines.every((l) => l.qty - l.refunded <= 0)) return setError(err("refund_qty_exceeded"));
      if (found.kind !== "sale") return setError(err("not_refundable"));
      setTicket(found);
      setQty({});
      setOver(0);
    } catch (x) {
      setError(err(x));
    }
  }

  const chosen = () =>
    Object.entries(qty)
      .filter(([, q]) => q > 0)
      .map(([id, q]) => ({ line_id: Number(id), qty: q, defective: !!defective[Number(id)] }));

  async function submit(excess?: "cash" | "advance") {
    setError("");
    try {
      const lines = chosen();
      onDone(await tillApi.refund({ uid, origin_id: ticket!.id, lines }, excess));
    } catch (x) {
      const code = String(x);
      if (code.startsWith("refund_credit_excess:")) return setOver(Number(code.split(":")[1]) || 0);
      setError(err(x));
    }
  }

  const left = (l: TicketData["lines"][number]) => Math.max(0, l.qty - l.refunded);
  const onCredit = !!ticket?.customer_id && !!ticket?.payments.some((p) => p.method === "credit");
  const pointsPaid = ticket?.payments.filter((p) => p.method === "points").reduce((s, p) => s + p.amount, 0) ?? 0;
  const amount = ticket
    ? ticket.lines.reduce((s, l) => {
        const paid = l.total - (ticket.subtotal ? Math.trunc((ticket.discount * l.total) / ticket.subtotal) : 0);
        return s + Math.round(((qty[l.id] || 0) / l.qty) * paid);
      }, 0)
    : 0;

  return (
    <Modal title={t(onExchange ? "till_exchange_title" : "till_refund")} onClose={onClose} wide>
      {onExchange && !ticket && <p className="hint">{t("till_exchange_hint")}</p>}
      <form
        className="toolbar"
        onSubmit={(e) => {
          e.preventDefault();
          // A scanned ticket barcode carries its number; "#12" or "n° 12" typed work too.
          const id = Number(number.replace(/\D/g, ""));
          if (id) load(id);
        }}
      >
        <input autoFocus inputMode="numeric" placeholder={t("till_ticket_number")} value={number} onChange={(e) => setNumber(e.target.value)} />
        <button type="submit">{t("till_find")}</button>
      </form>
      {!ticket && (
        <div className="pick-list">
          <span className="muted">{t("till_recent")}</span>
          {recent.map((s) => (
            <button key={s.id} onClick={() => load(s.id)}>
              <strong>
                #{s.id} · {money(s.total)}
              </strong>
              <small className="muted">
                {s.date} {s.customer ? `· ${s.customer}` : ""}
              </small>
            </button>
          ))}
        </div>
      )}
      {ticket && (
        <>
          <p>
            <strong>{t("till_ticket", { id: ticket.id })}</strong> · {ticket.date} · {money(ticket.total)}
          </p>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("product")}</th>
                  <th className="num">{t("till_refundable")}</th>
                  <th className="num">{t("till_refund_qty")}</th>
                </tr>
              </thead>
              <tbody>
                {ticket.lines.map((l) => (
                  <tr key={l.id}>
                    <td>
                      {(lang === "ar" && l.name_ar) || l.name}
                      {l.serials?.map((s) => (
                        <small key={s.code} className="muted"> · {t("ser_imei", { x: s.code })}</small>
                      ))}
                      {!!l.serials?.length && !!qty[l.id] && (
                        <label className="muted">
                          {" "}
                          <input type="checkbox" checked={!!defective[l.id]} onChange={(e) => setDefective({ ...defective, [l.id]: e.target.checked })} />{" "}
                          {t("ser_defective")}
                        </label>
                      )}
                    </td>
                    <td className="num">{left(l)}</td>
                    <td className="num">
                      <div className="qty">
                        <input
                          type="number"
                          min={0}
                          max={left(l)}
                          step="any"
                          value={qty[l.id] ?? ""}
                          onChange={(e) => setQty({ ...qty, [l.id]: Math.min(left(l), Math.max(0, Number(e.target.value) || 0)) })}
                        />
                        <button type="button" onClick={() => setQty({ ...qty, [l.id]: left(l) })}>
                          {t("till_all")}
                        </button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {onCredit && <p className="hint">{t(onExchange ? "till_exchange_credit_hint" : "till_refund_credit_hint", { name: ticket.customer ?? "" })}</p>}
          {pointsPaid > 0 && <p className="hint">{t("till_refund_points_hint")}</p>}
          {onExchange ? (
            <button className="primary big" disabled={!chosen().length} onClick={() => onExchange(ticket, { origin_id: ticket.id, lines: chosen() })}>
              {t("till_exchange_next")} · {money(amount)}
            </button>
          ) : over > 0 ? (
            <div className="till-refund-to">
              <p className="msg warn">{t("till_refund_excess", { x: money(over), name: ticket.customer ?? "" })}</p>
              <div className="toolbar">
                <button type="button" className="primary" onClick={() => submit("cash")}>
                  {t("till_refund_excess_cash", { x: money(over) })}
                </button>
                <button type="button" onClick={() => submit("advance")}>
                  {t("till_refund_excess_advance", { x: money(over) })}
                </button>
                <button type="button" className="link" onClick={() => setOver(0)}>
                  {t("cancel")}
                </button>
              </div>
            </div>
          ) : (
            <button className="primary big" disabled={amount <= 0} onClick={() => submit()}>
              {t(onCredit ? "till_refund_do_credit" : "till_refund_do")} · {money(amount)}
            </button>
          )}
        </>
      )}
      {error && <p className="msg error">{error}</p>}
    </Modal>
  );
}

// End of an exchange when the new goods cost less than (or as much as) the goods given back: what comes off
// the debt of a credit ticket, then the money back in cash or kept as an advance on the customer's notebook.
export function ExchangeSettle({ quote, customer, onDone, onClose }: {
  quote: ExchangeQuote;
  customer: { name: string } | null;
  onDone: (to: "cash" | "advance") => Promise<void>;
  onClose: () => void;
}) {
  const { t } = useT();
  const [busy, setBusy] = useState(false);
  const name = customer?.name ?? "";
  async function done(to: "cash" | "advance") {
    if (busy) return;
    setBusy(true);
    await onDone(to);
    setBusy(false);
  }
  return (
    <Modal title={t("till_exchange")} onClose={onClose}>
      <div className="pay-figures">
        <div className="paper-row">
          <span>{t("till_exchange_value_back")}</span>
          <strong>{money(quote.returned)}</strong>
        </div>
        <div className="paper-row">
          <span>{t("till_exchange_new")}</span>
          <strong>{money(quote.goods)}</strong>
        </div>
        {quote.points_back > 0 && <p className="hint">{t("till_exchange_points_back", { x: money(quote.points_back) })}</p>}
        {quote.debt_back > 0 && <p className="msg ok">{t("till_exchange_debt_back", { x: money(quote.debt_back), name })}</p>}
        {(quote.money_back > 0 || !quote.debt_back) && (
          <div className="pay-due">
            <span>{quote.money_back > 0 ? t("till_exchange_to_give") : t("till_exchange_even")}</span>
            <strong>{money(quote.money_back)}</strong>
          </div>
        )}
      </div>
      {quote.money_back > 0 ? (
        <div className="toolbar till-exchange-back">
          <button className="primary big" autoFocus disabled={busy} onClick={() => done("cash")}>
            {t("till_exchange_back_cash", { x: money(quote.money_back) })}
          </button>
          {customer ? (
            <button className="big" disabled={busy} onClick={() => done("advance")}>
              {t("till_exchange_back_advance", { x: money(quote.money_back), name })}
            </button>
          ) : (
            <p className="hint">{t("till_exchange_advance_needs_customer")}</p>
          )}
        </div>
      ) : (
        <button className="primary big" autoFocus disabled={busy} onClick={() => done("cash")}>
          {t("till_exchange_do")}
        </button>
      )}
    </Modal>
  );
}
