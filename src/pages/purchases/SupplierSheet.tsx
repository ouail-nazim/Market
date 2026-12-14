import { useEffect, useState } from "react";
import { Attachment } from "../../api/stock";
import { CatalogueItem, Credit, CREDIT_REASONS, CreditReason, OrderHead, Payment, purchaseApi, Statement, Supplier, SupplierReceipt, SupplierRow } from "../../api/purchase";
import { useAuth } from "../../auth";
import { Key, money, toCentimes, useT } from "../../i18n";
import { label, ProductSearch, qty, StateBadge, toQty } from "../stock/common";
import { TVA_RATES } from "../stock/invoice";
import Attachments from "./Attachments";
import { BalanceText, cancelledText, dateText, kindText, OrderBadge, PaymentDialog, termsText, todayIso, WILAYAS } from "./common";
import { company, printPaper, StatementPaper } from "./print";

type Tab = "info" | "products" | "purchases" | "payments" | "credits" | "documents" | "statement";
const TABS: { id: Tab; label: Key }[] = [
  { id: "info", label: "pur_sheet_info" },
  { id: "products", label: "pur_sheet_products" },
  { id: "purchases", label: "pur_sheet_purchases" },
  { id: "payments", label: "pur_sheet_payments" },
  { id: "credits", label: "pur_sheet_credits" },
  { id: "documents", label: "pur_sheet_documents" },
  { id: "statement", label: "pur_sheet_statement" },
];

const EMPTY: Supplier = {
  id: null, name: "", phone: null, phone2: null, address: null, wilaya: null, nif: null, rc: null, nis: null, ai: null,
  contact: null, payment_days: 0, notes: null, opening_balance: 0, active: true,
};

export default function SupplierSheet({
  id,
  onBack,
  onCreated,
  onOrder,
  initialTab = "info",
}: {
  id: number | null;
  onBack: () => void;
  onCreated: (id: number) => void;
  onOrder?: (supplierId: number) => void;
  initialTab?: Tab;
}) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [s, setS] = useState<SupplierRow | null>(null);
  const [tab, setTab] = useState<Tab>(id === null ? "info" : initialTab);
  const [paying, setPaying] = useState(false);
  const [crediting, setCrediting] = useState(false);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  // Bumped after a payment so the tabs reload.
  const [version, setVersion] = useState(0);

  const load = () => {
    if (id !== null) purchaseApi.supplier(id).then(setS, (x) => setError(err(x)));
  };
  useEffect(load, [id, version]);

  if (id !== null && !s) return error ? <p className="msg error">{error}</p> : null;

  return (
    <div className="pur-view">
      <div className="toolbar pur-head">
        <button className="ghost" onClick={onBack}>{t("back")}</button>
        <h2>{s ? s.name : t("pur_new_supplier")}</h2>
        {s && !s.active && <span className="badge off">{t("pur_inactive")}</span>}
        {s && <span className="muted">{termsText(t, s.payment_days)}</span>}
        <span className="spacer" />
        {s && (
          <div className="pur-balance">
            <strong><BalanceText value={s.balance} /></strong>
            {s.overdue > 0 ? (
              <span className="debt">{t("pur_overdue_amount", { x: money(s.overdue) })}</span>
            ) : (
              <span className="muted">{t("pur_balance")}</span>
            )}
          </div>
        )}
        {s && allowed("purchase.pay") && <button className="primary" onClick={() => setPaying(true)}>{t("pur_new_payment")}</button>}
        {s && allowed("purchase.pay") && <button onClick={() => setCrediting(true)}>{t("pur_new_credit")}</button>}
        {s && onOrder && allowed("purchase.edit") && !!s.active && <button onClick={() => onOrder(s.id)}>{t("pur_new_order")}</button>}
      </div>
      {s && (
        <div className="segmented" role="tablist">
          {TABS.map((x) => (
            <button key={x.id} role="tab" aria-selected={tab === x.id} className={tab === x.id ? "active" : ""} onClick={() => { setTab(x.id); setMsg(""); }}>
              {t(x.label)}
            </button>
          ))}
        </div>
      )}
      {msg && <p className="msg ok">{msg}</p>}
      {tab === "info" && (
        <Info
          key={s?.id ?? "new"}
          s={s}
          onSaved={(newId) => {
            setMsg(t("pur_supplier_saved"));
            if (id === null) onCreated(newId);
            else load();
          }}
        />
      )}
      {s && tab === "products" && <Products supplierId={s.id} />}
      {s && tab === "purchases" && <Purchases supplierId={s.id} />}
      {s && tab === "payments" && <Payments key={version} s={s} onChange={(text) => { setMsg(text); setVersion((v) => v + 1); }} />}
      {s && tab === "credits" && <Credits key={version} s={s} onChange={() => setVersion((v) => v + 1)} />}
      {s && tab === "documents" && <Documents supplierId={s.id} />}
      {s && tab === "statement" && <StatementTab key={version} s={s} />}
      {s && crediting && (
        <CreditDialog
          s={s}
          onClose={() => setCrediting(false)}
          onDone={() => {
            setCrediting(false);
            setMsg(t("pur_credit_saved"));
            setTab("credits");
            setVersion((v) => v + 1);
          }}
        />
      )}
      {s && paying && (
        <PaymentDialog
          supplierId={s.id}
          supplierName={s.name}
          balance={s.balance}
          onClose={() => setPaying(false)}
          onDone={() => {
            setPaying(false);
            setMsg(t("pur_payment_saved"));
            setVersion((v) => v + 1);
          }}
        />
      )}
    </div>
  );
}

