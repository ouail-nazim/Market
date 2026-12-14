import { useEffect, useMemo, useState } from "react";
import { MoveRow, stockApi } from "../../api/stock";
import { ProductSheet, sheetApi, unitPrice } from "../../api/sheet";
import { useAuth } from "../../auth";
import { Key, money } from "../../i18n";
import Icon from "../../components/Icon";
import { ColumnChart, Point } from "../reports/charts";
import { compact, Kpi } from "../reports/common";
import "../reports/reports.css";
import { qty, useLabels } from "../stock/common";
import Serials from "../stock/Serials";
import { inLang, twoNames, useCatT } from "./common";
import { GridView } from "./VariantGrid";

type Tab = "overview" | "sales" | "purchases" | "prices" | "moves" | "serials";

const pct = (v: number) => `${v.toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %`;
const day = (d: string | null | undefined) => (d ? d.slice(0, 10).split("-").reverse().join("/") : "—");
// Margin on the price without VAT.
const marginPct = (ht: number, cost: number) => (ht > 0 ? ((ht - cost) / ht) * 100 : null);

export default function ArticleSheet({ id, onEdit, onClose }: { id: number; onEdit: () => void; onClose: () => void }) {
  const { t, catErr, lang } = useCatT();
  const { allowed, me } = useAuth();
  const labels = useLabels();
  const [tab, setTab] = useState<Tab>("overview");
  const [variant, setVariant] = useState<number | null>(null);
  const [allStores, setAllStores] = useState(me.store_id === null);
  const [data, setData] = useState<ProductSheet | null>(null);
  const [moves, setMoves] = useState<MoveRow[] | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    sheetApi.sheet(id, variant, allStores).then(setData, (x) => setError(catErr(x)));
  }, [id, variant, allStores]);

  const moveProduct = variant ?? (data?.variants.length === 1 ? data.variants[0].id : null);
  useEffect(() => {
    if (tab !== "moves" || moveProduct === null) return setMoves(null);
    stockApi.history(moveProduct, allStores ? null : me.store_id).then(setMoves, (x) => setError(catErr(x)));
  }, [tab, moveProduct, allStores]);

  const months: Point[] = useMemo(() => {
    if (!data?.sales) return [];
    const byKey = new Map(data.sales.months.map((m) => [m.month, m]));
    const now = new Date();
    return Array.from({ length: 12 }, (_, i) => {
      const d = new Date(now.getFullYear(), now.getMonth() - 11 + i, 1);
      const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
      const m = byKey.get(key);
      const name = d.toLocaleDateString(lang === "ar" ? "ar-DZ" : "fr-FR", { month: "short" });
      const mp = m ? marginPct(m.ht, m.cost) : null;
      return {
        key,
        label: name,
        title: d.toLocaleDateString(lang === "ar" ? "ar-DZ" : "fr-FR", { month: "long", year: "numeric" }),
        value: m?.net ?? 0,
        note: m ? `${qty(m.qty)} ${t("sh_sold")}${mp !== null ? ` · ${t("sh_margin")} ${pct(mp)}` : ""}` : undefined,
      };
    });
  }, [data, lang]);

  if (!data) return error ? <p className="msg error">{error}</p> : <p className="empty">{t("till_loading")}</p>;

  const tpl = data.template;
  const shown = variant === null ? data.variants : data.variants.filter((v) => v.id === variant);
  const one = shown.length === 1 ? shown[0] : null;
  const unit = tpl.uom === "kg" ? "kg" : tpl.uom === "l" ? "L" : "";
  const blind = data.stores.some((s) => s.blind && (allStores || s.id === me.store_id));
  const stock = allStores ? data.stores.reduce((s, x) => s + (x.qty ?? 0), 0) : (data.stores.find((s) => s.id === me.store_id)?.qty ?? 0);
  const s30 = data.sales?.d30;
  const s90 = data.sales?.d90;
  const perDay = s90 ? s90.qty / 90 : 0;
  const coverage = perDay > 0 && !blind ? Math.round(stock / perDay) : null;
  const lastBuy = data.purchases?.[0];
  const priceHt = one ? Math.round((one.sale_price * 100) / (100 + tpl.tva_rate)) : 0;
  const curMargin = one ? marginPct(priceHt, one.cost_price) : null;
  const up = one ? unitPrice(one.sale_price, one.net_qty, one.net_uom) : null;
  const tabs: Tab[] = ["overview", ...(data.sales ? (["sales"] as Tab[]) : []), ...(data.purchases ? (["purchases"] as Tab[]) : []), "prices", ...(tpl.service ? [] : (["moves"] as Tab[])),
    ...(tpl.track_serials && allowed("stock.view") ? (["serials"] as Tab[]) : [])];

  return (
    <div className="page article-sheet">
      <div className="toolbar">
        <button type="button" className="ghost" onClick={onClose}>
          {t("back")}
        </button>
        <span className="sh-avatar">{tpl.image ? <img src={tpl.image} alt="" /> : <Icon name="image" size={22} />}</span>
        <div className="sh-title">
          <strong>{twoNames(lang, tpl).main}</strong>
          <span className="muted small">
            {[twoNames(lang, tpl).other, inLang(lang, tpl.category, tpl.category_ar), inLang(lang, tpl.brand, tpl.brand_ar), inLang(lang, tpl.season, tpl.season_ar)].filter(Boolean).join(" · ")}
          </span>
        </div>
        {!tpl.active && <span className="badge off">{t("cat_archived")}</span>}
        {!!tpl.by_weight && <span className="badge ok">{t("cat_by_weight_badge")}</span>}
        {!!tpl.service && <span className="badge ok">{t("cat_service_badge")}</span>}
        {data.label_queued && <span className="badge warn">{t("sh_label_queued")}</span>}
        <span className="spacer" />
        {data.variants.length > 1 && (
          <select aria-label={t("sh_variant")} value={variant ?? ""} onChange={(e) => setVariant(e.target.value ? Number(e.target.value) : null)}>
            <option value="">{t("sh_all_variants")}</option>
            {data.variants.map((v) => (
              <option key={v.id} value={v.id}>{inLang(lang, v.name, v.name_ar)}</option>
            ))}
          </select>
        )}
        {data.stores.length > 1 && me.store_id !== null && (
          <div className="segmented">
            <button className={!allStores ? "active" : ""} onClick={() => setAllStores(false)}>{t("sh_this_store")}</button>
            <button className={allStores ? "active" : ""} onClick={() => setAllStores(true)}>{t("sh_all_stores")}</button>
          </div>
        )}
        {allowed("product.edit") && (
          <button className="primary" onClick={onEdit}>
            {t("sh_edit")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}

      <div className="segmented sh-tabs" role="tablist">
        {tabs.map((k) => (
          <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "active" : ""} onClick={() => setTab(k)}>
            {t(k === "serials" ? "ser_tab" : (`sh_tab_${k}` as Key))}
          </button>
        ))}
      </div>

      {tab === "overview" && (
        <>
          <section className="rp-kpis">
            <Kpi
              label={t("sh_price")}
              value={one ? money(one.sale_price) : <small>{money(Math.min(...shown.map((v) => v.sale_price)))} – {money(Math.max(...shown.map((v) => v.sale_price)))}</small>}
              sub={[up && t("sh_per_unit", { p: money(up.value), u: up.per === "kg" ? "kg" : "L" }), tpl.max_price && t("sh_capped", { p: money(tpl.max_price) })].filter(Boolean).join(" · ") || `${t("tva")} ${tpl.tva_rate} %`}
            />
            {data.sales !== null && one && (
              <Kpi label={t("sh_cost")} value={money(one.cost_price)} sub={curMargin !== null ? t("sh_margin_now", { p: pct(curMargin) }) : undefined}
                tone={curMargin !== null && curMargin < 0 ? "danger" : curMargin !== null && curMargin < 8 ? "warn" : undefined} />
            )}
            {!tpl.service && <Kpi
              label={t("stock")}
              value={blind ? t("stk_blind_on") : <>{qty(stock)} <small>{unit}</small></>}
              sub={blind ? t("stk_blind_levels") : coverage !== null ? t("sh_coverage", { n: coverage }) : data.sales ? t("sh_no_recent_sales") : undefined}
              tone={blind ? undefined : stock < 0 ? "danger" : coverage !== null && coverage < 7 ? "warn" : undefined}
            />}
            {s30 && (
              <Kpi label={t("sh_sales_30")} value={money(s30.net)} sub={t("sh_sold_tickets", { q: qty(s30.qty), n: s30.tickets })} />
            )}
            {s30 && (
              <Kpi
                label={t("sh_margin_30")}
                value={money(s30.ht - s30.cost)}
                sub={marginPct(s30.ht, s30.cost) !== null ? pct(marginPct(s30.ht, s30.cost)!) : "—"}
                tone={s30.ht - s30.cost < 0 ? "danger" : undefined}
              />
            )}
            {data.sales && <Kpi label={t("sh_last_sale")} value={day(data.sales.last_sale)} />}
            {data.purchases && (
              <Kpi
                label={t("sh_last_purchase")}
                value={lastBuy ? day(lastBuy.date) : "—"}
                sub={lastBuy ? [lastBuy.supplier, data.variants.length > 1 && !one ? lastBuy.variant : null, money(lastBuy.unit_cost)].filter(Boolean).join(" · ") : undefined}
              />
            )}
          </section>

          {!tpl.service && data.variants.length > 1 && (
            <GridView templateId={id} storeId={allStores ? null : me.store_id} selected={variant} onPick={setVariant} />
          )}

          {data.sales && (
            <section className="card">
              <h3>{t("sh_sales_by_month")}</h3>
              <ColumnChart data={months} format={money} axis={compact} empty={t("sh_no_sales")} />
            </section>
          )}

          <div className="sh-grid">
            {!tpl.service && <section className="card">
              <h3>{t("sh_stock_by_store")}</h3>
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>{t("store")}</th>
                      <th className="num">{t("stock")}</th>
                      <th>{t("sh_shelf")}</th>
                      <th>{t("sh_last_counted")}</th>
                      <th className="num">{t("sh_min")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.stores.map((s) => (
                      <tr key={s.id}>
                        <td>{s.name}</td>
                        <td className={`num ${s.qty !== null && s.qty < 0 ? "neg" : ""}`}>{s.qty === null ? t("stk_blind_on") : <>{qty(s.qty)} {unit}</>}</td>
                        <td>{s.shelf ?? "—"}</td>
                        <td className="muted">{day(s.last_counted)}</td>
                        <td className="num muted">{s.min_qty ? qty(s.min_qty) : "—"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>}

            <section className="card">
              <h3>{t("sh_codes")}</h3>
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>{t("sh_variant")}</th>
                      <th>{t("barcode")}</th>
                      <th className="num">{t("cat_price")}</th>
                      <th className="num">{t("stock")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.variants.map((v) => (
                      <tr key={v.id} className={v.active ? "" : "off"}>
                        <td>
                          {inLang(lang, v.name, v.name_ar)}
                          {v.net_qty && v.net_uom && <span className="muted small"> · {qty(v.net_qty)} {v.net_uom}</span>}
                        </td>
                        <td className="muted mono">{v.barcode ?? (v.scale_code ? `${t("sh_scale")} ${v.scale_code}` : <span className="badge warn">{t("sh_no_code")}</span>)}</td>
                        <td className="num">{money(v.sale_price)}</td>
                        <td className="num">{qty(v.stock_qty)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          </div>

          {data.promotions.length > 0 && (
            <section className="card">
              <h3>{t("sh_promotions")}</h3>
              <ul className="sh-list">
                {data.promotions.map((p) => (
                  <li key={p.id}>
                    <strong>{p.name}</strong>{" "}
                    <span className="muted">{p.date_from || p.date_to ? `${day(p.date_from)} → ${day(p.date_to)}` : t("sh_no_end")}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </>
      )}

      {tab === "sales" && data.sales && (
        <section className="card">
          <h3>{t("sh_sales_by_month")}</h3>
          {data.sales.months.length === 0 ? (
            <p className="empty">{t("sh_no_sales")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("sh_month")}</th>
                    <th className="num">{t("qty")}</th>
                    <th className="num">{t("sh_revenue_ttc")}</th>
                    <th className="num">{t("sh_revenue_ht")}</th>
                    <th className="num">{t("sh_cost_total")}</th>
                    <th className="num">{t("sh_margin")}</th>
                    <th className="num">%</th>
                  </tr>
                </thead>
                <tbody>
                  {[...data.sales.months].reverse().map((m) => {
                    const mp = marginPct(m.ht, m.cost);
                    return (
                      <tr key={m.month}>
                        <td>{m.month.split("-").reverse().join("/")}</td>
                        <td className="num">{qty(m.qty)}</td>
                        <td className="num">{money(m.net)}</td>
                        <td className="num">{money(m.ht)}</td>
                        <td className="num">{money(m.cost)}</td>
                        <td className={`num ${m.ht - m.cost < 0 ? "neg" : ""}`}>{money(m.ht - m.cost)}</td>
                        <td className="num">{mp !== null ? pct(mp) : "—"}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}

      {tab === "purchases" && data.purchases && (
        <>
          <section className="card">
            <h3>{t("sh_suppliers")}</h3>
            {data.suppliers!.length === 0 ? (
              <p className="empty">{t("sh_no_supplier")}</p>
            ) : (
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>{t("sh_supplier")}</th>
                      <th>{t("sh_ref")}</th>
                      <th className="num">{t("sh_last_price")}</th>
                      <th className="num">{t("sh_pack")}</th>
                      <th>{t("sh_last_date")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.suppliers!.map((s) => (
                      <tr key={`${s.id}-${s.variant}`}>
                        <td>
                          {s.name}
                          {!!s.preferred && <span className="badge ok">{t("sh_preferred")}</span>}
                          {data.variants.length > 1 && <div className="muted small">{s.variant}</div>}
                        </td>
                        <td className="muted">{s.ref ?? "—"}</td>
                        <td className="num">{s.last_price !== null ? money(s.last_price) : "—"}</td>
                        <td className="num">{s.pack_qty > 1 ? `× ${qty(s.pack_qty)}` : "—"}</td>
                        <td className="muted">{day(s.last_date)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
          {one && data.purchases.length > 1 && (
            <section className="card">
              <h3>{t("sh_cost_evolution")}</h3>
              <ColumnChart
                data={[...data.purchases].reverse().slice(-24).map((p, i) => ({
                  key: `${p.receipt_id}-${i}`,
                  label: day(p.date).slice(0, 5),
                  title: `${day(p.date)} · ${p.supplier ?? ""}`,
                  value: p.unit_cost,
                  note: `${qty(p.qty)} ${unit}`,
                }))}
                format={money}
                axis={compact}
                empty="—"
                height={180}
              />
            </section>
          )}
          <section className="card">
            <h3>{t("sh_purchases")}</h3>
            {data.purchases.length === 0 ? (
              <p className="empty">{t("sh_no_purchase")}</p>
            ) : (
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>{t("stk_date")}</th>
                      <th>{t("sh_supplier")}</th>
                      <th>{t("sh_invoice")}</th>
                      <th className="num">{t("qty")}</th>
                      <th className="num">{t("sh_free")}</th>
                      <th className="num">{t("sh_invoice_price")}</th>
                      <th className="num">{t("sh_discount")}</th>
                      <th className="num">{t("sh_real_cost")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.purchases.map((p, i) => (
                      <tr key={`${p.receipt_id}-${i}`}>
                        <td className="muted">{day(p.date)}</td>
                        <td>
                          {p.supplier ?? "—"}
                          {data.variants.length > 1 && <div className="muted small">{p.variant}</div>}
                        </td>
                        <td className="muted">{p.invoice_number ?? `#${p.receipt_id}`}</td>
                        <td className="num">{qty(p.qty)}</td>
                        <td className="num">{p.free_qty ? qty(p.free_qty) : ""}</td>
                        <td className="num">{p.price ? money(p.price) : ""}</td>
                        <td className="num">{p.discount ? pct(p.discount) : ""}</td>
                        <td className="num"><strong>{money(p.unit_cost)}</strong></td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </>
      )}

      {tab === "prices" && (
        <section className="card">
          <h3>{t("sh_price_changes")}</h3>
          {data.prices.length === 0 ? (
            <p className="empty">{t("sh_no_price_change")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("stk_date")}</th>
                    {data.variants.length > 1 && <th>{t("sh_variant")}</th>}
                    <th className="num">{t("sh_old_price")}</th>
                    <th className="num">{t("sh_new_price")}</th>
                    <th className="num">{t("sh_change")}</th>
                    <th>{t("sh_source")}</th>
                    <th>{t("stk_user")}</th>
                  </tr>
                </thead>
                <tbody>
                  {data.prices.map((p, i) => {
                    const d = p.old_price > 0 ? ((p.new_price - p.old_price) / p.old_price) * 100 : null;
                    return (
                      <tr key={i}>
                        <td className="muted">{day(p.date)} {p.date.slice(11, 16)}</td>
                        {data.variants.length > 1 && <td>{p.variant}</td>}
                        <td className="num muted">{money(p.old_price)}</td>
                        <td className="num"><strong>{money(p.new_price)}</strong></td>
                        <td className={`num ${p.new_price > p.old_price ? "neg" : "pos"}`}>{d !== null ? `${d > 0 ? "+" : ""}${pct(d)}` : ""}</td>
                        <td>{t(`sh_source_${p.source}` as Key)}</td>
                        <td className="muted">{p.user_name ?? "—"}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}

      {tab === "serials" && (
        <section className="card">
          {moveProduct === null ? <p className="empty">{t("sh_pick_variant_serials")}</p> : <Serials productId={moveProduct} />}
        </section>
      )}

      {tab === "moves" && (
        <section className="card">
          <h3>{t("sh_moves")}</h3>
          {moveProduct === null ? (
            <p className="empty">{t("sh_pick_variant")}</p>
          ) : moves === null ? (
            <p className="empty">{t("till_loading")}</p>
          ) : moves.length === 0 ? (
            <p className="empty">{t("nothing_yet")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("stk_date")}</th>
                    <th>{t("stk_location")}</th>
                    <th>{t("stk_reason")}</th>
                    <th>{t("stk_reference")}</th>
                    <th className="num">{t("qty")}</th>
                    <th className="num">{t("stk_balance")}</th>
                    <th>{t("stk_user")}</th>
                  </tr>
                </thead>
                <tbody>
                  {moves.map((m) => (
                    <tr key={m.id}>
                      <td className="muted">{m.date}</td>
                      <td>{m.location}</td>
                      <td>{labels.reason(m.reason)}</td>
                      <td className="muted">{m.ref}</td>
                      <td className={`num ${m.qty < 0 ? "neg" : "pos"}`}>{qty(m.qty)}</td>
                      <td className={`num ${m.balance !== null && m.balance < 0 ? "neg" : ""}`}>{qty(m.balance)}</td>
                      <td className="muted">{m.user_name}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
