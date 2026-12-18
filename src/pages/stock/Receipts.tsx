import { KeyboardEvent, useEffect, useRef, useState } from "react";
import { catalogApi, VariantGrid } from "../../api/catalog";
import { CashSource, PAYMENT_METHODS, PaymentMethod, purchaseApi, SupplierOption, SupplierRow } from "../../api/purchase";
import { Receipt, ReceiptHead, ReceiptLine, ReceiptPay, stockApi } from "../../api/stock";
import { serialApi } from "../../api/serial";
import { useAuth } from "../../auth";
import { money, toCentimes, useT } from "../../i18n";
import Attachments from "../purchases/Attachments";
import { CashSourcePick, dateText, pct, priceChange } from "../purchases/common";
import { priceMargin } from "../../margin";
import { company, printPaper, ReceiptPaper } from "../purchases/print";
import "../purchases/purchases.css";
import { label, ProductSearch, qty, StateBadge, toQty } from "./common";
import { computeInvoice, Invoice, TVA_RATES } from "./invoice";
import ReceiptGrid from "./ReceiptGrid";
import ReceiptSerials from "./ReceiptSerials";

export default function Receipts() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [list, setList] = useState<ReceiptHead[]>([]);
  const [openId, setOpenId] = useState<number | null>(null);
  const [error, setError] = useState("");

  const reload = () => stockApi.receipts().then(setList, (x) => setError(err(x)));
  useEffect(() => {
    if (openId === null) reload();
  }, [openId]);

  async function create() {
    try {
      setOpenId(await stockApi.saveReceipt({ id: null, supplier: null, reference: null, lines: [] }));
    } catch (x) {
      setError(err(x));
    }
  }

  if (openId !== null)
    return (
      <div className="pur">
        <div className="pur-view">
          <ReceiptView id={openId} onBack={() => setOpenId(null)} />
        </div>
      </div>
    );

  return (
    <>
      <div className="toolbar">
        {allowed("stock.receive") && <button className="primary" onClick={create}>{t("stk_new_receipt")}</button>}
      </div>
      {error && <p className="msg error">{error}</p>}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("stk_date")}</th>
                <th>{t("stk_supplier")}</th>
                <th>{t("pur_invoice")}</th>
                <th>{t("pur_delivery_ref")}</th>
                <th className="num">{t("stk_lines")}</th>
                <th className="num">{t("pur_total_ttc")}</th>
                <th>{t("stk_status")}</th>
                <th>{t("stk_user")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((r) => (
                <tr key={r.id} className="clickable" onClick={() => setOpenId(r.id)}>
                  <td>{r.id}</td>
                  <td className="muted nowrap">{dateText(lang, r.date, true)}</td>
                  <td>
                    {r.supplier}
                    {r.order_id && <span className="badge">{t("pur_order_n", { n: r.order_id })}</span>}
                  </td>
                  <td>
                    {r.invoice_number}
                    {!!r.attachments && <span className="badge" title={t("pur_att_title")}>{t("pur_att_count", { n: r.attachments })}</span>}
                  </td>
                  <td>{r.reference}</td>
                  <td className="num">{r.lines}</td>
                  <td className="num">{r.state === "done" ? money(r.total) : ""}</td>
                  <td><StateBadge state={r.state} /></td>
                  <td className="muted">{r.user_name}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

const finite = (n: number) => (Number.isFinite(n) ? n : 0);
const packSize = (l: ReceiptLine) => (l.pack_size && l.pack_size > 1 ? l.pack_size : l.pack_qty && l.pack_qty > 1 ? l.pack_qty : 0);
const dinars = (c: number | null | undefined) => (c ? String(c / 100) : "");

export function ReceiptView({ id, onBack }: { id: number; onBack: () => void }) {
  const { t, err, lang } = useT();
  const { allowed, me } = useAuth();
  const [r, setR] = useState<Receipt | null>(null);
  const [suppliers, setSuppliers] = useState<SupplierOption[]>([]);
  // Bumped on each load so the uncontrolled inputs show the saved values.
  const [version, setVersion] = useState(0);
  const [returns, setReturns] = useState<Record<number, string>>({});
  // Serial articles: the line whose serials are shown, and the serials picked to go back to the supplier.
  const [serialsOf, setSerialsOf] = useState<number | null>(null);
  const [retCodes, setRetCodes] = useState<Record<number, string[]>>({});
  const [validating, setValidating] = useState(false);
  // Size × colour entry offered for an article with two attributes: the grid and the variant picked.
  const [grid, setGrid] = useState<{ grid: VariantGrid; product_id: number } | null>(null);
  const [discountIn, setDiscountIn] = useState<"pct" | "amount">("pct");
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const scan = useRef<HTMLInputElement>(null);
  const draft = r?.state === "draft" && allowed("stock.receive");
  const salePrices = allowed("product.price");

  const load = () =>
    stockApi.receipt(id).then((x) => {
      setR(x);
      setDiscountIn(x.discount_amount > 0 ? "amount" : "pct");
      setVersion((v) => v + 1);
    }, (x) => setError(err(x)));
  useEffect(() => {
    load();
    purchaseApi.options().then(setSuppliers, () => {});
  }, [id]);

  const save = (x: Receipt) =>
    stockApi.saveReceipt({
      id,
      supplier_id: x.supplier_id,
      supplier: x.supplier_id ? null : x.supplier,
      reference: x.reference,
      invoice_number: x.invoice_number,
      invoice_date: x.invoice_date,
      discount_pct: finite(x.discount_pct),
      discount_amount: finite(x.discount_amount),
      costs: finite(x.costs),
      costs_label: x.costs_label,
      costs_tva: x.costs_tva,
      costs_on_invoice: !!x.costs_on_invoice,
      stamp: finite(x.stamp),
      paper_total: x.paper_total,
      lines: x.lines.map((l) => ({
        product_id: l.product_id,
        qty: finite(l.qty),
        unit_cost: l.price,
        price: finite(l.price),
        discount: finite(l.discount),
        free_qty: finite(l.free_qty),
        tva_rate: l.tva_rate,
        packs: l.packs ?? null,
        pack_size: l.packs != null ? packSize(l) || null : null,
        lot_code: l.lot_code,
        expiry: l.expiry,
        order_line_id: l.order_line_id ?? null,
        sale_price: l.new_sale_price ?? null,
      })),
    });

  async function run(action: () => Promise<unknown>, ok?: string) {
    try {
      setMsg("");
      await action();
      setError("");
      if (ok !== undefined) setMsg(ok);
      await load();
    } catch (x) {
      setMsg("");
      setError(err(x));
    }
  }

  if (!r) return error ? <p className="msg error">{error}</p> : null;

  const set = (patch: Partial<Receipt>) => setR({ ...r, ...patch });
  const setLine = (i: number, patch: Partial<ReceiptLine>) =>
    setR({ ...r, lines: r.lines.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  const inv = computeInvoice(r, r.lines);
  const lots = r.lines.some((l) => l.track_lots);
  const done = r.state === "done";
  const old = done && !r.with_tva;
  const canReturn = done && allowed("stock.receive");
  const supplierName = suppliers.find((s) => s.id === r.supplier_id)?.name ?? r.supplier ?? "";
  const ttc = done ? r.total : inv.ttc;
  const gap = r.paper_total != null ? r.paper_total - ttc : 0;
  const focusScan = () => setTimeout(() => scan.current?.focus(), 0);
  const lineSerials = (l: ReceiptLine) =>
    (r.serials ?? []).filter((s) => (done ? s.receipt_line_id === l.id : s.product_id === l.product_id));

  async function addProduct(p: { product_id: number; template_id?: number }) {
    if (p.template_id) {
      const g = await catalogApi.variantGrid(p.template_id).catch(() => null);
      if (g?.available && (g.cells?.length ?? 0) > 1) return setGrid({ grid: g, product_id: p.product_id });
    }
    await addOne(p);
  }

  async function addOne(p: { product_id: number }) {
    await run(async () => {
      await save(r!);
      await stockApi.receiptAdd(id, p.product_id);
    });
    focusScan();
  }

  // One line per variant with a quantity: added to its line when the receipt already has it.
  async function addGrid(cells: { product_id: number; qty: number }[]) {
    setGrid(null);
    await run(async () => {
      await save(r!);
      for (const c of cells) if (!r!.lines.some((l) => l.product_id === c.product_id)) await stockApi.receiptAdd(id, c.product_id);
      const x = await stockApi.receipt(id);
      await save({
        ...x,
        lines: x.lines.map((l) => {
          const c = cells.find((c) => c.product_id === l.product_id);
          if (!c) return l;
          const had = r!.lines.find((o) => o.product_id === l.product_id);
          return { ...l, packs: null, qty: (had ? finite(had.qty) : 0) + c.qty };
        }),
      });
      setMsg(t("stk_grid_added", { n: cells.length }));
    });
    focusScan();
  }

  async function loadSupplierProducts() {
    if (!r!.supplier_id) return setError(err("supplier_required"));
    await run(async () => {
      const items = await purchaseApi.catalogue(r!.supplier_id!);
      const add = items.filter((i) => !r!.lines.some((l) => l.product_id === i.product_id));
      await save({
        ...r!,
        lines: [
          ...r!.lines,
          ...add.map((i) => ({
            product_id: i.product_id, name: i.name, name_ar: i.name_ar, qty: 0, unit_cost: i.last_price ?? i.cost_price,
            price: i.last_price ?? i.cost_price, discount: 0, free_qty: 0, tva_rate: i.tva_rate, lot_code: null, expiry: null,
            track_lots: i.track_lots, pack_qty: i.pack_qty,
          })),
        ],
      });
      setMsg(add.length ? t("pur_loaded", { n: add.length }) : t("pur_loaded_none"));
    });
  }

  // Enter goes to the next field of the line; after the last one, back to the scan field.
  function onLineKey(e: KeyboardEvent<HTMLTableSectionElement>) {
    const el = e.target as HTMLElement;
    if (e.key !== "Enter" || !el.matches("[data-nav]")) return;
    e.preventDefault();
    const row = el.closest("tr");
    const fields = Array.from(row?.querySelectorAll<HTMLInputElement | HTMLSelectElement>("[data-nav]") ?? []);
    const next = fields[fields.indexOf(el as HTMLInputElement) + 1];
    if (next) {
      next.focus();
      if (next instanceof HTMLInputElement) next.select();
    } else {
      scan.current?.focus();
    }
  }

  async function print() {
    let supplier: SupplierRow | null = null;
    if (r!.supplier_id && allowed("purchase.view")) supplier = await purchaseApi.supplier(r!.supplier_id).catch(() => null);
    const store = me.stores.find((x) => x.id === r!.store_id)?.name ?? "";
    await printPaper(lang, <ReceiptPaper r={r!} inv={inv} supplier={supplier} supplierName={supplierName} c={await company()} store={store} />);
  }

  return (
    <>
      <div className="toolbar pur-head">
        <button className="ghost" onClick={onBack}>{t("back")}</button>
        <h2>{t("pur_kind_receipt", { n: r.id })}</h2>
        <StateBadge state={r.state} />
        {r.order_id && <span className="badge">{t("pur_receipt_from_order", { n: r.order_id })}</span>}
        <span className="muted">{dateText(lang, r.date, true)} · {r.user_name}</span>
        <span className="spacer" />
        {r.lines.length > 0 && <button onClick={() => run(print)}>{t("pur_print_receipt")}</button>}
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}

      <div className="card form">
        <label>
          {t("stk_supplier")}
          <select
            disabled={!draft || !!r.order_id}
            value={r.supplier_id ?? ""}
            onChange={(e) => {
              const supplier_id = e.target.value ? Number(e.target.value) : null;
              run(() => save({ ...r, supplier_id }));
            }}
          >
            <option value="">{t("pur_pick_supplier")}</option>
            {suppliers.map((s) => (
              <option key={s.id} value={s.id}>{s.name}</option>
            ))}
            {r.supplier_id && !suppliers.some((s) => s.id === r.supplier_id) && <option value={r.supplier_id}>{r.supplier}</option>}
          </select>
          {!r.supplier_id && r.supplier && <span className="sub">{t("pur_old_supplier", { x: r.supplier })}</span>}
        </label>
        <label>
          {t("pur_invoice_number")}
          <input disabled={!draft} value={r.invoice_number ?? ""} onChange={(e) => set({ invoice_number: e.target.value || null })} />
        </label>
        <label>
          {t("pur_invoice_date")}
          <input type="date" disabled={!draft} value={r.invoice_date ?? ""} onChange={(e) => set({ invoice_date: e.target.value || null })} />
        </label>
        <label>
          {t("pur_delivery_ref")}
          <input disabled={!draft} value={r.reference ?? ""} onChange={(e) => set({ reference: e.target.value || null })} />
        </label>
      </div>

      {draft && (
        <div className="toolbar">
          <ProductSearch
            autoFocus
            inputRef={scan}
            onScan={async (code) => {
              await run(async () => {
                await save(r);
                const s = await stockApi.receiptScan(id, code);
                setMsg(t("stk_scanned", { qty: qty(s.qty), name: label(lang, s) }));
              });
              focusScan();
            }}
            onPick={addProduct}
          />
          <button disabled={!r.supplier_id} title={r.supplier_id ? "" : t("err_supplier_required")} onClick={loadSupplierProducts}>
            {t("pur_load_products")}
          </button>
        </div>
      )}

      {grid && (
        <ReceiptGrid
          grid={grid.grid}
          onAdd={addGrid}
          onOne={() => {
            const one = grid.product_id;
            setGrid(null);
            addOne({ product_id: one });
          }}
          onClose={() => setGrid(null)}
        />
      )}

      {r.lines.length === 0 ? (
        <p className="empty">{draft ? t("pur_order_empty") : t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table rcv-table">
            <thead>
              <tr>
                <th>{t("product")}</th>
                <th className="num">{t("qty")}</th>
                <th className="num" title={t("pur_free_hint")}>{t("pur_free")}</th>
                <th className="num">{t("pur_price_ht")}</th>
                <th className="num">{t("pur_line_discount")}</th>
                <th className="num">{t("pur_tva")}</th>
                <th className="num">{t("pur_total_ht")}</th>
                <th className="num" title={t("pur_real_cost_hint")}>{t("pur_real_cost")}</th>
                {lots && <th>{t("stk_lot")}</th>}
                {lots && <th>{t("stk_expiry")}</th>}
                <th className="num" title={draft && salePrices ? t("pur_sale_hint") : undefined}>{t("pur_sale_price")}</th>
                {done && <th className="num">{t("stk_returned")}</th>}
                {canReturn && <th className="num">{t("stk_return_qty")}</th>}
                {draft && <th></th>}
              </tr>
            </thead>
            <tbody onKeyDown={onLineKey}>
              {r.lines.map((l, i) => {
                const cost = done ? l.unit_cost : Math.round(inv.unitCost[i] ?? 0);
                const change = draft ? priceChange(cost, l.last_price) : null;
                const sale = l.new_sale_price ?? l.sale_price ?? 0;
                const m = sale > 0 ? priceMargin(sale, l.product_tva ?? l.tva_rate, cost) : null;
                const size = packSize(l);
                const inPacks = l.packs != null && size > 0;
                const empty = !(l.qty > 0) && !(l.free_qty > 0);
                return (
                  <tr key={`${version}-${i}`} className={draft && empty ? "muted" : ""}>
                    <td className="rcv-product">
                      {label(lang, l)}
                      {(l.supplier_ref || size > 0) && (
                        <span className="sub">{[l.supplier_ref, size ? t("pur_pack_of", { n: qty(size) }) : ""].filter(Boolean).join(" · ")}</span>
                      )}
                      {!!l.track_serials && (
                        <button type="button" className={`ghost sub${lineSerials(l).length === finite(l.qty) + finite(l.free_qty) ? "" : " up"}`}
                          onClick={() => setSerialsOf(i)}>
                          {t("ser_count", { n: lineSerials(l).length, qty: qty(finite(l.qty) + finite(l.free_qty)) })}
                        </button>
                      )}
                    </td>
                    <td className="num">
                      {draft ? (
                        <span className="rcv-qty">
                          <input
                            data-nav
                            className="num"
                            inputMode="decimal"
                            placeholder="0"
                            aria-label={t("qty")}
                            defaultValue={inPacks ? l.packs || "" : l.qty || ""}
                            onFocus={(e) => e.target.select()}
                            onChange={(e) => {
                              const v = toQty(e.target.value || "0");
                              setLine(i, inPacks ? { packs: v, qty: v * size } : { qty: v });
                            }}
                          />
                          {size > 0 && (
                            <select
                              aria-label={t("pur_unit")}
                              value={inPacks ? "pack" : "unit"}
                              onChange={(e) => {
                                setLine(i, e.target.value === "pack" ? { packs: finite(l.qty) / size, pack_size: size } : { packs: null });
                                setVersion((v) => v + 1);
                              }}
                            >
                              <option value="unit">{t("pur_unit_short")}</option>
                              <option value="pack">{t("pur_pack_short", { n: qty(size) })}</option>
                            </select>
                          )}
                        </span>
                      ) : (
                        qty(l.qty)
                      )}
                      {inPacks && l.qty > 0 && <span className="sub">{t("pur_units_eq", { n: qty(l.qty) })}</span>}
                      {!draft && l.packs != null && l.pack_size && <span className="sub">{t("pur_packs", { n: qty(l.packs) })}</span>}
                    </td>
                    <td className="num">
                      {draft ? (
                        <input data-nav className="num xs" inputMode="decimal" placeholder="0" aria-label={t("pur_free")} defaultValue={l.free_qty || ""}
                          onFocus={(e) => e.target.select()} onChange={(e) => setLine(i, { free_qty: toQty(e.target.value || "0") })} />
                      ) : l.free_qty ? qty(l.free_qty) : ""}
                    </td>
                    <td className="num">
                      {draft ? (
                        <input data-nav className="num" inputMode="decimal" aria-label={t("pur_price_ht")} defaultValue={l.price / 100}
                          onFocus={(e) => e.target.select()} onChange={(e) => setLine(i, { price: toCentimes(e.target.value) })} />
                      ) : money(l.price)}
                    </td>
                    <td className="num">
                      {draft ? (
                        <input data-nav className="num xs" inputMode="decimal" placeholder="0" aria-label={t("pur_line_discount")} defaultValue={l.discount || ""}
                          onFocus={(e) => e.target.select()} onChange={(e) => setLine(i, { discount: toQty(e.target.value || "0") })} />
                      ) : l.discount ? pct(l.discount) : ""}
                    </td>
                    <td className="num">
                      {draft ? (
                        <select data-nav className="tva" aria-label={t("pur_tva")} value={l.tva_rate} onChange={(e) => setLine(i, { tva_rate: Number(e.target.value) })}>
                          {TVA_RATES.map((x) => <option key={x} value={x}>{`\u2066${x} %\u2069`}</option>)}
                        </select>
                      ) : `\u2066${l.tva_rate} %\u2069`}
                    </td>
                    <td className="num">{money(inv.lineHt[i] ?? 0)}</td>
                    <td className="num">
                      <strong>{money(cost)}</strong>
                      {change && (
                        <>
                          <span className={`sub ${change.up ? "up" : "down"}`}>{change.text}</span>
                          <span className="sub">{t("pur_was", { x: money(l.last_price!) })}</span>
                        </>
                      )}
                    </td>
                    {lots && (
                      <td>
                        {draft && l.track_lots ? (
                          <input data-nav className="lot" required value={l.lot_code ?? ""} onChange={(e) => setLine(i, { lot_code: e.target.value })} />
                        ) : (
                          l.lot_code
                        )}
                      </td>
                    )}
                    {lots && (
                      <td>
                        {draft && l.track_lots ? (
                          <input type="date" value={l.expiry ?? ""} onChange={(e) => setLine(i, { expiry: e.target.value || null })} />
                        ) : (
                          l.expiry
                        )}
                      </td>
                    )}
                    <td className="num">
                      {draft && salePrices ? (
                        <input
                          data-nav
                          className="num"
                          inputMode="decimal"
                          title={t("pur_sale_hint")}
                          placeholder={String((l.sale_price ?? 0) / 100)}
                          defaultValue={l.new_sale_price != null ? l.new_sale_price / 100 : ""}
                          onChange={(e) => setLine(i, { new_sale_price: e.target.value.trim() ? toCentimes(e.target.value) : null })}
                        />
                      ) : (
                        money(sale)
                      )}
                      {m !== null && <span className={`sub ${m < 0 ? "up" : ""}`} title={t("pur_margin_hint")}>{t("pur_margin")} {pct(m)}</span>}
                    </td>
                    {done && <td className="num">{qty(l.returned ?? 0)}</td>}
                    {canReturn && (
                      <td className="num">
                        <input className="num" inputMode="decimal" value={returns[l.id!] ?? ""} readOnly={!!l.track_serials}
                          onClick={() => l.track_serials && setSerialsOf(i)} onChange={(e) => setReturns({ ...returns, [l.id!]: e.target.value })} />
                      </td>
                    )}
                    {draft && (
                      <td className="actions">
                        <button
                          className="ghost"
                          aria-label={t("stk_remove")}
                          title={t("stk_remove")}
                          onClick={() => {
                            setR({ ...r, lines: r.lines.filter((_, j) => j !== i) });
                            setVersion((v) => v + 1);
                          }}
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

      {r.lines.length > 0 && (
        <div className="rcv-foot">
          <div className="card rcv-footer-fields">
            <h3>{t("pur_invoice_footer")}</h3>
            <div className="rcv-fields" key={version}>
              <label>
                {t("pur_global_discount")}
                <span className="rcv-pair">
                  <input
                    disabled={!draft}
                    className="num"
                    inputMode="decimal"
                    placeholder="0"
                    defaultValue={discountIn === "pct" ? r.discount_pct || "" : dinars(r.discount_amount)}
                    onChange={(e) =>
                      set(discountIn === "pct"
                        ? { discount_pct: toQty(e.target.value || "0"), discount_amount: 0 }
                        : { discount_amount: toCentimes(e.target.value || "0"), discount_pct: 0 })
                    }
                  />
                  <span className="segmented">
                    {(["pct", "amount"] as const).map((k) => (
                      <button
                        key={k}
                        type="button"
                        disabled={!draft}
                        className={discountIn === k ? "active" : ""}
                        onClick={() => {
                          setDiscountIn(k);
                          set({ discount_pct: 0, discount_amount: 0 });
                          setVersion((v) => v + 1);
                        }}
                      >
                        {k === "pct" ? "%" : "DA"}
                      </button>
                    ))}
                  </span>
                </span>
              </label>
              <label>
                {t("pur_stamp")}
                <input disabled={!draft} className="num" inputMode="decimal" placeholder="0" defaultValue={dinars(r.stamp)}
                  onChange={(e) => set({ stamp: toCentimes(e.target.value || "0") })} />
                <span className="hint">{t("pur_stamp_hint")}</span>
              </label>
              <label>
                {t("pur_costs")}
                <input disabled={!draft} className="num" inputMode="decimal" placeholder="0" defaultValue={dinars(r.costs)}
                  onChange={(e) => set({ costs: toCentimes(e.target.value || "0") })} />
              </label>
              <label>
                {t("pur_costs_label")}
                <input disabled={!draft} placeholder={t("pur_costs_placeholder")} defaultValue={r.costs_label ?? ""}
                  onChange={(e) => set({ costs_label: e.target.value || null })} />
              </label>
              <label className="pur-check rcv-wide">
                <input type="checkbox" disabled={!draft} checked={!!r.costs_on_invoice} onChange={(e) => set({ costs_on_invoice: e.target.checked })} />
                <span>
                  {t("pur_costs_on_invoice")}
                  <span className="hint">{r.costs_on_invoice ? t("pur_costs_on_hint") : t("pur_costs_off_hint")}</span>
                </span>
              </label>
              {!!r.costs_on_invoice && (
                <label>
                  {t("pur_costs_tva")}
                  <select disabled={!draft} value={r.costs_tva} onChange={(e) => set({ costs_tva: Number(e.target.value) })}>
                    {TVA_RATES.map((x) => <option key={x} value={x}>{`\u2066${x} %\u2069`}</option>)}
                  </select>
                </label>
              )}
              <label className="rcv-paper">
                {t("pur_paper_total")}
                <input disabled={!draft} className="num" inputMode="decimal" placeholder={t("pur_paper_placeholder")} defaultValue={dinars(r.paper_total)}
                  onChange={(e) => set({ paper_total: e.target.value.trim() ? toCentimes(e.target.value) : null })} />
              </label>
            </div>
          </div>
          <Totals r={r} inv={inv} gap={gap} />
        </div>
      )}

      <div className="card rcv-att">
        <h3>{t("pur_att_title")}</h3>
        <Attachments
          items={r.attachments}
          receiptId={id}
          canAdd={allowed("stock.receive") && r.state !== "cancelled"}
          canRemove={draft}
          onChange={load}
        />
      </div>

      <div className="toolbar">
        {draft && (
          <>
            <button onClick={() => run(() => save(r), t("stk_saved"))}>{t("save")}</button>
            <button className="primary" disabled={!r.lines.some((l) => l.qty > 0 || l.free_qty > 0)} onClick={() => setValidating(true)}>
              {t("stk_validate")}
            </button>
            <span className="spacer" />
            <button className="ghost" onClick={() => window.confirm(t("stk_confirm_cancel")) && run(() => stockApi.cancelReceipt(id))}>
              {t("stk_cancel_doc")}
            </button>
          </>
        )}
        {canReturn && (
          <button
            disabled={!Object.values(returns).some((v) => toQty(v) > 0)}
            onClick={() =>
              run(async () => {
                const lines = Object.entries(returns)
                  .filter(([, v]) => toQty(v) > 0)
                  .map(([lineId, v]) => ({ line_id: Number(lineId), qty: toQty(v) }));
                await stockApi.returnToSupplier(id, lines, Object.values(retCodes).flat());
                setReturns({});
                setRetCodes({});
              }, t("stk_saved"))
            }
          >
            {t("stk_save_return")}
          </button>
        )}
        {old && <span className="muted">{t("pur_old_receipt")}</span>}
      </div>

      {serialsOf !== null && r.lines[serialsOf] && (() => {
        const l = r.lines[serialsOf];
        return (
          <ReceiptSerials
            title={label(lang, l)}
            qty={finite(l.qty) + finite(l.free_qty)}
            codes={lineSerials(l)}
            onAdd={draft ? async (code) => {
              const c = await serialApi.receiptAdd(id, l.product_id, code);
              setR((x) => x && { ...x, serials: [...x.serials, { product_id: l.product_id, code: c, state: null }] });
            } : undefined}
            onRemove={draft ? async (code) => {
              await serialApi.receiptRemove(id, code);
              setR((x) => x && { ...x, serials: x.serials.filter((s) => s.code !== code) });
            } : undefined}
            returnable={canReturn}
            picked={retCodes[l.id!] ?? []}
            onPick={(codes) => {
              setRetCodes({ ...retCodes, [l.id!]: codes });
              setReturns({ ...returns, [l.id!]: codes.length ? String(codes.length) : "" });
            }}
            onClose={() => (setSerialsOf(null), focusScan())}
          />
        );
      })()}

      {validating && (
        <ValidateDialog
          r={r}
          total={inv.ttc}
          gap={gap}
          supplierName={supplierName}
          onClose={() => setValidating(false)}
          onConfirm={async (pay, acceptGap) => {
            await save(r);
            await stockApi.validateReceipt(id, pay, acceptGap);
            setValidating(false);
            setError("");
            setMsg(t("stk_saved"));
            await load();
          }}
        />
      )}
    </>
  );
}

// The footer of the invoice: computed live on a draft, as validated afterwards.
function Totals({ r, inv, gap }: { r: Receipt; inv: Invoice; gap: number }) {
  const { t } = useT();
  const done = r.state === "done";
  const old = done && !r.with_tva;
  const ht = done ? r.total_ht : inv.ht;
  const taxes = done ? r.taxes : inv.taxes;
  const stamp = done ? r.stamp : inv.stamp;
  const ttc = done ? r.total : inv.ttc;
  const bad = r.paper_total != null && Math.abs(gap) > 100;
  const rows: [string, string, string?][] = [];
  if (!old) {
    rows.push([t("pur_lines_ht"), money(inv.linesHt)]);
    if (inv.discount > 0) rows.push([`${t("pur_global_discount")}${r.discount_pct > 0 ? ` (${pct(r.discount_pct)})` : ""}`, `\u2066− ${money(inv.discount)}\u2069`]);
    if (inv.costs > 0) rows.push([r.costs_label || t("pur_costs"), `\u2066+ ${money(inv.costs)}\u2069`]);
  }
  rows.push([t("pur_total_ht"), money(ht), "strong"]);
  for (const x of taxes) if (x.rate > 0) rows.push([t("pur_tva_line", { rate: x.rate, base: money(x.base) }), money(x.tva)]);
  if (stamp > 0) rows.push([t("pur_stamp"), money(stamp)]);
  if (!old && !r.costs_on_invoice && r.costs > 0) rows.push([r.costs_label || t("pur_costs"), t("pur_costs_apart", { x: money(r.costs) }), "note"]);
  return (
    <div className="card rcv-totals">
      <dl>
        {rows.map(([k, v, tone], i) => (
          <div key={i} className={tone ?? ""}>
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
      <div className="rcv-ttc">
        <span>{old ? t("total") : t("pur_total_ttc")}</span>
        <strong>{money(ttc)}</strong>
      </div>
      {r.paper_total != null && (
        <div className={`rcv-gap ${bad ? "bad" : "ok"}`} role={bad ? "alert" : undefined}>
          <span>{t("pur_paper_says", { x: money(r.paper_total) })}</span>
          <strong>{bad ? t("pur_gap", { x: money(Math.abs(gap)), dir: gap > 0 ? "+" : "−" }) : t("pur_gap_ok")}</strong>
        </div>
      )}
    </div>
  );
}

function ValidateDialog({
  r,
  total,
  gap,
  supplierName,
  onClose,
  onConfirm,
}: {
  r: Receipt;
  total: number;
  gap: number;
  supplierName: string;
  onClose: () => void;
  onConfirm: (pay: ReceiptPay | null, acceptGap: boolean) => Promise<void>;
}) {
  const { t, err } = useT();
  const { allowed, me } = useAuth();
  const [error, setError] = useState("");
  const [paid, setPaid] = useState(false);
  const [amount, setAmount] = useState(String(total / 100));
  const [method, setMethod] = useState<PaymentMethod>("cash");
  const [reference, setReference] = useState("");
  const [accept, setAccept] = useState(false);
  const [busy, setBusy] = useState(false);
  // Cash paid at delivery comes out of the safe (null) or the drawer of an open till, as in the supplier payment.
  const [tills, setTills] = useState<CashSource[]>([]);
  const [session, setSession] = useState<number | null>(null);
  const kept = r.lines.filter((l) => l.qty > 0 || l.free_qty > 0);
  const empty = r.lines.length - kept.length;
  const sales = kept.filter((l) => l.new_sale_price != null && l.new_sale_price !== l.sale_price).length;
  const canPay = !!r.supplier_id && allowed("purchase.pay");
  const bad = r.paper_total != null && Math.abs(gap) > 100;
  const needsManager = bad && me.permissions["purchase.invoice_gap"] === "approval";
  const till = method === "cash" ? tills.find((x) => x.session_id === session) : undefined;
  useEffect(() => {
    if (paid && canPay) purchaseApi.cashSources().then(setTills, () => setTills([]));
  }, [paid, canPay]);

  async function confirm() {
    setBusy(true);
    try {
      const pay = { amount: toCentimes(amount), method, reference: reference || null, session_id: till?.session_id ?? null };
      await onConfirm(paid && canPay ? pay : null, bad && accept);
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal pur-modal" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()}>
        <h2>{t("pur_validate_title")}</h2>
        <p>{t("pur_validate_text")}</p>
        <ul>
          {r.supplier_id ? (
            <li>{t("pur_validate_debt", { x: money(total), s: supplierName })}</li>
          ) : (
            <li className="up">{t("pur_no_supplier_warn")}</li>
          )}
          {sales > 0 && <li>{t("pur_validate_sales", { n: sales })}</li>}
          {kept.some((l) => l.free_qty > 0) && <li>{t("pur_validate_free", { n: qty(kept.reduce((s, l) => s + (l.free_qty || 0), 0)) })}</li>}
          {empty > 0 && <li className="muted">{t("pur_validate_empty", { n: empty })}</li>}
        </ul>
        {bad && (
          <div className="rcv-gap bad" role="alert">
            <span>{t("pur_gap_text", { paper: money(r.paper_total!), total: money(total) })}</span>
            <strong>{t("pur_gap", { x: money(Math.abs(gap)), dir: gap > 0 ? "+" : "−" })}</strong>
            <label className="pur-check">
              <input type="checkbox" checked={accept} onChange={(e) => setAccept(e.target.checked)} />
              {t("pur_gap_accept")}
            </label>
            {needsManager && <span className="hint">{t("pur_gap_manager")}</span>}
          </div>
        )}
        {canPay && (
          <>
            <label className="pur-field pur-check">
              <input type="checkbox" checked={paid} onChange={(e) => setPaid(e.target.checked)} />
              {t("pur_paid_now")}
            </label>
            {paid && (
              <div className="form">
                <label>
                  {t("pur_amount")}
                  <input inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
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
              </div>
            )}
            {paid && till && <p className="msg warn">{t("pur_till_out_hint")}</p>}
          </>
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="form-actions">
          <button className="primary" disabled={busy || (bad && !accept)} onClick={confirm}>{t("stk_validate")}</button>
          <button className="ghost" onClick={onClose}>{t("cancel")}</button>
        </div>
      </div>
    </div>
  );
}
