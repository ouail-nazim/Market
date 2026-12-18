import { useEffect, useState } from "react";
import { Order, OrderHead, OrderLine, purchaseApi, SupplierOption } from "../../api/purchase";
import { useAuth } from "../../auth";
import { money, toCentimes, useT } from "../../i18n";
import { ReceiptView } from "../stock/Receipts";
import { label, ProductSearch, qty, toQty } from "../stock/common";
import { TVA_RATES } from "../stock/invoice";
import { dateText, OrderBadge } from "./common";
import { company, OrderPaper, printPaper } from "./print";

// `start`: a supplier chosen elsewhere (supplier sheet) opens a new order for them.
export default function Orders({ start }: { start: number | null }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [filter, setFilter] = useState<"open" | "">("open");
  const [supplier, setSupplier] = useState<number | null>(null);
  const [options, setOptions] = useState<SupplierOption[]>([]);
  const [list, setList] = useState<OrderHead[]>([]);
  const [open, setOpen] = useState<{ id: number | null; supplierId: number | null } | null>(start ? { id: null, supplierId: start } : null);
  const [error, setError] = useState("");

  useEffect(() => {
    purchaseApi.options().then(setOptions, () => {});
  }, []);
  useEffect(() => {
    if (open === null) purchaseApi.orders(supplier, filter).then(setList, (x) => setError(err(x)));
  }, [open, filter, supplier]);

  if (open !== null)
    return (
      <OrderView
        key={open.id ?? "new"}
        id={open.id}
        supplierId={open.supplierId}
        options={options}
        onBack={() => setOpen(null)}
        onSaved={(id) => setOpen({ id, supplierId: null })}
      />
    );

  return (
    <>
      <div className="toolbar">
        <div className="segmented">
          <button className={filter === "open" ? "active" : ""} onClick={() => setFilter("open")}>{t("pur_filter_open")}</button>
          <button className={filter === "" ? "active" : ""} onClick={() => setFilter("")}>{t("pur_filter_all")}</button>
        </div>
        <select value={supplier ?? ""} onChange={(e) => setSupplier(e.target.value ? Number(e.target.value) : null)}>
          <option value="">{t("pur_all_suppliers")}</option>
          {options.map((o) => (
            <option key={o.id} value={o.id}>{o.name}</option>
          ))}
        </select>
        <span className="spacer" />
        {allowed("purchase.edit") && (
          <button className="primary" onClick={() => setOpen({ id: null, supplierId: supplier })}>{t("pur_new_order")}</button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("pur_no_orders")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("pur_created")}</th>
                <th>{t("pur_supplier")}</th>
                <th>{t("pur_expected_date")}</th>
                <th className="num">{t("stk_lines")}</th>
                <th className="num">{t("pur_total_ttc")}</th>
                <th>{t("stk_status")}</th>
                <th>{t("stk_user")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((o) => (
                <tr key={o.id} className="clickable" onClick={() => setOpen({ id: o.id, supplierId: null })}>
                  <td>{o.id}</td>
                  <td className="nowrap">{dateText(lang, o.created)}</td>
                  <td><strong>{o.supplier_name}</strong></td>
                  <td className="nowrap">{dateText(lang, o.expected_date)}</td>
                  <td className="num">{o.lines}</td>
                  <td className="num">{money(o.total + (o.total_tva ?? 0))}</td>
                  <td><OrderBadge state={o.state} /></td>
                  <td className="muted">{o.user_name}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

type Line = OrderLine & { key: number };
let nextKey = 1;
const withKey = (l: OrderLine): Line => ({ ...l, key: nextKey++ });

function OrderView({
  id,
  supplierId,
  options,
  onBack,
  onSaved,
}: {
  id: number | null;
  supplierId: number | null;
  options: SupplierOption[];
  onBack: () => void;
  onSaved: (id: number) => void;
}) {
  const { t, err, lang } = useT();
  const { allowed, me } = useAuth();
  const [o, setO] = useState<Order | null>(null);
  const [supplier, setSupplier] = useState<number | null>(supplierId);
  const [expected, setExpected] = useState("");
  const [note, setNote] = useState("");
  const [lines, setLines] = useState<Line[]>([]);
  const [receiptId, setReceiptId] = useState<number | null>(null);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const state = o?.state ?? "draft";
  const draft = state === "draft" && allowed("purchase.edit");
  const canReceive = ["draft", "sent", "partial"].includes(state) && id !== null && allowed("stock.receive");

  const load = () => {
    if (id === null) return Promise.resolve();
    return purchaseApi.order(id).then((x) => {
      setO(x);
      setSupplier(x.supplier_id);
      setExpected(x.expected_date ?? "");
      setNote(x.note ?? "");
      setLines(x.lines.map(withKey));
    }, (x) => setError(err(x)));
  };
  useEffect(() => {
    load();
  }, [id]);

  async function act(action: () => Promise<unknown>, ok?: string) {
    setBusy(true);
    try {
      setMsg("");
      await action();
      setError("");
      if (ok) setMsg(ok);
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  // Saves the draft; returns its id (a new order gets one).
  async function save(notify = true): Promise<number> {
    if (!supplier) throw "supplier_required";
    const saved = await purchaseApi.saveOrder({
      id,
      supplier_id: supplier,
      expected_date: expected || null,
      note: note || null,
      lines: lines.filter((l) => l.qty > 0).map((l) => ({ product_id: l.product_id, qty: l.qty, unit_price: l.unit_price, tva_rate: l.tva_rate })),
    });
    if (saved === id) await load();
    else if (notify) onSaved(saved);
    return saved;
  }

  function merge(add: OrderLine[], replaceQty: boolean) {
    const out = [...lines];
    let added = 0;
    for (const a of add) {
      const i = out.findIndex((l) => l.product_id === a.product_id);
      if (i < 0) {
        out.push(withKey(a));
        added++;
      } else if (replaceQty) {
        out[i] = { ...out[i], qty: a.qty, key: nextKey++ };
      }
    }
    setLines(out);
    return added;
  }

  async function loadCatalogue() {
    if (!supplier) return setError(err("supplier_required"));
    await act(async () => {
      const items = await purchaseApi.catalogue(supplier);
      const n = merge(
        items.map((i) => ({ product_id: i.product_id, name: i.name, name_ar: i.name_ar, barcode: i.barcode, ref: i.ref, pack_qty: i.pack_qty, qty: 0, unit_price: i.last_price ?? i.cost_price, tva_rate: i.tva_rate, stock_qty: i.stock_qty })),
        false,
      );
      setMsg(n ? t("pur_loaded", { n }) : t("pur_loaded_none"));
    });
  }

  async function suggest() {
    if (!supplier) return setError(err("supplier_required"));
    await act(async () => {
      const s = await purchaseApi.suggest(supplier);
      merge(
        s.map((x) => ({ product_id: x.product_id, name: x.name, name_ar: x.name_ar, ref: x.ref, pack_qty: x.pack_qty, qty: x.qty, unit_price: x.unit_price, tva_rate: x.tva_rate, stock_qty: x.stock })),
        true,
      );
      setMsg(s.length ? t("pur_suggested", { n: s.length }) : t("pur_suggest_none"));
    });
  }

  async function print() {
    await act(async () => {
      const oid = draft ? await save(false) : id!;
      const fresh = await purchaseApi.order(oid);
      const store = me.stores.find((x) => x.id === me.store_id)?.name ?? fresh.store_name;
      await printPaper(lang, <OrderPaper o={fresh} c={await company()} store={store} by={me.name} />);
      if (oid !== id) onSaved(oid);
    });
  }

  if (receiptId !== null)
    return (
      <div className="pur-view">
        <ReceiptView id={receiptId} onBack={() => { setReceiptId(null); load(); }} />
      </div>
    );
  if (id !== null && !o) return error ? <p className="msg error">{error}</p> : null;

  const setLine = (key: number, patch: Partial<OrderLine>) => setLines(lines.map((l) => (l.key === key ? { ...l, ...patch } : l)));
  const total = lines.reduce((s, l) => s + Math.round((l.qty || 0) * l.unit_price), 0);
  const tvaTotal = lines.reduce((s, l) => s + Math.round(((l.qty || 0) * l.unit_price * (l.tva_rate ?? 0)) / 100), 0);
  const zero = lines.filter((l) => !(l.qty > 0)).length;
  const sent = state !== "draft";

  return (
    <div className="pur-view">
      <div className="toolbar pur-head">
        <button className="ghost" onClick={onBack}>{t("back")}</button>
        <h2>{id ? t("pur_order_n", { n: id }) : t("pur_new_order")}</h2>
        <OrderBadge state={state} />
        {o && <span className="muted">{dateText(lang, o.created, true)} · {o.user_name}</span>}
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}

      <div className="card form">
        <label>
          {t("pur_supplier")}
          <select disabled={!draft} value={supplier ?? ""} onChange={(e) => setSupplier(e.target.value ? Number(e.target.value) : null)}>
            <option value="">{t("pur_pick_supplier")}</option>
            {options.map((x) => (
              <option key={x.id} value={x.id}>{x.name}</option>
            ))}
            {o && !options.some((x) => x.id === o.supplier_id) && <option value={o.supplier_id}>{o.supplier_name}</option>}
          </select>
        </label>
        <label>
          {t("pur_expected_date")}
          <input type="date" disabled={!draft} value={expected} onChange={(e) => setExpected(e.target.value)} />
        </label>
        <label className="pur-wide">
          {t("stk_note")}
          <input disabled={!draft} value={note} onChange={(e) => setNote(e.target.value)} />
        </label>
      </div>

      {draft && (
        <div className="toolbar">
          <ProductSearch
            onPick={(p) =>
              merge([{ product_id: p.product_id, name: p.name, name_ar: p.name_ar, barcode: p.barcode, ref: null, pack_qty: 1, qty: 1, unit_price: p.cost_price, tva_rate: p.tva_rate, stock_qty: p.qty }], false) ||
              setLines((ls) => ls.map((l) => (l.product_id === p.product_id ? { ...l, qty: l.qty + 1, key: nextKey++ } : l)))
            }
          />
          <button disabled={!supplier || busy} onClick={loadCatalogue}>{t("pur_load_products")}</button>
          <button disabled={!supplier || busy} onClick={suggest}>{t("pur_suggest")}</button>
        </div>
      )}

      {lines.length === 0 ? (
        <p className="empty">{draft ? t("pur_order_empty") : t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("product")}</th>
                <th>{t("pur_ref")}</th>
                <th className="num">{t("stock")}</th>
                <th className="num">{t("pur_ordered")}</th>
                <th className="num">{t("pur_price_ht")}</th>
                <th className="num">{t("pur_tva")}</th>
                <th className="num">{t("pur_total_ht")}</th>
                {sent && <th className="num">{t("pur_received")}</th>}
                {draft && <th></th>}
              </tr>
            </thead>
            <tbody>
              {lines.map((l) => (
                <tr key={l.key}>
                  <td>
                    {label(lang, l)}
                    {l.pack_qty > 1 && <span className="sub">{t("pur_pack_of", { n: qty(l.pack_qty) })}</span>}
                  </td>
                  <td className="muted">{l.ref}</td>
                  <td className={`num ${(l.stock_qty ?? 0) < 0 ? "debt" : "muted"}`}>{qty(l.stock_qty)}</td>
                  <td className="num">
                    {draft ? (
                      <input className="num" inputMode="decimal" defaultValue={l.qty || ""} placeholder="0" onChange={(e) => setLine(l.key, { qty: toQty(e.target.value || "0") })} />
                    ) : (
                      qty(l.qty)
                    )}
                    {l.pack_qty > 1 && l.qty > 0 && <span className="sub">{t("pur_packs", { n: qty(l.qty / l.pack_qty) })}</span>}
                  </td>
                  <td className="num">
                    {draft ? (
                      <input className="num" inputMode="decimal" defaultValue={l.unit_price / 100} onChange={(e) => setLine(l.key, { unit_price: toCentimes(e.target.value) })} />
                    ) : (
                      money(l.unit_price)
                    )}
                  </td>
                  <td className="num">
                    {draft ? (
                      <select className="tva" aria-label={t("pur_tva")} value={l.tva_rate ?? ""} onChange={(e) => setLine(l.key, { tva_rate: Number(e.target.value) })}>
                        {l.tva_rate == null && <option value="">—</option>}
                        {TVA_RATES.map((x) => <option key={x} value={x}>{x} %</option>)}
                      </select>
                    ) : l.tva_rate != null ? `${l.tva_rate} %` : ""}
                  </td>
                  <td className="num">{money(Math.round((l.qty || 0) * l.unit_price))}</td>
                  {sent && <td className={`num ${(l.received ?? 0) >= l.qty ? "" : "muted"}`}>{qty(l.received ?? 0)}</td>}
                  {draft && (
                    <td className="actions">
                      <button className="ghost" onClick={() => setLines(lines.filter((x) => x.key !== l.key))}>{t("stk_remove")}</button>
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <td colSpan={6}>{t("pur_total_ht")}</td>
                <td className="num">{money(total)}</td>
                {sent && <td></td>}
                {draft && <td></td>}
              </tr>
              <tr>
                <td colSpan={6}>{t("pur_tva")}</td>
                <td className="num">{money(tvaTotal)}</td>
                {sent && <td></td>}
                {draft && <td></td>}
              </tr>
              <tr>
                <td colSpan={6}>{t("pur_total_ttc")}</td>
                <td className="num">{money(total + tvaTotal)}</td>
                {sent && <td></td>}
                {draft && <td></td>}
              </tr>
            </tfoot>
          </table>
        </div>
      )}
      {draft && zero > 0 && <p className="msg warn">{t("pur_qty_to_type")}</p>}

      {o && o.receipts.length > 0 && (
        <p className="muted">
          {t("pur_receipts")} : {o.receipts.map((r) => `n° ${r.id} (${dateText(lang, r.validated ?? r.date)}${r.state === "done" ? ` · ${money(r.total)}` : ""})`).join(" · ")}
        </p>
      )}

      <div className="toolbar">
        {draft && (
          <>
            <button disabled={busy || !supplier} onClick={() => act(save, t("stk_saved"))}>{t("save")}</button>
            <button
              className="primary"
              disabled={busy || !supplier || lines.every((l) => !(l.qty > 0))}
              onClick={() =>
                window.confirm(t("pur_confirm_send")) &&
                act(async () => {
                  const oid = await save(false);
                  await purchaseApi.sendOrder(oid);
                  if (oid === id) await load();
                  else onSaved(oid);
                })
              }
            >
              {t("pur_mark_sent")}
            </button>
          </>
        )}
        {state !== "cancelled" && (lines.length > 0 || id !== null) && (
          <button disabled={busy || !supplier} onClick={print}>{t("pur_print_order")}</button>
        )}
        {canReceive && (
          <button
            className={draft ? "" : "primary"}
            disabled={busy}
            onClick={() =>
              act(async () => {
                if (draft) await save();
                setReceiptId(await purchaseApi.receiveOrder(id!));
              })
            }
          >
            {t("pur_receive")}
          </button>
        )}
        <span className="spacer" />
        {id !== null && ["draft", "sent", "partial"].includes(state) && allowed("purchase.edit") && (
          <button className="danger" disabled={busy} onClick={() => window.confirm(t("pur_confirm_cancel_order")) && act(async () => { await purchaseApi.cancelOrder(id); await load(); })}>
            {t("pur_cancel_order")}
          </button>
        )}
      </div>
    </div>
  );
}
