import { FormEvent, useEffect, useState } from "react";
import { ResDetail, ResInput, ResMethod, reservationApi, ResProduct } from "../../api/reservation";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { centimes, dinars, PayFields, qtyText, todayIso } from "./common";
import { printReservation } from "./print";

// A line on screen: article (with what the screen knows of it) or free text, quantity and price as typed.
interface Row {
  key: number;
  product: Pick<ResProduct, "id" | "name" | "name_ar" | "sale_price" | "max_price" | "uom" | "stock" | "reserved"> | null;
  label: string;
  qty: string;
  price: string;
}

let next = 1;

// New reservation or change of an open one.
export default function Form({ id, onBack, onSaved }: { id: number | null; onBack: () => void; onSaved: (id: number) => void }) {
  const { t, err, lang } = useT();
  const { me } = useAuth();
  const [detail, setDetail] = useState<ResDetail | null>(null);
  const [mode, setMode] = useState<"existing" | "new">("existing");
  const [customer, setCustomer] = useState<{ id: number; label: string } | null>(null);
  const [name, setName] = useState("");
  const [phone, setPhone] = useState("");
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<{ id: number; name: string; phone: string | null }[]>([]);
  const [rows, setRows] = useState<Row[]>([]);
  const [pickup, setPickup] = useState("");
  const [hold, setHold] = useState("");
  const [holdDays, setHoldDays] = useState(7);
  const [note, setNote] = useState("");
  const [deposit, setDeposit] = useState("");
  const [method, setMethod] = useState<ResMethod>("cash");
  const [till, setTill] = useState<number | null>(null);
  const [picking, setPicking] = useState<number | "new" | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    reservationApi.settings().then((s) => setHoldDays(s.hold_days), () => {});
    if (id === null) return;
    reservationApi.get(id).then((d) => {
      setDetail(d);
      setMode(d.customer_id ? "existing" : "new");
      if (d.customer_id) setCustomer({ id: d.customer_id, label: `${d.customer_name}${d.customer_phone ? ` · ${d.customer_phone}` : ""}` });
      else (setName(d.customer_name ?? ""), setPhone(d.customer_phone ?? ""));
      setPickup(d.pickup_date ?? "");
      setHold(d.hold_until);
      setNote(d.note ?? "");
      setRows(
        d.lines.map((l) => ({
          key: next++,
          product: l.product_id
            ? { id: l.product_id, name: l.name ?? "", name_ar: l.name_ar, sale_price: l.unit_price, max_price: null, uom: l.uom, stock: l.stock ?? 0, reserved: 0 }
            : null,
          label: l.label ?? "",
          qty: qtyText(l.qty),
          price: dinars(l.unit_price) || "0",
        })),
      );
    }, (x) => setError(err(x)));
  }, [id]);

  useEffect(() => {
    if (mode !== "existing" || customer || query.trim().length < 2) return setFound([]);
    const h = setTimeout(() => reservationApi.customers(query).then(setFound, () => {}), 200);
    return () => clearTimeout(h);
  }, [query, mode, customer]);

  const setRow = (key: number, p: Partial<Row>) => setRows((rs) => rs.map((r) => (r.key === key ? { ...r, ...p } : r)));
  const total = rows.reduce((s, r) => s + Math.round((centimes(r.price) ?? 0) * Number(r.qty.replace(",", ".") || 0)), 0);
  const pname = (p: { name: string; name_ar: string | null }) => (lang === "ar" && p.name_ar ? p.name_ar : p.name);

  function picked(p: ResProduct) {
    const product = { ...p };
    if (picking === "new") {
      setRows((rs) => [...rs, { key: next++, product, label: "", qty: "1", price: dinars(p.sale_price) || "0" }]);
    } else if (picking !== null) {
      // A free item now in the catalogue: the line names its article, the agreed price stays.
      setRow(picking, { product });
    }
    setPicking(null);
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    const dep = centimes(deposit);
    if (dep === null) return setError(err("bad_amount"));
    const lines = [];
    for (const r of rows) {
      const qty = Number(r.qty.replace(",", "."));
      const price = centimes(r.price);
      if (!(qty > 0)) return setError(err("bad_qty"));
      if (price === null || (!r.product && !r.price.trim())) return setError(err("res_line_price"));
      lines.push({ product_id: r.product?.id ?? null, label: r.label.trim() || null, qty, unit_price: r.price.trim() ? price : null });
    }
    const input: ResInput = {
      id, customer_id: mode === "existing" ? customer?.id ?? null : null,
      customer_name: mode === "new" ? name.trim() || null : null, customer_phone: mode === "new" ? phone.trim() || null : null,
      pickup_date: pickup || null, hold_until: hold || null, lines, note: note.trim() || null,
    };
    setBusy(true);
    try {
      const rid = await reservationApi.save(input);
      if (!id) {
        if (dep > 0) await reservationApi.deposit(rid, dep, method, method === "cash" ? till : null);
        printReservation(lang, (localStorage.getItem("res_paper") as "80" | "a5") || "80", await reservationApi.get(rid)).catch(() => {});
      }
      onSaved(rid);
    } catch (x) {
      setError(err(x));
    } finally {
      setBusy(false);
    }
  }

  if (id !== null && !detail) return error ? <p className="msg error">{error}</p> : null;
  const who = mode === "existing" ? !!customer : !!(name.trim() && phone.trim());
  const holdHint = (() => {
    const d = new Date(`${pickup || todayIso()}T12:00:00`);
    d.setDate(d.getDate() + holdDays);
    return d.toLocaleDateString("sv-SE");
  })();

  return (
    <div className="res-view">
      <div className="toolbar res-head">
        <button className="ghost" onClick={onBack}>
          ← {detail ? detail.number : t("res_back_list")}
        </button>
        <h2>{detail ? `${t("res_edit")} · ${detail.number}` : t("res_new")}</h2>
      </div>
      {error && <p className="msg error">{error}</p>}
      <form className="card form res-form" onSubmit={submit}>
        <h3>{t("res_form_customer")}</h3>
        <div className="res-wide">
          <div className="segmented" role="tablist">
            <button type="button" className={mode === "existing" ? "active" : ""} onClick={() => setMode("existing")}>
              {t("res_existing_customer")}
            </button>
            <button type="button" className={mode === "new" ? "active" : ""} onClick={() => (setMode("new"), setCustomer(null))}>
              {t("res_new_customer")}
            </button>
          </div>
        </div>
        {mode === "existing" ? (
          customer ? (
            <div className="res-wide res-picked">
              <strong>{customer.label}</strong>
              <button type="button" className="ghost" onClick={() => setCustomer(null)}>{t("res_change")}</button>
            </div>
          ) : (
            <div className="res-wide res-search">
              <input placeholder={t("res_customer_search")} aria-label={t("res_customer_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
              {found.length > 0 && (
                <div className="res-pick">
                  {found.map((c) => (
                    <button type="button" key={c.id} onClick={() => (setCustomer({ id: c.id, label: `${c.name}${c.phone ? ` · ${c.phone}` : ""}` }), setQuery(""))}>
                      <strong>{c.name}</strong>
                      {c.phone && <span className="muted"><bdi dir="ltr">{c.phone}</bdi></span>}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )
        ) : (
          <>
            <label className="res-half">
              {t("res_customer_name")}
              <input value={name} onChange={(e) => setName(e.target.value)} />
            </label>
            <label className="res-half">
              {t("res_customer_phone")}
              <input dir="ltr" inputMode="tel" value={phone} onChange={(e) => setPhone(e.target.value)} />
            </label>
          </>
        )}

        <h3>{t("res_form_items")}</h3>
        <div className="res-wide res-lines">
          {rows.length === 0 && <p className="muted">{t("res_no_lines")}</p>}
          {rows.map((r) => {
            const over = r.product?.max_price && (centimes(r.price) ?? 0) > r.product.max_price;
            return (
              <div key={r.key} className="res-line">
                <div className="res-line-name">
                  {r.product ? (
                    <>
                      <strong>{pname(r.product)}</strong>
                      {r.label && <span className="muted res-small">{r.label}</span>}
                      <span className="muted res-small">
                        {t("res_stock_info", { s: qtyText(r.product.stock), r: qtyText(r.product.reserved) })}
                        {r.product.stock - r.product.reserved < Number(r.qty.replace(",", ".") || 0) && <> · <span className="res-warn">{t("res_to_order")}</span></>}
                      </span>
                    </>
                  ) : (
                    <>
                      <input aria-label={t("res_free_label")} placeholder={t("res_free_label")} value={r.label} onChange={(e) => setRow(r.key, { label: e.target.value })} />
                      <button type="button" className="ghost res-link" onClick={() => setPicking(r.key)}>{t("res_link_product")}</button>
                    </>
                  )}
                </div>
                <label className="res-line-qty">
                  {t("res_qty")}
                  <input inputMode="decimal" value={r.qty} onChange={(e) => setRow(r.key, { qty: e.target.value })} />
                </label>
                <label className="res-line-price">
                  {t("res_unit_price")}
                  <input inputMode="decimal" className={over ? "res-invalid" : ""} value={r.price} onChange={(e) => setRow(r.key, { price: e.target.value })} />
                  {r.product?.max_price ? <span className={`res-small ${over ? "res-danger" : "muted"}`}>{t("res_max_price", { x: money(r.product.max_price) })}</span> : null}
                </label>
                <button type="button" className="icon-btn" title={t("res_remove_line")} aria-label={t("res_remove_line")} onClick={() => setRows((rs) => rs.filter((x) => x.key !== r.key))}>
                  ✕
                </button>
              </div>
            );
          })}
          <div className="res-add">
            <button type="button" onClick={() => setPicking("new")}>+ {t("res_add_product")}</button>
            <button type="button" className="ghost" onClick={() => setRows((rs) => [...rs, { key: next++, product: null, label: "", qty: "1", price: "" }])}>
              + {t("res_add_free")}
            </button>
            <span className="spacer" />
            <strong>{t("res_total")} : {money(total)}</strong>
          </div>
        </div>

        <h3>{t("res_form_dates")}</h3>
        <label className="res-half">
          {t("res_pickup_date")}
          <input type="date" value={pickup} onChange={(e) => setPickup(e.target.value)} />
        </label>
        <label className="res-half">
          {t("res_hold_until")}
          <input type="date" min={pickup || undefined} value={hold} placeholder={holdHint} onChange={(e) => setHold(e.target.value)} />
          {!hold && <span className="muted res-small">{t("res_hold_default", { d: holdHint.split("-").reverse().join("/"), n: holdDays })}</span>}
        </label>
        <label className="res-wide">
          {t("res_note")}
          <textarea value={note} onChange={(e) => setNote(e.target.value)} />
        </label>

        {!id && (
          <>
            <h3>{t("res_form_deposit")}</h3>
            <div className="res-wide res-pay">
              <label>
                {t("res_deposit_amount")}
                <input inputMode="decimal" value={deposit} onChange={(e) => setDeposit(e.target.value)} placeholder="0" />
              </label>
              {(centimes(deposit) ?? 0) > 0 && <PayFields method={method} onMethod={setMethod} till={till} onTill={setTill} myName={me.name} />}
            </div>
          </>
        )}
        <div className="res-wide modal-actions">
          <button type="button" className="ghost" onClick={onBack}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy || !who || rows.length === 0}>
            {t(id ? "save" : "res_create")}
          </button>
        </div>
      </form>
      {picking !== null && <ProductPicker customerId={mode === "existing" ? customer?.id ?? null : null} onPick={picked} onClose={() => setPicking(null)} />}
    </div>
  );
}

function ProductPicker({ customerId, onPick, onClose }: { customerId: number | null; onPick: (p: ResProduct) => void; onClose: () => void }) {
  const { t, err, lang } = useT();
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<ResProduct[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    const h = setTimeout(() => reservationApi.products(query, customerId).then(setItems, (x) => setError(err(x))), 200);
    return () => clearTimeout(h);
  }, [query]);
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label={t("res_add_product")}>
      <div className="modal res-modal wide">
        <div className="res-modal-head">
          <h2>{t("res_add_product")}</h2>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t("cancel")}>✕</button>
        </div>
        <div className="modal-form res-dialog">
          <input autoFocus placeholder={t("res_product_search")} aria-label={t("res_product_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
          {error && <p className="msg error">{error}</p>}
          <div className="res-pick">
            {items.map((x) => (
              <button type="button" key={x.id} onClick={() => onPick(x)}>
                <strong>{lang === "ar" && x.name_ar ? x.name_ar : x.name}</strong>
                <span className="muted">
                  {money(x.sale_price)} · {t("res_stock_info", { s: qtyText(x.stock), r: qtyText(x.reserved) })}
                </span>
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