function Info({ s, onSaved }: { s: SupplierRow | null; onSaved: (id: number) => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [f, setF] = useState<Supplier>(s ?? EMPTY);
  const [opening, setOpening] = useState(String((s?.opening_balance ?? 0) / 100));
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const edit = allowed("purchase.edit");
  const set = (patch: Partial<Supplier>) => setF({ ...f, ...patch });
  const text = (k: keyof Supplier, labelKey: Key, extra: { type?: string; list?: string; inputMode?: "tel" | "text"; dir?: "ltr" } = {}) => (
    <label>
      {t(labelKey)}
      <input
        disabled={!edit}
        type={extra.type}
        list={extra.list}
        inputMode={extra.inputMode}
        dir={extra.dir}
        value={(f[k] as string | null) ?? ""}
        onChange={(e) => set({ [k]: e.target.value || null } as Partial<Supplier>)}
      />
    </label>
  );

  async function save() {
    // "abc" would silently become 0 DA of opening debt.
    if (!Number.isFinite(Number((opening || "0").replace(/\s/g, "").replace(",", ".")))) {
      setError(t("err_bad_amount"));
      return;
    }
    setBusy(true);
    try {
      const id = await purchaseApi.saveSupplier({ ...f, opening_balance: toCentimes(opening || "0") });
      setError("");
      onSaved(id);
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      <div className="card form">
        <h3>{t("pur_identity")}</h3>
        <label>
          {t("name")}
          <input disabled={!edit} autoFocus={!s} value={f.name} onChange={(e) => set({ name: e.target.value })} />
        </label>
        {text("contact", "pur_contact")}
        {text("phone", "phone", { type: "tel", inputMode: "tel" })}
        {text("phone2", "pur_phone2", { type: "tel", inputMode: "tel" })}
        {text("address", "pur_address")}
        {text("wilaya", "pur_wilaya", { list: "pur-wilayas" })}
        <datalist id="pur-wilayas">
          {WILAYAS.map((w, i) => (
            <option key={w} value={`${String(i + 1).padStart(2, "0")} - ${w}`} />
          ))}
        </datalist>
        <h3>{t("pur_legal")}</h3>
        {text("nif", "pur_nif", { dir: "ltr" })}
        {text("rc", "pur_rc", { dir: "ltr" })}
        {text("nis", "pur_nis", { dir: "ltr" })}
        {text("ai", "pur_ai", { dir: "ltr" })}
        <h3>{t("pur_terms")}</h3>
        <label>
          {t("pur_payment_days")}
          <input disabled={!edit} type="number" min={0} max={365} value={f.payment_days} onChange={(e) => set({ payment_days: Math.max(0, Math.round(Number(e.target.value) || 0)) })} />
        </label>
        <label title={t("pur_opening_hint")}>
          {t("pur_opening_balance")}
          <input disabled={!edit || (!!s && !allowed("purchase.pay"))} inputMode="decimal" value={opening} onChange={(e) => setOpening(e.target.value)} />
        </label>
        <p className="muted pur-wide">{t("pur_opening_hint")}</p>
        <label className="pur-wide">
          {t("pur_notes")}
          <textarea disabled={!edit} value={f.notes ?? ""} onChange={(e) => set({ notes: e.target.value || null })} />
        </label>
        <label className="pur-check">
          <input type="checkbox" disabled={!edit} checked={!!f.active} onChange={(e) => set({ active: e.target.checked })} />
          {t("pur_active")}
        </label>
        {edit && (
          <div className="form-actions">
            <button className="primary" disabled={busy || !f.name.trim()} onClick={save}>{t("save")}</button>
          </div>
        )}
      </div>
    </>
  );
}

function Products({ supplierId }: { supplierId: number }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const edit = allowed("purchase.edit");
  const [list, setList] = useState<CatalogueItem[]>([]);
  const [drafts, setDrafts] = useState<Record<number, { ref: string; pack: string; price: string }>>({});
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");

  const load = () =>
    purchaseApi.catalogue(supplierId).then((l) => {
      setList(l);
      setDrafts(Object.fromEntries(l.map((i) => [i.product_id, { ref: i.ref ?? "", pack: String(i.pack_qty), price: i.last_price === null ? "" : String(i.last_price / 100) }])));
    }, (x) => setError(err(x)));
  useEffect(() => {
    load();
  }, [supplierId]);

  async function save(i: CatalogueItem, preferred = !!i.preferred) {
    const d = drafts[i.product_id];
    try {
      await purchaseApi.saveItem({
        supplier_id: supplierId,
        product_id: i.product_id,
        ref: d.ref || null,
        last_price: d.price.trim() ? toCentimes(d.price) : null,
        pack_qty: toQty(d.pack || "1"),
        preferred,
      });
      setError("");
      setMsg(t("pur_catalogue_saved"));
      await load();
    } catch (x) {
      setMsg("");
      setError(err(x));
    }
  }

  const dirty = (i: CatalogueItem) => {
    const d = drafts[i.product_id];
    return !!d && (d.ref !== (i.ref ?? "") || toQty(d.pack) !== i.pack_qty || (d.price.trim() ? toCentimes(d.price) : null) !== i.last_price);
  };
  const setDraft = (pid: number, patch: Partial<{ ref: string; pack: string; price: string }>) =>
    setDrafts({ ...drafts, [pid]: { ...drafts[pid], ...patch } });

  return (
    <>
      {edit && (
        <div className="toolbar">
          <ProductSearch
            placeholder={t("pur_add_product")}
            onPick={async (p) => {
              if (list.some((i) => i.product_id === p.product_id)) return;
              try {
                await purchaseApi.saveItem({ supplier_id: supplierId, product_id: p.product_id, ref: null, last_price: null, pack_qty: 1, preferred: false });
                await load();
              } catch (x) {
                setError(err(x));
              }
            }}
          />
        </div>
      )}
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("pur_catalogue_empty")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th title={t("pur_preferred_hint")}>{t("pur_preferred")}</th>
                <th>{t("product")}</th>
                <th>{t("pur_ref")}</th>
                <th className="num">{t("pur_pack")}</th>
                <th className="num">{t("pur_last_price")}</th>
                <th>{t("pur_last_date")}</th>
                <th className="num">{t("pur_sale_price")}</th>
                <th className="num">{t("stock")}</th>
                {edit && <th></th>}
              </tr>
            </thead>
            <tbody>
              {list.map((i) => {
                const d = drafts[i.product_id] ?? { ref: "", pack: "1", price: "" };
                return (
                  <tr key={i.product_id}>
                    <td>
                      <button
                        className={`star ${i.preferred ? "on" : ""}`}
                        title={t("pur_preferred_hint")}
                        aria-pressed={!!i.preferred}
                        disabled={!edit || !!i.preferred}
                        onClick={() => save(i, true)}
                      >
                        {i.preferred ? "★" : "☆"}
                      </button>
                    </td>
                    <td>
                      {label(lang, i)}
                      {i.barcode && <span className="sub">{i.barcode}</span>}
                    </td>
                    <td>{edit ? <input className="ref" value={d.ref} onChange={(e) => setDraft(i.product_id, { ref: e.target.value })} /> : i.ref}</td>
                    <td className="num">
                      {edit ? <input className="num" inputMode="decimal" value={d.pack} onChange={(e) => setDraft(i.product_id, { pack: e.target.value })} /> : qty(i.pack_qty)}
                    </td>
                    <td className="num">
                      {edit ? (
                        <input className="num" inputMode="decimal" value={d.price} onChange={(e) => setDraft(i.product_id, { price: e.target.value })} />
                      ) : i.last_price === null ? "" : money(i.last_price)}
                    </td>
                    <td className="muted nowrap">{dateText(lang, i.last_date)}</td>
                    <td className="num">
                      {money(i.sale_price)}
                      <span className="sub">{t("pur_cost")} {money(i.cost_price)}</span>
                    </td>
                    <td className={`num ${i.stock_qty < 0 ? "debt" : ""}`}>{qty(i.stock_qty)}</td>
                    {edit && (
                      <td className="actions">
                        <button className="primary" disabled={!dirty(i)} onClick={() => save(i)}>{t("save")}</button>
                        <button
                          className="ghost"
                          aria-label={t("stk_remove")}
                          title={t("stk_remove")}
                          onClick={() =>
                            window.confirm(`${t("stk_remove")} : ${label(lang, i)} ?`) &&
                            purchaseApi.removeItem(supplierId, i.product_id).then(load, (x) => setError(err(x)))
                          }
                        >
                          ×
                        </button>
                      </td>
                    )}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function Purchases({ supplierId }: { supplierId: number }) {
  const { t, err, lang } = useT();
  const [receipts, setReceipts] = useState<SupplierReceipt[]>([]);
  const [orders, setOrders] = useState<OrderHead[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    purchaseApi.receipts(supplierId).then(setReceipts, (x) => setError(err(x)));
    purchaseApi.orders(supplierId).then(setOrders, () => {});
  }, [supplierId]);

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      <h3 className="pur-section-title">{t("pur_receipts")}</h3>
      {receipts.length === 0 ? (
        <p className="empty">{t("pur_no_receipts")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("stk_date")}</th>
                <th>{t("pur_store")}</th>
                <th>{t("pur_invoice")}</th>
                <th>{t("pur_delivery_ref")}</th>
                <th className="num">{t("stk_lines")}</th>
                <th className="num">{t("pur_total_ttc")}</th>
                <th className="num">{t("pur_returned")}</th>
                <th>{t("stk_status")}</th>
              </tr>
            </thead>
            <tbody>
              {receipts.map((r) => (
                <tr key={r.id}>
                  <td>{r.id}</td>
                  <td className="nowrap">{dateText(lang, r.validated ?? r.date)}</td>
                  <td>{r.store_name}</td>
                  <td>
                    {r.invoice_number}
                    {!!r.attachments && <span className="badge" title={t("pur_att_title")}>{t("pur_att_count", { n: r.attachments })}</span>}
                    {r.invoice_date && <span className="sub">{dateText(lang, r.invoice_date)}</span>}
                  </td>
                  <td>{r.reference}</td>
                  <td className="num">{r.lines}</td>
                  <td className="num">
                    {r.state === "done" ? money(r.total) : ""}
                    {r.state === "done" && r.total_tva > 0 && <span className="sub">{t("pur_ht_short")} {money(r.total_ht)}</span>}
                  </td>
                  <td className="num">{r.returned ? money(r.returned) : ""}</td>
                  <td>
                    <StateBadge state={r.state} />
                    {r.state === "done" && !r.on_account && <span className="badge off" title={t("pur_off_account_hint")}>{t("pur_off_account")}</span>}
                    {r.order_id && <span className="sub">{t("pur_order_n", { n: r.order_id })}</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <h3 className="pur-section-title">{t("pur_orders")}</h3>
      {orders.length === 0 ? (
        <p className="empty">{t("pur_no_orders")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("pur_created")}</th>
                <th>{t("pur_expected_date")}</th>
                <th className="num">{t("stk_lines")}</th>
                <th className="num">{t("total")}</th>
                <th>{t("stk_status")}</th>
              </tr>
            </thead>
            <tbody>
              {orders.map((o) => (
                <tr key={o.id}>
                  <td>{o.id}</td>
                  <td className="nowrap">{dateText(lang, o.created)}</td>
                  <td className="nowrap">{dateText(lang, o.expected_date)}</td>
                  <td className="num">{o.lines}</td>
                  <td className="num">{money(o.total)}</td>
                  <td><OrderBadge state={o.state} /></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function Payments({ s, onChange }: { s: SupplierRow; onChange: (msg: string) => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [list, setList] = useState<Payment[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    purchaseApi.payments(s.id).then(setList, (x) => setError(err(x)));
  }, [s.id]);

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      <PaymentTable
        list={list}
        withSupplier={false}
        canCancel={allowed("purchase.pay")}
        onCancel={(p) =>
          window.confirm(t("pur_confirm_cancel_payment")) &&
          purchaseApi.cancelPayment(p.id).then((r) => onChange(cancelledText(t, r)), (x) => setError(err(x)))
        }
        lang={lang}
      />
    </>
  );
}

export function PaymentTable({
  list,
  withSupplier,
  canCancel,
  onCancel,
  lang,
}: {
  list: Payment[];
  withSupplier: boolean;
  canCancel: boolean;
  onCancel: (p: Payment) => void;
  lang: "fr" | "ar";
}) {
  const { t } = useT();
  if (list.length === 0) return <p className="empty">{t("pur_no_payments")}</p>;
  return (
    <div className="table-wrap">
      <table className="table">
        <thead>
          <tr>
            <th>{t("stk_date")}</th>
            {withSupplier && <th>{t("pur_supplier")}</th>}
            <th>{t("pur_method")}</th>
            <th>{t("pur_payment_ref")}</th>
            <th>{t("stk_note")}</th>
            <th>{t("stk_user")}</th>
            <th className="num">{t("pur_amount")}</th>
            {canCancel && <th></th>}
          </tr>
        </thead>
        <tbody>
          {list.map((p) => (
            <tr key={p.id} className={p.cancelled ? "cancelled" : ""}>
              <td className="nowrap">{dateText(lang, p.date)}</td>
              {withSupplier && <td>{p.supplier_name}</td>}
              <td>
                {t(`pur_method_${p.method}`)}
                {p.till && <span className="sub">{t("pur_paid_from_till", { x: p.till })}</span>}
              </td>
              <td>{p.reference}</td>
              <td>{p.note}{p.receipt_id && <span className="sub">{t("pur_kind_receipt", { n: p.receipt_id })}</span>}</td>
              <td className="muted">{p.user_name}</td>
              <td className="num">{money(p.amount)}</td>
              {canCancel && (
                <td className="actions">
                  {p.cancelled ? <span className="badge off">{t("pur_cancelled")}</span> : <button className="ghost" onClick={() => onCancel(p)}>{t("cancel")}</button>}
                </td>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function StatementTab({ s }: { s: SupplierRow }) {
  const { t, err, lang } = useT();
  const { me } = useAuth();
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [st, setSt] = useState<Statement | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    purchaseApi.statement(s.id, from || null, to || null).then((x) => {
      setSt(x);
      setError("");
    }, (x) => setError(err(x)));
  }, [s.id, from, to]);

  async function print() {
    if (!st) return;
    const store = me.stores.find((x) => x.id === me.store_id)?.name ?? "";
    await printPaper(lang, <StatementPaper s={st} c={await company()} store={store} />);
  }

  return (
    <>
      <div className="toolbar">
        <label className="pur-field">
          {t("pur_from")}
          <input type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
        </label>
        <label className="pur-field">
          {t("pur_to")}
          <input type="date" value={to} onChange={(e) => setTo(e.target.value)} />
        </label>
        <span className="spacer" />
        <button onClick={print} disabled={!st}>{t("pur_print_statement")}</button>
      </div>
      {error && <p className="msg error">{error}</p>}
      {st && (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("stk_date")}</th>
                <th>{t("pur_label")}</th>
                <th>{t("stk_reference")}</th>
                <th className="num">{t("pur_debit")}</th>
                <th className="num">{t("pur_credit")}</th>
                <th className="num">{t("stk_balance")}</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td></td>
                <td><strong>{t("pur_opening")}</strong></td>
                <td></td>
                <td></td>
                <td></td>
                <td className="num"><strong>{money(st.opening)}</strong></td>
              </tr>
              {st.lines.map((l, i) => (
                <tr key={i}>
                  <td className="nowrap">{dateText(lang, l.date)}</td>
                  <td>{kindText(t, l)}</td>
                  <td>{l.ref}</td>
                  <td className="num">{l.debit ? money(l.debit) : ""}</td>
                  <td className="num">{l.credit ? money(l.credit) : ""}</td>
                  <td className="num">{money(l.balance)}</td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={3}>{t("pur_closing")}</td>
                <td className="num">{money(st.debit)}</td>
                <td className="num">{money(st.credit)}</td>
                <td className="num"><BalanceText value={st.closing} /></td>
              </tr>
            </tfoot>
          </table>
        </div>
      )}
    </>
  );
}

function Credits({ s, onChange }: { s: SupplierRow; onChange: () => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [list, setList] = useState<Credit[]>([]);
  const [error, setError] = useState("");
  const canCancel = allowed("purchase.pay");

  useEffect(() => {
    purchaseApi.credits(s.id).then(setList, (x) => setError(err(x)));
  }, [s.id]);

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("pur_no_credits")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("stk_date")}</th>
                <th>{t("pur_credit_number")}</th>
                <th>{t("pur_credit_reason")}</th>
                <th className="num">{t("pur_total_ht")}</th>
                <th className="num">{t("pur_tva")}</th>
                <th className="num">{t("pur_total_ttc")}</th>
                <th>{t("stk_user")}</th>
                {canCancel && <th></th>}
              </tr>
            </thead>
            <tbody>
              {list.map((c) => (
                <tr key={c.id} className={c.cancelled ? "cancelled" : ""}>
                  <td className="nowrap">{dateText(lang, c.date)}</td>
                  <td>{c.number}</td>
                  <td>
                    {t(`pur_reason_${c.reason}` as Key)}
                    {c.note && <span className="sub">{c.note}</span>}
                  </td>
                  <td className="num">{money(c.amount_ht)}</td>
                  <td className="num">
                    {money(c.tva)}
                    <span className="sub">{c.tva_rate} %</span>
                  </td>
                  <td className="num"><strong>{money(c.total)}</strong></td>
                  <td className="muted">{c.user_name}</td>
                  {canCancel && (
                    <td className="actions">
                      {c.cancelled ? (
                        <span className="badge off">{t("pur_cancelled")}</span>
                      ) : (
                        <button className="ghost" onClick={() => window.confirm(t("pur_confirm_cancel_credit")) && purchaseApi.cancelCredit(c.id).then(onChange, (x) => setError(err(x)))}>
                          {t("cancel")}
                        </button>
                      )}
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

// A credit note without goods: HT + VAT = TTC, taken off the debt.
function CreditDialog({ s, onClose, onDone }: { s: SupplierRow; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const [date, setDate] = useState(todayIso());
  const [number, setNumber] = useState("");
  const [reason, setReason] = useState<CreditReason>("year_end");
  const [note, setNote] = useState("");
  const [amount, setAmount] = useState("");
  const [rate, setRate] = useState<number>(19);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const ht = toCentimes(amount);
  const tva = Math.round((ht * rate) / 100);

  async function submit() {
    setBusy(true);
    try {
      await purchaseApi.addCredit({ supplier_id: s.id, date: date || null, number: number || null, reason, note: note || null, amount_ht: ht, tva_rate: rate });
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
        <h2>{t("pur_new_credit")}</h2>
        <p className="muted">{s.name} · {t("pur_balance_now", { x: money(s.balance) })}</p>
        <div className="form">
          <label>
            {t("stk_date")}
            <input type="date" value={date} onChange={(e) => setDate(e.target.value)} />
          </label>
          <label>
            {t("pur_credit_number")}
            <input autoFocus value={number} onChange={(e) => setNumber(e.target.value)} />
          </label>
          <label className="pur-wide">
            {t("pur_credit_reason")}
            <select value={reason} onChange={(e) => setReason(e.target.value as CreditReason)}>
              {CREDIT_REASONS.map((r) => <option key={r} value={r}>{t(`pur_reason_${r}` as Key)}</option>)}
            </select>
          </label>
          <label className="pur-wide">
            {reason === "other" ? t("pur_credit_note_required") : t("stk_note")}
            <input value={note} onChange={(e) => setNote(e.target.value)} />
          </label>
          <label>
            {t("pur_amount_ht")}
            <input inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
          </label>
          <div className="pur-field">
            <span>{t("pur_tva")}</span>
            <div className="segmented">
              {TVA_RATES.map((r) => (
                <button key={r} type="button" className={r === rate ? "active" : ""} onClick={() => setRate(r)}>{r} %</button>
              ))}
            </div>
          </div>
        </div>
        {ht > 0 && (
          <div className="pur-credit-sum">
            <span>{t("pur_tva")} {money(tva)}</span>
            <strong>{t("pur_total_ttc")} {money(ht + tva)}</strong>
            <span className="muted">{t("pur_balance_after_credit", { x: money(s.balance - ht - tva) })}</span>
          </div>
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="form-actions">
          <button className="primary" disabled={busy || ht <= 0 || (reason === "other" && !note.trim())} onClick={submit}>{t("pur_save_credit")}</button>
          <button className="ghost" onClick={onClose}>{t("cancel")}</button>
        </div>
      </div>
    </div>
  );
}

function Documents({ supplierId }: { supplierId: number }) {
  const { err } = useT();
  const [list, setList] = useState<Attachment[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    purchaseApi.attachments(supplierId).then(setList, (x) => setError(err(x)));
  }, [supplierId]);
  return (
    <>
      {error && <p className="msg error">{error}</p>}
      <div className="card">
        <Attachments items={list} withReceipt />
      </div>
    </>
  );
}
