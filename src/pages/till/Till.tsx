import Icon from "../../components/Icon";
import { useEffect, useRef, useState } from "react";
import { customersApi, CustomerRow } from "../../api/customers";
import {
  ExchangeBack, ExchangeQuote, ExchangeResult, LineIn, newUid, Quote, Report, SaleResult, SessionHeader, TicketData, TillProduct, tillApi,
} from "../../api/till";
import { useAuth } from "../../auth";
import { useBusiness } from "../../business";
import { Key, money, useT } from "../../i18n";
import { AmountDialog, articleCount, Modal } from "./common";
import { InvoiceForDialog, printInvoice } from "../customers/Dialogs";
import { CashMove, CustomerPayment, CustomerPicker, customerLine, ExchangeSettle, HeldList, Refund } from "./Dialogs";
import Payment from "./Payment";
import SerialPick from "./SerialPick";
import { PrintArea, printSoon, ReportPaper } from "./Print";
import { CloseSession } from "./Session";
import Weigh, { WeighItem } from "./Weigh";

interface CartLine {
  key: string;
  product_id: number;
  name: string;
  name_ar: string | null;
  qty: number;
  label_total: number | null;
  label?: string | null;
  price: number | null;
  discount: number;
  // Missing on tickets held before these fields existed: treated as a piece article.
  by_weight?: boolean;
  uom?: string;
  // Article followed by serial number: one line per unit, with its serial (IMEI).
  serial?: string;
  track_serials?: boolean;
}

interface Held {
  uid: string;
  lines: CartLine[];
  customer: CustomerRow | null;
  discount: number;
}

type Dialog =
  | "qty" | "line_discount" | "price" | "ticket_discount" | "customer" | "pay" | "held"
  | "refund" | "cash" | "customer_payment" | "close" | "cancel" | "invoice" | "exchange" | "exchange_settle" | { x: Report }
  | { weigh: WeighItem & { uom: string }; line?: number }
  | { serial: { product_id: number; name: string; name_ar: string | null; uom: string } };

// Same limit as the server (till.rs MAX_LINE_QTY).
const MAX_LINE_QTY = 10_000;

const KG = (qty: number) => qty.toLocaleString("fr-FR", { minimumFractionDigits: 3, maximumFractionDigits: 3 });

// Shortcuts shown on screen; F-keys work whenever no dialog is open.
const SHORTCUTS: [string, Key][] = [
  ["F2", "till_qty_title"],
  ["F3", "till_discount"],
  ["F4", "till_change_customer"],
  ["F5", "price"],
  ["F6", "till_ticket_discount"],
  ["F7", "till_hold"],
  ["F8", "till_held"],
  ["F9", "till_pay"],
  ["F10", "till_pay_exact"],
];

