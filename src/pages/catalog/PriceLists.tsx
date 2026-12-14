import { FormEvent, useEffect, useState } from "react";
import { api, Customer, Product } from "../../api";
import { catalogApi, ListKind, PriceItem, PriceList, PriceListRow } from "../../api/catalog";
import { useAuth } from "../../auth";
import { Key, money } from "../../i18n";
import { inLang, MoneyInput, useCatT } from "./common";

const KINDS: ListKind[] = ["store", "wholesale", "customer", "promo"];
const kindKey = (k: ListKind) => `cat_kind_${k}` as Key;

type Item = PriceItem & { uid: number };
let nextUid = 1;

export default function PriceLists() {
  const { t, catErr, lang } = useCatT();
  const { allowed, me } = useAuth();
  const [lists, setLists] = useState<PriceListRow[]>([]);
  const [list, setList] = useState<PriceList | null>(null);
  const [customerName, setCustomerName] = useState<string | null>(null);
  const [items, setItems] = useState<Item[]>([]);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [warnings, setWarnings] = useState<string[]>([]);
  const editable = allowed("product.price");

  const reload = () => catalogApi.listPriceLists().then(setLists).catch((x) => setError(catErr(x)));
  useEffect(() => {
    reload();
  }, []);

  async function open(id: number | null) {
    setOk("");
    setWarnings([]);
    setError("");
    if (id === null) {
      setList({ id: null, name: "", kind: "promo", store_id: null, customer_id: null, date_from: null, date_to: null, active: true });
      setCustomerName(null);
      setItems([]);
      return;
    }
    try {
      const r = await catalogApi.getPriceList(id);
      setList(r.list);
      setCustomerName(r.customer);
      setItems(r.items.map((i) => ({ ...i, uid: nextUid++ })));
    } catch (x) {
      setError(catErr(x));
    }
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      const out = await catalogApi.savePriceList(
        list!,
        items.map((i) => ({ product_id: i.product_id, price: i.price, min_qty: i.min_qty })),
      );
      setWarnings(out.warnings);
      setOk(t("cat_list_saved"));
      setError("");
      reload();
      await open(out.id);
      setOk(t("cat_list_saved"));
      setWarnings(out.warnings);
    } catch (x) {
      setError(catErr(x));
    }
  }

  const setItem = (uid: number, p: Partial<Item>) => setItems(items.map((i) => (i.uid === uid ? { ...i, ...p } : i)));
  const addProduct = (p: Product) =>
    setItems([
      ...items,
      {
        uid: nextUid++, product_id: p.id!, name: p.name, name_ar: p.name_ar, price: p.sale_price, min_qty: list?.kind === "wholesale" ? 10 : 0,
        sale_price: p.sale_price, cost_price: p.cost_price, max_price: null,
      },
    ]);

  const messages = (
    <>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {warnings.length > 0 && (
        <div className="msg warn">
          <ul>
            {warnings.map((w) => (
              <li key={w}>{t("cat_warn_below_cost", { x: w.split(":").slice(1).join(":") })}</li>
            ))}
          </ul>
        </div>
      )}
    </>
  );

  if (list)
    return (
      <form className="page" onSubmit={submit}>
        <div className="toolbar">
          <button type="button" className="ghost" onClick={() => setList(null)}>
            {t("back")}
          </button>
          <strong>{list.id === null ? t("cat_new_list") : list.name}</strong>
        </div>
        {messages}
        <fieldset className="card form" disabled={!editable}>
          <label>
            {t("name")}
            <input required autoFocus={list.id === null} value={list.name} onChange={(e) => setList({ ...list, name: e.target.value })} />
          </label>
          <label>
            {t("cat_kind")}
            <select value={list.kind} onChange={(e) => setList({ ...list, kind: e.target.value as ListKind })}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(kindKey(k))}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("store")}
            <select
              value={list.store_id ?? ""}
              onChange={(e) => setList({ ...list, store_id: e.target.value ? Number(e.target.value) : null })}
            >
              <option value="">{t("cat_all_stores")}</option>
              {me.stores.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
            </select>
          </label>
          {list.kind === "customer" && (
            <CustomerPick
              name={customerName}
              onPick={(c) => {
                setList({ ...list, customer_id: c.id });
                setCustomerName(c.name);
              }}
            />
          )}
          <label>
            {t("cat_date_from")}
            <input type="date" value={list.date_from ?? ""} onChange={(e) => setList({ ...list, date_from: e.target.value || null })} />
          </label>
          <label>
            {t("cat_date_to")}
            <input type="date" value={list.date_to ?? ""} onChange={(e) => setList({ ...list, date_to: e.target.value || null })} />
          </label>
          <label className="check">
            <input type="checkbox" checked={list.active} onChange={(e) => setList({ ...list, active: e.target.checked })} />
            {t("cat_active")}
          </label>
          <p className="help wide">{t("cat_list_help")}</p>
        </fieldset>

        {editable && <ProductPick onPick={addProduct} />}
        {items.length > 0 && (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("product")}</th>
                  <th className="num">{t("cat_base_price")}</th>
                  <th className="num">{t("cost_price")}</th>
                  <th className="num">{t("cat_max_price")}</th>
                  <th className="num">{t("cat_list_price")}</th>
                  <th className="num">{t("cat_min_qty")}</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {items.map((i) => {
                  const above = i.max_price !== null && i.price > i.max_price;
                  return (
                    <tr key={i.uid}>
                      <td>{inLang(lang, i.name, i.name_ar)}</td>
                      <td className="num">{money(i.sale_price)}</td>
                      <td className="num">{money(i.cost_price)}</td>
                      <td className="num">{i.max_price === null ? "" : money(i.max_price)}</td>
                      <td className={"num" + (above ? " bad" : "")}>
                        <MoneyInput
                          className="money"
                          disabled={!editable}
                          value={i.price}
                          onChange={(v) => setItem(i.uid, { price: v ?? 0 })}
                          aria-label={t("cat_list_price")}
                        />
                        {above && <span className="badge danger">{t("cat_above_max")}</span>}
                        {!above && i.price < i.cost_price && <span className="badge warn">{t("cat_below_cost")}</span>}
                      </td>
                      <td className="num">
                        <input
                          type="number"
                          min="0"
                          step="any"
                          style={{ width: 90 }}
                          disabled={!editable}
                          value={i.min_qty}
                          onChange={(e) => setItem(i.uid, { min_qty: Number(e.target.value) || 0 })}
                          aria-label={t("cat_min_qty")}
                        />
                      </td>
                      <td className="actions">
                        {editable && (
                          <button type="button" className="ghost" onClick={() => setItems(items.filter((x) => x.uid !== i.uid))}>
                            {t("cat_remove")}
                          </button>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
        {editable && (
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
            <button type="button" className="ghost" onClick={() => setList(null)}>{t("cancel")}</button>
          </div>
        )}
      </form>
    );

  return (
    <>
      <div className="toolbar">
        {editable && (
          <button className="primary" onClick={() => open(null)}>
            {t("cat_new_list")}
          </button>
        )}
      </div>
      {messages}
      {lists.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("cat_kind")}</th>
                <th>{t("store")}</th>
                <th>{t("customer")}</th>
                <th>{t("period")}</th>
                <th className="num">{t("cat_count")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {lists.map((l) => (
                <tr key={l.id} className={"clickable" + (l.active ? "" : " off")} onClick={() => open(l.id)}>
                  <td>{l.name}</td>
                  <td>{t(kindKey(l.kind))}</td>
                  <td className="muted">{l.store ?? t("cat_all_stores")}</td>
                  <td className="muted">{l.customer}</td>
                  <td className="muted">
                    {l.date_from || l.date_to ? `${l.date_from ?? "…"} → ${l.date_to ?? "…"}` : ""}
                  </td>
                  <td className="num">{l.items}</td>
                  <td>
                    <span className={"badge " + (l.running ? "ok" : "off")}>{t(l.running ? "cat_running" : "cat_not_running")}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function ProductPick({ onPick }: { onPick: (p: Product) => void }) {
  const { t, lang } = useCatT();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Product[]>([]);
  useEffect(() => {
    if (!query.trim()) return setFound([]);
    api.searchProducts(query).then(setFound).catch(() => setFound([]));
  }, [query]);
  return (
    <div className="search-box">
      <input placeholder={t("cat_add_item")} value={query} onChange={(e) => setQuery(e.target.value)} />
      {found.length > 0 && (
        <ul className="results">
          {found.slice(0, 20).map((p) => (
            <li
              key={p.id}
              onClick={() => {
                onPick(p);
                setQuery("");
              }}
            >
              <span>{inLang(lang, p.name, p.name_ar)}</span>
              <span className="muted">{money(p.sale_price)}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function CustomerPick({ name, onPick }: { name: string | null; onPick: (c: Customer & { id: number }) => void }) {
  const { t } = useCatT();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Customer[]>([]);
  useEffect(() => {
    if (!query.trim()) return setFound([]);
    api.listCustomers(query).then(setFound).catch(() => setFound([]));
  }, [query]);
  return (
    <label className="search-box">
      {t("customer")} {name && <strong>{name}</strong>}
      <input placeholder={t("cat_customer_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
      {found.length > 0 && (
        <ul className="results">
          {found.slice(0, 20).map((c) => (
            <li
              key={c.id}
              onClick={() => {
                onPick({ ...c, id: c.id! });
                setQuery("");
              }}
            >
              <span>{c.name}</span>
              <span className="muted">{c.phone}</span>
            </li>
          ))}
        </ul>
      )}
    </label>
  );
}
