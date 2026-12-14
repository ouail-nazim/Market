import { FormEvent, useEffect, useState } from "react";
import { api, Product } from "../../api";
import { Brand, catalogApi, Category, TemplateRow } from "../../api/catalog";
import { PromoKind, promoApi, Promotion, PromotionRow, PromoState, PromoTarget, TargetKind } from "../../api/customers";
import { useAuth } from "../../auth";
import { Key, money, toCentimes, useT } from "../../i18n";
import { dateText, DAYS, dayKey, promoKindKey, promoText } from "./common";

const KINDS: PromoKind[] = ["percent", "buy_get", "bundle", "amount"];
const TARGETS: TargetKind[] = ["product", "template", "category", "brand"];
const STATE_BADGE: Record<PromoState, string> = { running: "ok", waiting: "warn", planned: "warn", ended: "off", off: "off" };

const EMPTY: Promotion = {
  id: null, name: "", kind: "percent", value: 1000, buy_qty: 2, free_qty: 1, bundle_qty: 3, date_from: null, date_to: null,
  days: null, time_from: null, time_to: null, active: true, store_ids: [], targets: [],
};

const da = (c: number) => (c ? String(c / 100).replace(".", ",") : "");

export default function Promotions() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [rows, setRows] = useState<PromotionRow[] | null>(null);
  const [edit, setEdit] = useState<Promotion | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [version, setVersion] = useState(0);
  const editable = allowed("product.price");

  useEffect(() => {
    promoApi.list().then(setRows, (x) => setError(err(x)));
  }, [version]);

  async function open(id: number | null) {
    setOk("");
    setError("");
    try {
      setEdit(id === null ? { ...EMPTY } : await promoApi.get(id));
    } catch (x) {
      setError(err(x));
    }
  }

  if (edit)
    return (
      <Editor
        p={edit}
        editable={editable}
        onClose={() => setEdit(null)}
        onSaved={() => {
          setEdit(null);
          setOk(t("cli_promo_saved"));
          setVersion((v) => v + 1);
        }}
      />
    );

  const period = (p: PromotionRow) => {
    const parts = [];
    if (p.date_from || p.date_to) parts.push(`${p.date_from ? dateText(lang, p.date_from) : "…"} → ${p.date_to ? dateText(lang, p.date_to) : "…"}`);
    if (p.days) parts.push([...p.days].map((d) => t(dayKey(d))).join(" "));
    if (p.time_from && p.time_to) parts.push(`${p.time_from}–${p.time_to}`);
    return parts.join(" · ") || t("cli_promo_always");
  };

  return (
    <div className="cli-view">
      <div className="toolbar">
        <p className="hint">{t("cli_promo_intro")}</p>
        <span className="spacer" />
        {editable && (
          <button className="primary" onClick={() => open(null)}>
            {t("cli_promo_new")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {rows?.length === 0 ? (
        <p className="empty">{t("cli_promo_none")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("cli_promo_offer")}</th>
                <th>{t("cli_promo_targets")}</th>
                <th>{t("cli_promo_when")}</th>
                <th>{t("store")}</th>
                <th>{t("cli_promo_state")}</th>
                <th className="num">{t("cli_promo_given")}</th>
              </tr>
            </thead>
            <tbody>
              {rows?.map((p) => (
                <tr key={p.id} className="cli-row" onClick={() => open(p.id)}>
                  <td>
                    <strong>{p.name}</strong>
                  </td>
                  <td className="nowrap">{promoText(t, p)}</td>
                  <td className="cli-targets">{p.targets.map((x) => x.name).filter(Boolean).join(", ")}</td>
                  <td className="muted">{period(p)}</td>
                  <td className="muted">{p.stores.length ? p.stores.join(", ") : t("cli_all_stores")}</td>
                  <td>
                    <span className={`badge ${STATE_BADGE[p.state]}`}>{t(`cli_promo_state_${p.state}` as Key)}</span>
                  </td>
                  <td className="num">
                    {money(p.given)}
                    <small className="muted"> · {t("cli_promo_lines", { n: p.lines })}</small>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

function Editor({ p: initial, editable, onClose, onSaved }: { p: Promotion; editable: boolean; onClose: () => void; onSaved: () => void }) {
  const { t, err } = useT();
  const { me } = useAuth();
  const [p, setP] = useState<Promotion>(initial);
  const [percent, setPercent] = useState(initial.kind === "percent" ? String(initial.value / 100).replace(".", ",") : "10");
  const [amount, setAmount] = useState(initial.kind === "amount" || initial.kind === "bundle" ? da(initial.value) : "");
  const [targetKind, setTargetKind] = useState<TargetKind>("product");
  const [categories, setCategories] = useState<Category[]>([]);
  const [brands, setBrands] = useState<Brand[]>([]);
  const [error, setError] = useState("");
  const set = (patch: Partial<Promotion>) => setP({ ...p, ...patch });

  useEffect(() => {
    catalogApi.listCategories().then(setCategories, () => {});
    catalogApi.listBrands().then(setBrands, () => {});
  }, []);

  const addTarget = (x: PromoTarget) => {
    if (!p.targets.some((y) => y.kind === x.kind && y.target_id === x.target_id)) set({ targets: [...p.targets, x] });
  };
  const toggleDay = (d: string) => {
    const days = p.days ?? "1234567";
    const next = days.includes(d) ? days.replace(d, "") : [...days + d].sort().join("");
    if (next) set({ days: next.length < 7 ? next : null });
  };
  const toggleStore = (id: number) =>
    set({ store_ids: p.store_ids.includes(id) ? p.store_ids.filter((s) => s !== id) : [...p.store_ids, id] });

  async function submit(e: FormEvent) {
    e.preventDefault();
    const value =
      p.kind === "percent" ? Math.round(Number(percent.replace(",", ".")) * 100) : p.kind === "buy_get" ? 0 : toCentimes(amount);
    // "abc" would be sent as null (percent) or 0 DA (amount).
    const typed = p.kind === "percent" ? percent : p.kind === "buy_get" ? "0" : amount;
    if (!Number.isFinite(value) || !Number.isFinite(Number(typed.replace(/\s/g, "").replace(",", ".")))) {
      setError(err("bad_promotion"));
      return;
    }
    try {
      await promoApi.save({ ...p, value });
      onSaved();
    } catch (x) {
      setError(err(x));
    }
  }

  const num = (k: "buy_qty" | "free_qty" | "bundle_qty", label: Key, min: number) => (
    <label>
      {t(label)}
      <input type="number" min={min} step={1} value={p[k]} onChange={(e) => set({ [k]: Math.max(0, Math.round(Number(e.target.value) || 0)) })} />
    </label>
  );

  return (
    <form className="cli-view" onSubmit={submit}>
      <div className="toolbar cli-head">
        <button type="button" className="ghost" onClick={onClose}>
          {t("back")}
        </button>
        <h2>{initial.id === null ? t("cli_promo_new") : initial.name}</h2>
      </div>
      {error && <p className="msg error">{error}</p>}
      <fieldset className="card form cli-form" disabled={!editable}>
        <h3>{t("cli_promo_offer")}</h3>
        <label className="cli-wide">
          {t("name")}
          <input required autoFocus={initial.id === null} value={p.name} onChange={(e) => set({ name: e.target.value })} placeholder={t("cli_promo_name_hint")} />
        </label>
        <div className="cli-wide">
          <div className="segmented cli-wrap" role="tablist">
            {KINDS.map((k) => (
              <button type="button" key={k} className={p.kind === k ? "active" : ""} onClick={() => set({ kind: k })}>
                {t(promoKindKey(k))}
              </button>
            ))}
          </div>
          <p className="hint">{t(`cli_promo_kind_${p.kind}_hint` as Key)}</p>
        </div>
        {p.kind === "percent" && (
          <label>
            {t("cli_promo_percent")}
            <input inputMode="decimal" value={percent} onChange={(e) => setPercent(e.target.value)} />
          </label>
        )}
        {p.kind === "amount" && (
          <label>
            {t("cli_promo_amount")}
            <input inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
          </label>
        )}
        {p.kind === "buy_get" && (
          <>
            {num("buy_qty", "cli_promo_buy", 1)}
            {num("free_qty", "cli_promo_free", 1)}
          </>
        )}
        {p.kind === "bundle" && (
          <>
            {num("bundle_qty", "cli_promo_bundle_qty", 2)}
            <label>
              {t("cli_promo_bundle_price")}
              <input inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} />
            </label>
          </>
        )}
        <p className="hint cli-wide">{t("cli_promo_rules")}</p>

        <h3>{t("cli_promo_targets")}</h3>
        <div className="cli-wide cli-target-pick">
          <div className="segmented" role="tablist">
            {TARGETS.map((k) => (
              <button type="button" key={k} className={targetKind === k ? "active" : ""} onClick={() => setTargetKind(k)}>
                {t(`cli_target_${k}` as Key)}
              </button>
            ))}
          </div>
          {targetKind === "product" && <ProductPick onPick={(x) => addTarget({ kind: "product", target_id: x.id!, name: x.name })} />}
          {targetKind === "template" && <TemplatePick onPick={(x) => addTarget({ kind: "template", target_id: x.id, name: x.name })} />}
          {targetKind === "category" && (
            <select value="" onChange={(e) => {
              const c = categories.find((x) => x.id === Number(e.target.value));
              if (c) addTarget({ kind: "category", target_id: c.id, name: c.name });
            }}>
              <option value="">{t("cli_target_choose")}</option>
              {categories.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          )}
          {targetKind === "brand" && (
            <select value="" onChange={(e) => {
              const b = brands.find((x) => x.id === Number(e.target.value));
              if (b) addTarget({ kind: "brand", target_id: b.id, name: b.name });
            }}>
              <option value="">{t("cli_target_choose")}</option>
              {brands.map((b) => (
                <option key={b.id} value={b.id}>
                  {b.name}
                </option>
              ))}
            </select>
          )}
        </div>
        <div className="cli-wide cli-chips">
          {p.targets.length === 0 && <span className="muted">{t("cli_promo_no_target")}</span>}
          {p.targets.map((x) => (
            <span key={`${x.kind}-${x.target_id}`} className="badge">
              {t(`cli_target_${x.kind}` as Key)} · {x.name ?? `#${x.target_id}`}
              <button type="button" className="icon-btn small" aria-label={t("cli_remove")} onClick={() => set({ targets: p.targets.filter((y) => y !== x) })}>
                ✕
              </button>
            </span>
          ))}
        </div>

        <h3>{t("cli_promo_when")}</h3>
        <label>
          {t("cli_from")}
          <input type="date" value={p.date_from ?? ""} onChange={(e) => set({ date_from: e.target.value || null })} />
        </label>
        <label>
          {t("cli_to")}
          <input type="date" value={p.date_to ?? ""} min={p.date_from ?? undefined} onChange={(e) => set({ date_to: e.target.value || null })} />
        </label>
        <div className="cli-wide cli-field">
          <span>{t("cli_promo_days")}</span>
          <div className="cli-days">
            {DAYS.map((d) => (
              <button type="button" key={d} className={!p.days || p.days.includes(d) ? "active" : ""} aria-pressed={!p.days || p.days.includes(d)}
                onClick={() => toggleDay(d)}>
                {t(dayKey(d))}
              </button>
            ))}
          </div>
        </div>
        <label>
          {t("cli_promo_time_from")}
          <input type="time" value={p.time_from ?? ""} onChange={(e) => set({ time_from: e.target.value || null })} />
        </label>
        <label>
          {t("cli_promo_time_to")}
          <input type="time" value={p.time_to ?? ""} onChange={(e) => set({ time_to: e.target.value || null })} />
        </label>
        {me.stores.length > 1 && (
          <div className="cli-wide cli-field">
            <span>{t("cli_promo_stores")}</span>
            <div className="cli-chips">
              {me.stores.map((s) => (
                <label key={s.id} className="cli-check">
                  <input type="checkbox" checked={p.store_ids.includes(s.id)} onChange={() => toggleStore(s.id)} />
                  {s.name}
                </label>
              ))}
            </div>
            <span className="hint">{t("cli_promo_stores_hint")}</span>
          </div>
        )}
        <label className="cli-check cli-wide">
          <input type="checkbox" checked={p.active} onChange={(e) => set({ active: e.target.checked })} />
          {t("cli_promo_active")}
        </label>
        {editable && (
          <div className="form-actions">
            <button className="primary" type="submit" disabled={!p.name.trim() || !p.targets.length}>
              {t("save")}
            </button>
            <button type="button" className="ghost" onClick={onClose}>
              {t("cancel")}
            </button>
          </div>
        )}
      </fieldset>
    </form>
  );
}

// A whole article: every variant (sizes, colours…) gets the promotion.
function TemplatePick({ onPick }: { onPick: (t: TemplateRow) => void }) {
  const { t } = useT();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<TemplateRow[]>([]);
  useEffect(() => {
    if (!query.trim()) return setFound([]);
    const id = setTimeout(
      () => catalogApi.search({ query, category_id: null, brand_id: null, archived: false }).then(setFound, () => setFound([])),
      150,
    );
    return () => clearTimeout(id);
  }, [query]);
  return (
    <div className="search-box cli-grow">
      <input placeholder={t("cli_target_template_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
      {found.length > 0 && (
        <ul className="results">
          {found.slice(0, 20).map((x) => (
            <li key={x.id} onClick={() => (onPick(x), setQuery(""))}>
              <span>{x.name}</span>
              <span className="muted">{t("cli_target_variants", { n: x.variants })}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function ProductPick({ onPick }: { onPick: (p: Product) => void }) {
  const { t } = useT();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Product[]>([]);
  useEffect(() => {
    if (!query.trim()) return setFound([]);
    const id = setTimeout(() => api.searchProducts(query).then(setFound, () => setFound([])), 150);
    return () => clearTimeout(id);
  }, [query]);
  return (
    <div className="search-box cli-grow">
      <input placeholder={t("cli_target_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
      {found.length > 0 && (
        <ul className="results">
          {found.slice(0, 20).map((p) => (
            <li key={p.id} onClick={() => (onPick(p), setQuery(""))}>
              <span>{p.name}</span>
              <span className="muted">{p.barcode}</span>
              <strong>{money(p.sale_price)}</strong>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