export default function Till({
  session,
  denominations,
  onClosed,
}: {
  session: SessionHeader & { register_id: number; auto_print: boolean; post_name?: string | null };
  denominations: number[];
  onClosed: (z: Report) => void;
}) {
  const { t, err, lang } = useT();
  const { allowed, can } = useAuth();
  const { on } = useBusiness();
  const [uid, setUid] = useState(newUid);
  const [cart, setCart] = useState<CartLine[]>([]);
  const [selected, setSelected] = useState(-1);
  const [customer, setCustomer] = useState<CustomerRow | null>(null);
  const [discount, setDiscount] = useState(0);
  const [quote, setQuote] = useState<Quote | ExchangeQuote | null>(null);
  // An exchange in progress: the goods given back from an earlier ticket; the cart holds the new goods.
  const [exchange, setExchange] = useState<{ ticket: TicketData; back: ExchangeBack } | null>(null);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<TillProduct[]>([]);
  // Result chosen with ↑↓ in the search list; Enter adds it.
  const [hit, setHit] = useState(-1);
  const [dialog, setDialog] = useState<Dialog | null>(null);
  // warn: shown in orange, the sale goes on (an article reserved for a customer).
  const [message, setMessage] = useState<{ ok: boolean; text: string; warn?: boolean } | null>(null);
  const [last, setLast] = useState<{ change: number; ticket: TicketData } | null>(null);
  const [print, setPrint] = useState<{ ticket?: TicketData; report?: Report }>({});
  const [autoPrint, setAutoPrint] = useState(session.auto_print);
  const input = useRef<HTMLInputElement>(null);

  const lineIns: LineIn[] = cart.map(({ product_id, qty, label_total, label, price, discount, serial }) => ({
    product_id, qty, label_total, label, price, discount, serials: serial ? [serial] : undefined,
  }));
  const sel = cart[selected];
  const label = (l: { name: string; name_ar: string | null }) => (lang === "ar" && l.name_ar) || l.name;
  const fail = (e: unknown) => setMessage({ ok: false, text: err(e) });

  useEffect(() => {
    if (exchange) return void tillApi.exchangeQuote(exchange.back, lineIns, customer?.id ?? null, discount).then(setQuote, fail);
    if (!cart.length) return setQuote(null);
    tillApi.quote(lineIns, customer?.id ?? null, discount).then(setQuote, fail);
  }, [cart, customer, discount, exchange]);
  const xq = exchange && quote && "difference" in quote ? quote : null;

  // A dialog takes the keyboard: nothing typed for it may land in the scan field behind.
  useEffect(() => {
    if (!dialog) input.current?.focus();
    else if (document.activeElement === input.current) input.current?.blur();
  }, [dialog, cart, last, message]);

  useEffect(() => setHit(-1), [results]);

  // The line just scanned or chosen stays in sight on a long ticket.
  useEffect(() => {
    document.querySelector(".till-lines tr.selected")?.scrollIntoView({ block: "nearest" });
  }, [selected, cart.length]);

  useEffect(() => {
    const q = query.trim();
    if (q.length < 2 || /^[\d*.,]+$/.test(q)) return setResults([]);
    const id = setTimeout(() => tillApi.search(q.replace(/^\d+([.,]\d+)?\*/, "")).then(setResults, () => {}), 150);
    return () => clearTimeout(id);
  }, [query]);

  function reset() {
    setCart([]);
    setSelected(-1);
    setCustomer(null);
    setDiscount(0);
    setExchange(null);
    setUid(newUid());
  }

  // The customer of a ticket stays the customer of its exchange (its notebook, its points).
  async function startExchange(ticket: TicketData, back: ExchangeBack) {
    setDialog(null);
    setMessage(null);
    setLast(null);
    if (ticket.customer_id) {
      const rows = await customersApi.list(ticket.customer ?? "").catch(() => []);
      setCustomer(rows.find((c) => c.id === ticket.customer_id) ?? null);
    }
    setExchange({ ticket, back });
  }

  function cancelExchange() {
    if (exchange?.ticket.customer_id) setCustomer(null);
    setExchange(null);
  }

  function pickCustomer() {
    if (exchange?.ticket.customer_id) return setMessage({ ok: false, text: t("till_exchange_customer_locked") });
    setDialog("customer");
  }

  function pay() {
    if (!cart.length) return;
    if (!exchange) return setDialog("pay");
    if (xq) setDialog(xq.difference > 0 ? "pay" : "exchange_settle");
  }

  async function settleExchange(to: "cash" | "advance") {
    try {
      await paid(await tillApi.exchange(uid, exchange!.back, { lines: lineIns, customer_id: customer?.id ?? null, discount, payments: [] }, to));
    } catch (e) {
      setDialog(null);
      fail(e);
    }
  }

  // Each guarded action asks the server first: it audits it and asks a manager when the role needs one.
  async function guarded(action: string, details: unknown, then: () => void) {
    try {
      await tillApi.authorize(action, uid, details);
      setMessage(null);
      then();
    } catch (e) {
      fail(e);
    }
  }

  function add(item: {
    product_id: number; name: string; name_ar: string | null; qty: number; label_total: number | null; label?: string;
    by_weight: boolean; uom: string; serial?: string; track_serials?: boolean; stock_qty?: number; reserved?: number;
  }) {
    setMessage(null);
    setLast(null);
    if (item.qty > MAX_LINE_QTY) return setMessage({ ok: false, text: t("err_qty_too_big") });
    if (item.uom === "unit" && !item.label_total && !Number.isInteger(item.qty)) {
      return setMessage({ ok: false, text: t("till_whole_only") });
    }
    if (item.track_serials && !item.serial) return setDialog({ serial: item });
    if (item.serial && cart.some((l) => l.serial === item.serial)) return setMessage({ ok: false, text: t("ser_in_cart") });
    if (item.serial) item = { ...item, qty: 1 };
    // Units held for reservations are not free stock: warn, but do not block the sale.
    if (item.reserved && item.stock_qty != null) {
      const inCart = cart.filter((l) => l.product_id === item.product_id).reduce((n, l) => n + l.qty, 0);
      const free = item.stock_qty - item.reserved;
      if (free - inCart - item.qty < 0) {
        setMessage({ ok: false, warn: true, text: t("till_reserved_warn", { name: label(item), n: +item.reserved.toFixed(3), free: +Math.max(0, free).toFixed(3) }) });
      }
    }
    setCart((ls) => {
      // Each weighing and each serial is its own line; pieces of the same article add up.
      const i = ls.findIndex((l) => l.product_id === item.product_id && !l.label_total && !item.label_total && l.price == null && !item.by_weight
        && !l.serial && !item.serial);
      if (i >= 0) {
        setSelected(i);
        return ls.map((l, j) => (j === i ? { ...l, qty: +(l.qty + item.qty).toFixed(3) } : l));
      }
      setSelected(ls.length);
      return [...ls, { ...item, key: crypto.randomUUID(), price: null, discount: 0 }];
    });
  }

  const fromProduct = (p: TillProduct, qty: number) => ({
    product_id: p.id, name: p.name, name_ar: p.name_ar, qty, label_total: null, by_weight: p.by_weight, uom: p.uom,
    track_serials: p.track_serials, stock_qty: p.stock_qty, reserved: p.reserved,
  });

  // A weighed article without a scale label asks its weight, unless "0,750*code" already gave it.
  function pick(p: TillProduct, mult: number | null) {
    setQuery("");
    setResults([]);
    if (p.by_weight && mult === null) {
      return setDialog({ weigh: { product_id: p.id, name: p.name, name_ar: p.name_ar, uom: p.uom } });
    }
    add(fromProduct(p, mult ?? 1));
  }

  async function onEnter() {
    const q = query.trim();
    if (!q) return;
    const m = q.match(/^(\d+(?:[.,]\d+)?)\*(.+)$/);
    const mult = m ? Number(m[1].replace(",", ".")) : null;
    if (results[hit]) return pick(results[hit], mult);
    const code = m ? m[2].trim() : q;
    // The scanner may already type the next code while this one is looked up: clear the field now,
    // give the text back only when nothing was found and nothing new was typed.
    setQuery("");
    // An unknown barcode is not given back: the next scan would be glued to it.
    const giveBack = () => !/^\d+$/.test(code) && setQuery((typed) => typed || q);
    try {
      const hit = await tillApi.scan(code);
      if (hit) {
        if (hit.by_weight && !hit.weighed && mult === null) {
          setResults([]);
          return setDialog({ weigh: { product_id: hit.product_id, name: hit.name, name_ar: hit.name_ar, uom: hit.uom } });
        }
        return add({ ...hit, qty: hit.label_total ? hit.qty : +(hit.qty * (mult ?? 1)).toFixed(3), label: hit.label_total ? code : undefined });
      }
      // A loyalty card scanned on the till picks the customer.
      const card = mult === null ? await customersApi.byCard(code).catch(() => null) : null;
      if (card) {
        setResults([]);
        setCustomer(card);
        return setMessage({ ok: true, text: t("till_customer_set", { name: card.name }) });
      }
      const found = results.length ? results : await tillApi.search(code);
      if (found.length === 1) return pick(found[0], mult);
      giveBack();
      setResults(found);
      if (!found.length) setMessage({ ok: false, text: /^\d+$/.test(code) ? t("till_code_not_found", { code }) : t("not_found") });
    } catch (e) {
      giveBack();
      fail(e);
    }
  }

  function setLine(i: number, patch: Partial<CartLine>) {
    setMessage(null);
    setCart((ls) => ls.map((l, j) => (j === i ? { ...l, ...patch } : l)));
  }

  function removeLine(i: number) {
    const l = cart[i];
    guarded("pos.delete_line", { name: l.name, qty: l.qty }, () => {
      setCart((ls) => ls.filter((_, j) => j !== i));
      setSelected(Math.min(i, cart.length - 2));
    });
  }

  // A lower quantity removes goods already scanned: same right as deleting a line.
  function changeQty(i: number, qty: number) {
    const l = cart[i];
    if (!l || !Number.isFinite(qty)) return;
    if (qty <= 0) return removeLine(i);
    if (l.serial && qty > 1) return setMessage({ ok: false, text: t("err_scan_the_serial") });
    if (qty >= l.qty) return setLine(i, { qty });
    guarded("pos.delete_line", { name: l.name, from: l.qty, to: qty }, () => setLine(i, { qty }));
  }

  // F2: a weighed line asks its weight again, a piece line a whole quantity.
  function editQty() {
    if (!sel || sel.label_total || sel.serial) return;
    if (sel.by_weight)
      return setDialog({ weigh: { product_id: sel.product_id, name: sel.name, name_ar: sel.name_ar, uom: sel.uom ?? "kg" }, line: selected });
    setDialog("qty");
  }

  async function hold() {
    if (!cart.length) return;
    if (exchange) return setMessage({ ok: false, text: t("till_exchange_busy") });
    try {
      await tillApi.hold(customer?.name ?? null, { uid, lines: cart, customer, discount } satisfies Held);
      reset();
    } catch (e) {
      fail(e);
    }
  }

  async function resume(id: number) {
    setDialog(null);
    if (cart.length || exchange) return setMessage({ ok: false, text: t(exchange ? "till_exchange_busy" : "till_held_busy") });
    try {
      const h = await tillApi.resume<Held>(id);
      setUid(h.uid);
      setCart(h.lines);
      setCustomer(h.customer);
      setDiscount(h.discount);
      setSelected(h.lines.length - 1);
    } catch (e) {
      fail(e);
    }
  }

  async function paid(r: SaleResult) {
    setDialog(null);
    reset();
    const x = "refund_id" in r ? (r as ExchangeResult) : null;
    setMessage({ ok: true, text: (x && exchangeText(x)) ?? refundText(r) ?? t("till_sale_saved", { id: r.id, total: money(r.total) }) });
    try {
      const ticket = await tillApi.ticket(r.id);
      // The money handed back: the change, or what an exchange gives back in cash.
      setLast({ change: r.change + (x?.cash_back ?? 0), ticket });
      setPrint({ ticket });
      if (autoPrint) printSoon();
    } catch (e) {
      fail(e);
    }
  }

  // A refund says where the money went: cash, the customer's notebook, points.
  function refundText(r: SaleResult) {
    if (r.total >= 0) return null;
    const parts = [
      r.cash ? t("till_refund_part_cash", { x: money(-r.cash) }) : "",
      r.credit ? t("till_refund_part_credit", { x: money(-r.credit) }) : "",
      r.points ? t("till_refund_part_points", { x: money(-r.points) }) : "",
      r.advance ? t("till_refund_part_advance") : "",
    ].filter(Boolean);
    return t("till_refund_saved_parts", { id: r.id, parts: parts.join(" · ") || money(-r.total) });
  }

  // An exchange says what the customer paid or got back, and where.
  function exchangeText(r: ExchangeResult) {
    const parts = [
      r.difference > 0 ? t("till_exchange_part_paid", { x: money(r.difference + r.stamp_duty) }) : "",
      r.cash_back ? t("till_refund_part_cash", { x: money(r.cash_back) }) : "",
      r.advance_back ? t("till_exchange_part_advance", { x: money(r.advance_back) }) : "",
      r.debt_back ? t("till_refund_part_credit", { x: money(r.debt_back) }) : "",
      r.points_back ? t("till_refund_part_points", { x: money(r.points_back) }) : "",
    ].filter(Boolean);
    return t("till_exchange_saved", { id: r.id, parts: parts.join(" · ") || t("till_exchange_part_even") });
  }

  async function invoiceLast() {
    if (!last) return;
    const tk = last.ticket;
    if (tk.kind !== "sale") return;
    if (!tk.customer_id && !tk.invoice) return setDialog("invoice");
    try {
      const inv = await printInvoice(lang, tk.id);
      setLast({ ...last, ticket: { ...tk, invoice: `${inv.date.slice(0, 4)}/${String(inv.number).padStart(5, "0")}` } });
    } catch (e) {
      if (String(e) === "customer_required" || String(e) === "nif_required") setDialog("invoice");
      else fail(e);
    }
  }

  async function payExact() {
    if (!cart.length) return;
    if (exchange && (!xq || xq.difference <= 0)) return pay();
    try {
      const sale = { uid, lines: lineIns, customer_id: customer?.id ?? null, discount, payments: [{ method: "cash" as const, amount: 0 }] };
      await paid(await (exchange ? tillApi.exchange(uid, exchange.back, sale) : tillApi.createSale(sale)));
    } catch (e) {
      fail(e);
    }
  }

  async function xReport() {
    try {
      setDialog({ x: await tillApi.xReport() });
    } catch (e) {
      fail(e);
    }
  }

  async function toggleAutoPrint(on: boolean) {
    setAutoPrint(on);
    try {
      await tillApi.setAutoPrint(session.register_id, on);
    } catch (e) {
      setAutoPrint(!on);
      fail(e);
    }
  }

  async function openDrawer() {
    try {
      await tillApi.openDrawer();
      setMessage({ ok: true, text: t("till_drawer_opened") });
    } catch (e) {
      fail(e);
    }
  }

  const keyActions: Record<string, () => void> = {
    F2: () => sel && editQty(),
    F3: () => sel && setDialog("line_discount"),
    F4: pickCustomer,
    F5: () => sel && !sel.label_total && setDialog("price"),
    F6: () => cart.length && setDialog("ticket_discount"),
    F7: hold,
    F8: () => setDialog("held"),
    F9: pay,
    F10: payExact,
  };

  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (dialog) return;
      const typing = e.target === input.current;
      if (keyActions[e.key]) keyActions[e.key]();
      else if (e.key === "Delete" && !query && sel) removeLine(selected);
      else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && results.length)
        setHit((h) => (e.key === "ArrowDown" ? (h + 1) % results.length : h <= 0 ? results.length - 1 : h - 1));
      else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && cart.length)
        setSelected((s) => Math.max(0, Math.min(cart.length - 1, s + (e.key === "ArrowDown" ? 1 : -1))));
      else if (e.key === "Escape") (setQuery(""), setResults([]));
      else {
        if (!typing && e.key.length === 1 && !e.ctrlKey && !e.metaKey && !(e.target instanceof HTMLInputElement)) input.current?.focus();
        return;
      }
      e.preventDefault();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const lines = quote?.lines.length === cart.length ? quote.lines : null;
  const goods = quote?.goods ?? 0;

  return (
    <div className="till">
      <header className="till-bar">
        <span className="till-who">{t("till_session_of", { register: session.register, cashier: session.cashier, opened: session.opened.slice(11, 16) })}
          {session.post_name && <> · {t("till_post", { name: session.post_name })}</>}</span>
        <span className="spacer" />
        {allowed("pos.refund") && <button onClick={() => setDialog("refund")}>{t("till_refund")}</button>}
        {allowed("pos.refund") && allowed("pos.sell") && (
          <button disabled={!!exchange} onClick={() => setDialog("exchange")}>
            {t("till_exchange")}
          </button>
        )}
        {allowed("cash.movement") && <button onClick={() => setDialog("cash")}>{t("till_cash_move")}</button>}
        {allowed("customer.payment") && on("credit") && <button onClick={() => setDialog("customer_payment")}>{t("till_customer_payment")}</button>}
        {allowed("cash.open_drawer") && <button onClick={openDrawer}>{t("till_open_drawer")}</button>}
        {allowed("pos.x_report") && <button onClick={xReport}>{t("till_x_report")}</button>}
        <button disabled={!last} onClick={() => last && (setPrint({ ticket: last.ticket }), printSoon())}>
          {t("till_reprint")}
        </button>
        {can("pos.register_settings") && (
          <label className="till-auto-print" title={t("till_auto_print")}>
            <input type="checkbox" checked={autoPrint} onChange={(e) => toggleAutoPrint(e.target.checked)} />
            {t("till_auto_print_short")}
          </label>
        )}
        <button disabled={!last || last.ticket.kind !== "sale"} onClick={invoiceLast}>
          {t("till_invoice")}
        </button>
        {allowed("pos.session") && (
          <button className="danger" disabled={cart.length > 0 || !!exchange} onClick={() => setDialog("close")}>
            {t("till_close_session")}
          </button>
        )}
      </header>

      <section className="till-main">
        <div className="search-box">
          <input
            ref={input}
            className="big-input till-scan"
            placeholder={t("till_scan")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), !dialog && onEnter())}
          />
          {results.length > 0 && (
            <ul className="results">
              {results.map((p, i) => (
                <li key={p.id} className={i === hit ? "active" : ""} onClick={() => pick(p, null)}>
                  <span className="result-name">
                    {label(p)}
                    {p.by_weight && <span className="badge ok"><Icon name="scale" size={14} /> {t("cat_by_weight_badge")}</span>}
                    {p.service && <span className="badge ok">{t("cat_service_badge")}</span>}
                  </span>
                  <span className="muted">{p.barcode ?? (p.service ? "" : t("till_stock_n", { n: +p.stock_qty.toFixed(3) }))}</span>
                  <strong className="nowrap">
                    {money(p.price)}
                    {p.uom !== "unit" && <small className="muted"> {p.uom === "kg" ? t("till_per_kg") : "/ L"}</small>}
                  </strong>
                </li>
              ))}
            </ul>
          )}
        </div>

        {exchange && (
          <div className="till-exchange" role="region" aria-label={t("till_exchange_returned")}>
            <div className="till-exchange-head">
              <strong>{t("till_exchange_banner", { id: exchange.ticket.id })}</strong>
              {exchange.ticket.customer && <span className="muted">{exchange.ticket.customer}</span>}
              <span className="spacer" />
              <button onClick={() => setDialog("exchange")}>{t("till_exchange_edit")}</button>
              <button className="ghost danger" onClick={cancelExchange}>
                {t("till_exchange_cancel")}
              </button>
            </div>
            <ul>
              {exchange.back.lines.map((b) => {
                const l = exchange.ticket.lines.find((x) => x.id === b.line_id);
                return (
                  <li key={b.line_id}>
                    <span>
                      {l ? (lang === "ar" && l.name_ar) || l.name : `#${b.line_id}`} × {b.qty}
                      {l?.serials?.map((s) => <small key={s.code} className="muted"> · {t("ser_imei", { x: s.code })}</small>)}
                      {b.defective && <span className="badge danger">{t("ser_defective")}</span>}
                    </span>
                  </li>
                );
              })}
            </ul>
            <div className="paper-row">
              <span>{t("till_exchange_value_back")}</span>
              <strong>{xq ? `− ${money(xq.returned)}` : "…"}</strong>
            </div>
          </div>
        )}
        {cart.length === 0 ? (
          <div className="till-empty">
            {last ? (
              <div className="till-last">
                <span>{t("till_change_due")}</span>
                <strong>{money(last.change)}</strong>
                <small>{t("till_ticket", { id: last.ticket.id })} · {money(last.ticket.total)}</small>
              </div>
            ) : (
              <p className="till-empty-text">
                <Icon name="cart" size={44} />
                {t("cart_empty")}
              </p>
            )}
          </div>
        ) : (
          <div className="till-lines">
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("product")}</th>
                    <th className="num">{t("till_unit_price")}</th>
                    <th className="num">{t("qty")}</th>
                    <th className="num">{t("till_discount")}</th>
                    <th className="num">{t("total")}</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {cart.map((l, i) => {
                    const q = lines?.[i];
                    return (
                      <tr key={l.key} className={i === selected ? "selected" : ""} onClick={() => setSelected(i)}>
                        <td>
                          {label(l)}
                          {l.serial && <small className="muted"> · {t("ser_imei", { x: l.serial })}</small>}
                          {q?.promotion && (
                            <span className="till-promo">
                              <span className="badge ok" dir="auto">{q.promotion}</span>
                              <small> − {money(q.promo_discount)}</small>
                            </span>
                          )}
                        </td>
                        <td className="num">
                          {q ? money(q.unit_price) : "…"}
                          {q && q.unit_price !== q.list_price && <s className="muted"> {money(q.list_price)}</s>}
                          {l.by_weight && <small className="muted"> {t("till_per_kg")}</small>}
                        </td>
                        <td className="num">
                          {l.by_weight ? (
                            <button className="weight-value" disabled={!!l.label_total}
                              onClick={() => (setSelected(i), setDialog({ weigh: { product_id: l.product_id, name: l.name, name_ar: l.name_ar, uom: l.uom ?? "kg" }, line: i }))}>
                              <Icon name="scale" size={16} /> {KG(l.qty)} kg
                            </button>
                          ) : (
                            <div className="qty">
                              <button onClick={() => changeQty(i, +(l.qty - 1).toFixed(3))} disabled={!!l.label_total}>
                                −
                              </button>
                              <span className="qty-value">{l.qty}</span>
                              <button onClick={() => changeQty(i, +(l.qty + 1).toFixed(3))} disabled={!!l.label_total || !!l.serial}>
                                +
                              </button>
                            </div>
                          )}
                        </td>
                        <td className="num">{l.discount ? `− ${money(l.discount)}` : ""}</td>
                        <td className="num">
                          <strong>{q ? money(q.total) : "…"}</strong>
                        </td>
                        <td className="actions">
                          <button className="ghost" aria-label={t("till_delete_line")} onClick={() => removeLine(i)}>
                            ✕
                          </button>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>
        )}
        {message && <p className={message.ok ? "msg ok" : message.warn ? "msg warn" : "msg error"}>{message.text}</p>}
        <div className="till-keys" aria-label={t("till_shortcuts")}>
          {SHORTCUTS.map(([k, l]) => (
            <span key={k}>
              <kbd>{k}</kbd> {t(l)}
            </span>
          ))}
          <span>
            <kbd>↵</kbd> {t("till_key_enter")}
          </span>
          <span>
            <kbd>↑↓</kbd> {t("till_key_arrows")}
          </span>
          <span>
            <kbd>Suppr</kbd> {t("till_key_del")}
          </span>
          <span>
            <kbd>Échap</kbd> {t("till_key_esc")}
          </span>
          <span>
            <kbd>Ctrl+P</kbd> {t("till_key_print")}
          </span>
        </div>
      </section>

      <aside className="till-side">
        <div className={xq ? "total till-exchange-total" : "total"}>
          {xq ? (
            <>
              <span>
                {t(xq.difference > 0 ? "till_exchange_to_pay" : xq.money_back > 0 ? "till_exchange_to_give" : xq.debt_back > 0 ? "till_exchange_off_debt" : "till_exchange_even")}
              </span>
              <strong>{money(xq.difference > 0 ? xq.difference : xq.money_back || xq.debt_back)}</strong>
              <small>
                {t("till_exchange_value_back")} − {money(xq.returned)} · {t("till_exchange_new")} {money(xq.goods)} ·{" "}
                {t("till_units", { n: articleCount(cart), l: cart.length })}
              </small>
            </>
          ) : (
            <>
              <span>
                {t("till_to_pay")} · {t("till_units", { n: articleCount(cart), l: cart.length })}
              </span>
              <strong>{money(goods)}</strong>
            </>
          )}
          {quote && quote.discount > 0 && (
            <small>
              {t("till_subtotal")} {money(quote.subtotal)} · {t("till_ticket_discount")} − {money(quote.discount)}
            </small>
          )}
          {quote && quote.promotions > 0 && <small>{t("till_promos_saved", { x: money(quote.promotions) })}</small>}
        </div>
        <button className="till-customer" onClick={pickCustomer}>
          <kbd>F4</kbd>
          <span>
            <strong>{customer ? customer.name : t("till_walk_in")}</strong>
            {customer && <small className="muted">{customerLine(t, customer)}</small>}
          </span>
        </button>
        <div className="pay">
          <button className="primary" disabled={!cart.length} onClick={pay}>
            <kbd>F9</kbd> {t("till_pay")}
          </button>
          <button disabled={!cart.length} onClick={payExact}>
            <kbd>F10</kbd> {t("till_pay_exact")}
          </button>
          <button disabled={!sel || !!sel.label_total} onClick={editQty}>
            <kbd>F2</kbd> {t(sel?.by_weight ? "till_weight_title" : "till_qty_title")}
          </button>
          <button disabled={!sel} onClick={() => setDialog("line_discount")}>
            <kbd>F3</kbd> {t("till_discount")}
          </button>
          <button disabled={!sel || !!sel.label_total} onClick={() => setDialog("price")}>
            <kbd>F5</kbd> {t("price")}
          </button>
          <button disabled={!cart.length} onClick={() => setDialog("ticket_discount")}>
            <kbd>F6</kbd> {t("till_ticket_discount")}
          </button>
          {allowed("pos.hold") && (
            <button disabled={!cart.length || !!exchange} onClick={hold}>
              <kbd>F7</kbd> {t("till_hold")}
            </button>
          )}
          <button onClick={() => setDialog("held")}>
            <kbd>F8</kbd> {t("till_held")}
          </button>
          <button className="ghost danger" disabled={!cart.length} onClick={() => setDialog("cancel")}>
            {t("till_cancel_ticket")}
          </button>
        </div>
      </aside>

      {dialog === "qty" && sel && (
        <AmountDialog title={t("till_qty_title")} plain initial={String(sel.qty)} onClose={() => setDialog(null)}
          validate={(v) => (v > MAX_LINE_QTY ? t("err_qty_too_big") : (sel.uom ?? "unit") === "unit" && !Number.isInteger(v) ? t("till_whole_only") : null)}
          onDone={(v) => (setDialog(null), changeQty(selected, v))} />
      )}
      {dialog === "line_discount" && sel && (
        <AmountDialog title={t("till_line_discount_title")} onClose={() => setDialog(null)}
          onDone={(v) => (setDialog(null), guarded("pos.discount", { name: sel.name, discount: v }, () => setLine(selected, { discount: v })))} />
      )}
      {dialog === "price" && sel && (
        <AmountDialog title={t("till_price_title")} onClose={() => setDialog(null)}
          onDone={(v) => (setDialog(null), guarded("pos.price_override", { name: sel.name, price: v }, () => setLine(selected, { price: v })))} />
      )}
      {dialog === "ticket_discount" && (
        <AmountDialog title={t("till_ticket_discount_title")} onClose={() => setDialog(null)}
          onDone={(v) => (setDialog(null), guarded("pos.discount", { ticket: v }, () => setDiscount(v)))} />
      )}
      {typeof dialog === "object" && dialog && "weigh" in dialog && (
        <Weigh
          item={dialog.weigh}
          initial={dialog.line !== undefined ? cart[dialog.line]?.qty : undefined}
          customerId={customer?.id ?? null}
          onClose={() => setDialog(null)}
          onDone={(kg) => {
            const at = dialog.line;
            setDialog(null);
            if (at === undefined) add({ ...dialog.weigh, qty: kg, label_total: null, by_weight: true });
            else changeQty(at, kg);
          }}
        />
      )}
      {typeof dialog === "object" && dialog && "serial" in dialog && (
        <SerialPick
          name={label(dialog.serial)}
          productId={dialog.serial.product_id}
          taken={cart.flatMap((l) => (l.serial ? [l.serial] : []))}
          onClose={() => setDialog(null)}
          onPick={(code) => {
            const item = dialog.serial;
            setDialog(null);
            add({ ...item, qty: 1, label_total: null, by_weight: false, serial: code });
          }}
        />
      )}
      {dialog === "cancel" && (
        <Modal title={t("till_cancel_ticket")} onClose={() => setDialog(null)}>
          <p>{t("till_cancel_confirm")}</p>
          <button className="primary big" autoFocus
            onClick={() => (setDialog(null), guarded("pos.cancel_sale", { lines: cart.length, total: goods }, reset))}>
            {t("till_ok")}
          </button>
        </Modal>
      )}
      {dialog === "customer" && (
        <CustomerPicker onClose={() => setDialog(null)} onPick={(c) => (setCustomer(c), setDialog(null))} />
      )}
      {dialog === "pay" && (
        <Payment uid={uid} lines={lineIns} customer={customer} discount={discount} back={exchange?.back} onPaid={paid} onClose={() => setDialog(null)} />
      )}
      {dialog === "held" && <HeldList onResume={resume} onClose={() => setDialog(null)} />}
      {dialog === "invoice" && last && (
        <InvoiceForDialog
          saleId={last.ticket.id}
          onClose={() => setDialog(null)}
          onDone={(n, date) => (setDialog(null), setLast({ ...last, ticket: { ...last.ticket, invoice: `${date.slice(0, 4)}/${String(n).padStart(5, "0")}` } }))}
        />
      )}
      {dialog === "refund" && <Refund onDone={paid} onClose={() => setDialog(null)} />}
      {dialog === "exchange" && <Refund onDone={paid} onClose={() => setDialog(null)} onExchange={startExchange} />}
      {dialog === "exchange_settle" && xq && (
        <ExchangeSettle quote={xq} customer={customer} onDone={settleExchange} onClose={() => setDialog(null)} />
      )}
      {dialog === "cash" && (
        <CashMove onClose={() => setDialog(null)} onDone={() => (setDialog(null), setMessage({ ok: true, text: t("till_saved") }))} />
      )}
      {dialog === "customer_payment" && (
        <CustomerPayment onClose={() => setDialog(null)} onDone={() => (setDialog(null), setMessage({ ok: true, text: t("till_saved") }))} />
      )}
      {dialog === "close" && <CloseSession denominations={denominations} onClosed={onClosed} onClose={() => setDialog(null)} />}
      {typeof dialog === "object" && dialog && "x" in dialog && (
        <Modal title={t("till_x_report")} onClose={() => setDialog(null)} wide>
          <ReportPaper report={dialog.x} />
          <button className="primary big" onClick={() => (setPrint({ report: dialog.x }), printSoon())}>
            {t("till_print")}
          </button>
        </Modal>
      )}
      <PrintArea ticket={print.ticket} report={print.report} />
    </div>
  );
}
