import { FormEvent, Fragment, useEffect, useMemo, useState } from "react";
import {
  CountEntry, Inventory, InventoryHead, InventoryInput, InventoryLine, InventoryScope, Named, NotCounted, RotatingBy, stockApi,
  Zones,
} from "../../api/stock";
import { useAuth } from "../../auth";
import { money, toCentimes, useT } from "../../i18n";
import { company, printPaper } from "../purchases/print";
import { dateText } from "../purchases/common";
import { deviceName, label, Picked, ProductSearch, qty, StateBadge, toQty } from "./common";
import { exportCsv, ReportPaper, scopeText, SheetsPaper } from "./inventoryPrint";

const SCOPES: InventoryScope[] = ["full", "categories", "brands", "zones", "products", "rotating"];
const ROTATING: RotatingBy[] = ["oldest", "value", "negative"];

export default function Inventories() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [list, setList] = useState<InventoryHead[]>([]);
  const [creating, setCreating] = useState(false);
  const [openId, setOpenId] = useState<number | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    if (openId === null) stockApi.inventories().then(setList, (x) => setError(err(x)));
  }, [openId]);

  if (openId !== null) return <InventoryView id={openId} onBack={() => setOpenId(null)} />;

  return (
    <>
      <div className="toolbar">
        {allowed("stock.inventory") && !creating && (
          <button className="primary" onClick={() => setCreating(true)}>{t("stk_new_inventory")}</button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {creating && <CreateForm onCancel={() => setCreating(false)} onCreated={(id) => (setCreating(false), setOpenId(id))} />}
      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>#</th>
                <th>{t("name")}</th>
                <th>{t("stk_scope")}</th>
                <th>{t("stk_date")}</th>
                <th className="num">{t("stk_counted")}</th>
                <th className="num">{t("stk_net_gap")}</th>
                <th>{t("stk_status")}</th>
                <th>{t("stk_user")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((i) => (
                <tr key={i.id} className="clickable" onClick={() => setOpenId(i.id)}>
                  <td>{i.id}</td>
                  <td>
                    {i.name}
                    {i.blind ? <span className="badge">{t("stk_blind_on")}</span> : null}
                  </td>
                  <td className="muted">{scopeText(t, lang, i)}</td>
                  <td className="muted nowrap">{dateText(lang, i.validated ?? i.started ?? i.created, true)}</td>
                  <td className="num">
                    {t("stk_progress", { counted: i.counted, lines: i.lines })}
                    {i.to_recount > 0 && <span className="badge warn">{i.to_recount} {t("stk_f_recount")}</span>}
                  </td>
                  <td className={`num ${(i.net_value ?? 0) < 0 ? "neg" : ""}`}>{i.net_value != null ? money(i.net_value) : ""}</td>
                  <td><StateBadge state={i.state} /></td>
                  <td className="muted">{i.validated_by_name ?? i.user_name}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function CreateForm({ onCancel, onCreated }: { onCancel: () => void; onCreated: (id: number) => void }) {
  const { t, err, lang } = useT();
  const [input, setInput] = useState<InventoryInput>({
    name: "", scope: "full", ids: [], zones: [], blind: true, rotating_n: 30, rotating_by: "oldest",
  });
  const [categories, setCategories] = useState<(Named & { parent_id?: number | null })[]>([]);
  const [brands, setBrands] = useState<Named[]>([]);
  const [zones, setZones] = useState<Zones>({ aisles: [], shelves: [] });
  const [picked, setPicked] = useState<Picked[]>([]);
  const [preview, setPreview] = useState<{ product_id: number; name: string; name_ar: string | null; last_counted: string | null }[] | null>(null);
  const [error, setError] = useState("");
  const set = (p: Partial<InventoryInput>) => setInput({ ...input, ...p });

  useEffect(() => {
    stockApi.categories().then(setCategories, () => {});
    stockApi.brands().then(setBrands, () => {});
    stockApi.zones().then(setZones, () => {});
  }, []);

  const toggle = (id: number) => set({ ids: input.ids.includes(id) ? input.ids.filter((x) => x !== id) : [...input.ids, id] });
  const toggleZone = (z: string) => set({ zones: input.zones.includes(z) ? input.zones.filter((x) => x !== z) : [...input.zones, z] });
  const catPath = (c: Named & { parent_id?: number | null }) => {
    const parent = categories.find((p) => p.id === c.parent_id);
    return parent ? `${label(lang, parent)} › ${label(lang, c)}` : label(lang, c);
  };

  async function submit(e: FormEvent) {
    e.preventDefault();
    const ids = input.scope === "products" ? picked.map((p) => p.product_id) : input.ids;
    const needs = { categories: ids.length, brands: ids.length, products: ids.length, zones: input.zones.length } as Record<string, number>;
    if (needs[input.scope] === 0) return setError(t("stk_pick_some"));
    try {
      onCreated(await stockApi.createInventory({ ...input, ids }));
    } catch (x) {
      setError(err(x));
    }
  }

  return (
    <form className="card inv-create" onSubmit={submit}>
      <div className="form">
        <label>
          {t("stk_inventory_name")}
          <input value={input.name} onChange={(e) => set({ name: e.target.value })} autoFocus />
        </label>
      </div>
      <div className="inv-field">
        <span className="field-title">{t("stk_scope")}</span>
        <div className="chips" role="radiogroup">
          {SCOPES.map((s) => (
            <button key={s} type="button" role="radio" aria-checked={input.scope === s}
              className={input.scope === s ? "chip on" : "chip"} onClick={() => (setPreview(null), set({ scope: s, ids: [] }))}>
              {t(`stk_scope_${s}`)}
            </button>
          ))}
        </div>
      </div>

      {input.scope === "categories" && (
        <div className="pick-list">
          {categories.map((c) => (
            <label key={c.id} className="check">
              <input type="checkbox" checked={input.ids.includes(c.id)} onChange={() => toggle(c.id)} />
              {catPath(c)}
            </label>
          ))}
        </div>
      )}
      {input.scope === "brands" && (
        <div className="pick-list">
          {brands.map((b) => (
            <label key={b.id} className="check">
              <input type="checkbox" checked={input.ids.includes(b.id)} onChange={() => toggle(b.id)} />
              {label(lang, b)}
            </label>
          ))}
        </div>
      )}
      {input.scope === "zones" && (
        zones.aisles.length === 0 ? (
          <p className="hint">{t("stk_shelf_hint")}</p>
        ) : (
          <div className="pick-list zones">
            {zones.aisles.map((a) => (
              <div key={a.zone} className="zone-row">
                <label className="check strong">
                  <input type="checkbox" checked={input.zones.includes(a.zone)} onChange={() => toggleZone(a.zone)} />
                  {a.zone} <span className="muted">({a.products})</span>
                </label>
                {zones.shelves.filter((s) => s.shelf !== a.zone && s.shelf.startsWith(a.zone + "-")).map((s) => (
                  <label key={s.shelf} className="check">
                    <input type="checkbox" disabled={input.zones.includes(a.zone)}
                      checked={input.zones.includes(s.shelf) || input.zones.includes(a.zone)} onChange={() => toggleZone(s.shelf)} />
                    {s.shelf} <span className="muted">({s.products})</span>
                  </label>
                ))}
              </div>
            ))}
          </div>
        )
      )}
      {input.scope === "products" && (
        <div className="inv-field">
          <ProductSearch hideQty placeholder={t("stk_add_product")}
            onPick={(p) => !picked.some((x) => x.product_id === p.product_id) && setPicked([...picked, p])} />
          <div className="chips">
            {picked.map((p) => (
              <button key={p.product_id} type="button" className="chip on" title={t("stk_remove")}
                onClick={() => setPicked(picked.filter((x) => x.product_id !== p.product_id))}>
                {label(lang, p)} ✕
              </button>
            ))}
          </div>
        </div>
      )}
      {input.scope === "rotating" && (
        <>
          <p className="hint">{t("stk_rotating_hint")}</p>
          <div className="form">
            <label>
              {t("stk_rotating_n")}
              <input type="number" min={1} max={2000} value={input.rotating_n ?? ""}
                onChange={(e) => (setPreview(null), set({ rotating_n: Number(e.target.value) || null }))} />
            </label>
            <label>
              {t("stk_rotating_by")}
              <select value={input.rotating_by ?? "oldest"} onChange={(e) => (setPreview(null), set({ rotating_by: e.target.value as RotatingBy }))}>
                {ROTATING.map((r) => <option key={r} value={r}>{t(`stk_rotating_${r}`)}</option>)}
              </select>
            </label>
            <div className="form-actions">
              <button type="button" onClick={() => stockApi.rotatingPreview(input.rotating_n ?? 30, input.rotating_by ?? "oldest")
                .then(setPreview, (x) => setError(err(x)))}>{t("stk_preview")}</button>
            </div>
          </div>
          {preview && (
            <ol className="pick-list preview">
              {preview.map((p) => (
                <li key={p.product_id}>
                  {label(lang, p)} <span className="muted">· {p.last_counted ? dateText(lang, p.last_counted) : t("stk_never_counted")}</span>
                </li>
              ))}
            </ol>
          )}
        </>
      )}

      <label className="check blind">
        <input type="checkbox" checked={input.blind} onChange={(e) => set({ blind: e.target.checked })} />
        <span>
          <strong>{t("stk_blind")}</strong>
          <span className="hint">{t("stk_blind_hint")}</span>
        </span>
      </label>
      {error && <p className="msg error">{error}</p>}
      <div className="form-actions">
        <button type="submit" className="primary">{t("stk_create")}</button>
        <button type="button" className="ghost" onClick={onCancel}>{t("cancel")}</button>
      </div>
    </form>
  );
}

type Filter = "all" | "gaps" | "not_counted" | "recount";
type Sort = "shelf" | "name" | "gap";
const lineKey = (l: { product_id: number; lot_id: number }) => `${l.product_id}-${l.lot_id}`;

function InventoryView({ id, onBack }: { id: number; onBack: () => void }) {
  const { t, err, lang } = useT();
  const { allowed, can, me } = useAuth();
  const [inv, setInv] = useState<Inventory | null>(null);
  const [text, setText] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("shelf");
  const [zone, setZone] = useState("");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [open, setOpen] = useState<string | null>(null);
  const [entries, setEntries] = useState<CountEntry[]>([]);
  const [validating, setValidating] = useState(false);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const draft = inv?.state === "draft";
  const mayCount = draft && allowed("stock.count");
  // Typing totals and asking recounts: the manager; validating: also a storekeeper with a manager's PIN.
  const manager = draft && can("stock.inventory_validate");
  const mayValidate = draft && allowed("stock.inventory_validate");
  const see = !!inv?.see_expected;

  const load = () => stockApi.inventory(id).then(setInv, (x) => setError(err(x)));
  useEffect(() => {
    load();
  }, [id]);

  async function run(action: () => Promise<unknown>, done?: string) {
    try {
      setMsg("");
      await action();
      setError("");
      if (done) setMsg(done);
      await load();
    } catch (x) {
      setError(err(x));
    }
  }

  const zones = useMemo(() => [...new Set((inv?.lines ?? []).map((l) => l.shelf ?? ""))].sort(), [inv]);
  const lines = useMemo(() => {
    if (!inv) return [];
    const f = text.trim().toLowerCase();
    const out = inv.lines.filter(
      (l) =>
        (!f || l.name.toLowerCase().includes(f) || (l.name_ar ?? "").includes(f) || (l.barcode ?? "") === f) &&
        (!zone || (l.shelf ?? "") === zone) &&
        (filter === "all" ||
          (filter === "gaps" && (l.gap ?? 0) !== 0) ||
          (filter === "not_counted" && l.counted === null) ||
          (filter === "recount" && l.recount === 1 && l.counted === null)),
    );
    if (sort === "name") out.sort((a, b) => label(lang, a).localeCompare(label(lang, b)));
    if (sort === "gap") out.sort((a, b) => (a.gap_value ?? 0) - (b.gap_value ?? 0));
    return out;
  }, [inv, text, zone, filter, sort, lang]);

  if (!inv) return error ? <p className="msg error">{error}</p> : null;

  const notCounted = inv.lines.filter((l) => l.counted === null).length;
  const toRecount = inv.lines.filter((l) => l.recount === 1 && l.counted === null).length;
  const pct = inv.lines.length ? Math.round((inv.counted / inv.lines.length) * 100) : 0;
  const pick = (l: InventoryLine) => {
    const k = lineKey(l);
    const next = new Set(selected);
    if (next.has(k)) next.delete(k);
    else next.add(k);
    setSelected(next);
  };
  const recount = (rows: InventoryLine[]) =>
    run(async () => {
      const n = await stockApi.recount(id, rows.map((l) => ({ product_id: l.product_id, lot_id: l.lot_id })));
      setSelected(new Set());
      setMsg(t("stk_recount_asked", { n }));
    });
  const toggleOpen = async (l: InventoryLine) => {
    const k = lineKey(l);
    if (open === k) return setOpen(null);
    setEntries(await stockApi.entries(id, l.product_id, l.lot_id).catch(() => []));
    setOpen(k);
  };
  const columns = 5 + (see ? 4 : 0) + (manager ? 1 : 0);

  return (
    <>
      <div className="toolbar">
        <button className="ghost" onClick={onBack}>{t("back")}</button>
        <div className="head">
          <h2>{inv.name}</h2>
          <StateBadge state={inv.state} />
          {inv.blind ? <span className="badge">{t("stk_blind_on")}</span> : null}
          <span className="muted">{scopeText(t, lang, inv)}</span>
        </div>
      </div>
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}

      <div className="inv-stats">
        <div className="card stat">
          <span className="muted">{t("stk_lines_counted")}</span>
          <strong>{inv.counted} / {inv.lines.length}</strong>
          <span className="bar" aria-hidden><span style={{ inlineSize: `${pct}%` }} /></span>
          <span className="muted small">
            {dateText(lang, inv.started, true) || dateText(lang, inv.created, true)}
            {inv.validated ? ` → ${dateText(lang, inv.validated, true)}` : ""}
          </span>
        </div>
        {inv.totals && (
          <>
            <div className="card stat">
              <span className="muted">{t("stk_losses")}</span>
              <strong className="neg">{money(inv.totals.losses)}</strong>
              <span className="muted small">{t("stk_at_sale", { v: money(inv.totals.losses_sale) })}</span>
            </div>
            <div className="card stat">
              <span className="muted">{t("stk_gains")}</span>
              <strong className="pos">{money(inv.totals.gains)}</strong>
              <span className="muted small">{t("stk_at_sale", { v: money(inv.totals.gains_sale) })}</span>
            </div>
            <div className="card stat">
              <span className="muted">{t("stk_net_gap")} · {t("stk_at_cost")}</span>
              <strong className={inv.totals.net < 0 ? "neg" : "pos"}>{money(inv.totals.net)}</strong>
              <span className="muted small">{t("stk_at_sale", { v: money(inv.totals.net_sale) })}</span>
            </div>
          </>
        )}
      </div>
      {inv.people.length > 0 && (
        <p className="inv-people">
          <span className="muted">{t("stk_people")} :</span>
          {inv.people.map((p) => (
            <span key={p.name ?? "-"}>
              <strong>{p.name ?? "—"}</strong>{" "}
              <span className="muted">· {t("stk_entries_n", { n: p.entries })}{p.devices ? ` · ${p.devices}` : ""}</span>
            </span>
          ))}
        </p>
      )}
      <p className="msg info inv-help">{see ? t("stk_expected_help") : t("stk_blind_hidden")}</p>

      <div className="toolbar">
        {mayCount && (
          <ProductSearch hideQty placeholder={t("stk_scan_count_hint")}
            onScan={(code) =>
              run(async () => {
                const s = await stockApi.inventoryScan(id, code, deviceName(), zone || null);
                setMsg(t("stk_scanned", { qty: qty(s.qty), name: label(lang, s) }));
              })
            }
            onPick={(p) => run(() => stockApi.count(id, { product_id: p.product_id, qty: 1, mode: "add", device: deviceName(), zone: zone || null }))}
          />
        )}
        <input placeholder={t("stk_filter")} value={text} onChange={(e) => setText(e.target.value)} />
        <div className="segmented" role="tablist">
          {(["all", "gaps", "not_counted", "recount"] as Filter[])
            .filter((f) => see || f !== "gaps")
            .map((f) => (
              <button key={f} className={filter === f ? "active" : ""} onClick={() => setFilter(f)}>
                {t(f === "all" ? "stk_all" : `stk_f_${f}`)}
                {f === "not_counted" && notCounted > 0 ? ` (${notCounted})` : ""}
                {f === "recount" && toRecount > 0 ? ` (${toRecount})` : ""}
              </button>
            ))}
        </div>
        {zones.length > 1 && (
          <select value={zone} onChange={(e) => setZone(e.target.value)} aria-label={t("stk_zone")}>
            <option value="">{t("stk_all_zones")}</option>
            {zones.map((z) => <option key={z} value={z}>{z || t("stk_no_zone")}</option>)}
          </select>
        )}
        <select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label={t("stk_sort_shelf")}>
          <option value="shelf">{t("stk_sort_shelf")}</option>
          <option value="name">{t("stk_sort_name")}</option>
          {see && <option value="gap">{t("stk_sort_gap")}</option>}
        </select>
      </div>

      <div className="table-wrap">
        <table className="table inv-table">
          <thead>
            <tr>
              {manager && <th aria-label={t("stk_recount")} />}
              <th>{t("product")}</th>
              <th>{t("stk_zone")}</th>
              {see && <th className="num">{t("stk_expected")}</th>}
              <th className="num">{t("stk_counted")}</th>
              {see && <th className="num">{t("stk_gap")}</th>}
              {see && <th className="num">{t("stk_gap_cost")}</th>}
              {see && <th className="num">{t("stk_gap_sale")}</th>}
              <th>{t("stk_user")}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {lines.map((l) => {
              const k = lineKey(l);
              const gap = l.gap ?? 0;
              return (
                <Fragment key={k}>
                  <tr className={l.recount && l.counted === null ? "recount" : ""}>
                    {manager && (
                      <td>
                        <input type="checkbox" disabled={l.counted === null} checked={selected.has(k)} onChange={() => pick(l)}
                          aria-label={t("stk_recount")} />
                      </td>
                    )}
                    <td>
                      <div>{label(lang, l)}</div>
                      <div className="muted small">
                        {[l.barcode, l.lot_code ? `${t("stk_lot")} ${l.lot_code}` : l.by_lot ? t("stk_lot_none") : "",
                          l.expiry ? dateText(lang, l.expiry) : ""].filter(Boolean).join(" · ")}
                        {l.recount ? <span className="badge warn">{t("stk_round", { n: l.round })}</span> : null}
                      </div>
                    </td>
                    <td className="muted">{l.shelf}</td>
                    {see && (
                      <td className="num">
                        {qty(l.expected)}
                        {(l.moved ?? 0) !== 0 && <div className="muted small">{t("stk_moved", { qty: qty(l.moved) })}</div>}
                      </td>
                    )}
                    <td className="num">
                      {manager && !l.track_serials ? (
                        <input
                          key={`${k}-${l.counted}`}
                          className="num"
                          inputMode="decimal"
                          defaultValue={l.counted ?? ""}
                          aria-label={t("stk_counted")}
                          onBlur={(e) => {
                            const v = toQty(e.target.value.trim());
                            if (e.target.value.trim() !== "" && Number.isFinite(v) && v !== l.counted)
                              run(() => stockApi.count(id, { product_id: l.product_id, lot_id: l.lot_id, qty: v, mode: "set", device: deviceName() }));
                          }}
                          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                        />
                      ) : (
                        <span title={l.track_serials ? t("err_scan_the_serial") : undefined}>{qty(l.counted)}</span>
                      )}
                    </td>
                    {see && <td className={`num ${gap < 0 ? "neg" : gap > 0 ? "pos" : ""}`}>{l.gap != null && gap > 0 ? `\u2066+${gap.toLocaleString("fr-FR", { maximumFractionDigits: 3 })}\u2069` : qty(l.gap)}</td>}
                    {see && <td className="num">{l.gap_value != null ? money(l.gap_value) : ""}</td>}
                    {see && <td className="num muted">{l.gap_sale != null ? money(l.gap_sale) : ""}</td>}
                    <td className="muted small">{l.counted_by}</td>
                    <td className="actions">
                      {l.entries > 0 || l.round > 1 ? (
                        <button className="ghost small" aria-expanded={open === k} onClick={() => toggleOpen(l)}>{t("stk_details")}</button>
                      ) : null}
                    </td>
                  </tr>
                  {open === k && (
                    <tr className="sub">
                      <td colSpan={columns}>
                        <ul className="entries">
                          {entries.map((e) => (
                            <li key={e.id} className={e.undone ? "undone" : ""}>
                              <span className="nowrap">{dateText(lang, e.date, true)}</span>
                              <strong>{`\u2066${e.mode === "set" ? "" : "+"}${e.qty.toLocaleString("fr-FR", { maximumFractionDigits: 3 })}\u2069`}</strong>
                              {e.mode === "set" && <span className="muted">{t("stk_entry_set")}</span>}
                              <span>{e.user_name ?? "—"}</span>
                              <span className="muted">{[e.device, e.zone, t("stk_round", { n: e.round ?? 1 })].filter(Boolean).join(" · ")}</span>
                              {e.undone ? <span className="badge">{t("stk_undone")}</span> : null}
                            </li>
                          ))}
                        </ul>
                      </td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
          </tbody>
          {inv.totals && (
            <tfoot>
              <tr>
                <td colSpan={(manager ? 1 : 0) + 5}>{t("stk_net_gap")}</td>
                <td className="num">{money(inv.totals.net)}</td>
                <td className="num">{money(inv.totals.net_sale)}</td>
                <td colSpan={2} />
              </tr>
            </tfoot>
          )}
        </table>
      </div>

      <div className="toolbar no-print">
        <select value="" aria-label={t("stk_print_sheets")}
          onChange={async (e) => {
            const z = e.target.value === "*" ? "" : e.target.value;
            printPaper(lang, <SheetsPaper inv={inv} c={await company()} zone={z} />);
          }}>
          <option value="">{t("stk_print_sheets")}…</option>
          <option value="*">{t("stk_all_zones")}</option>
          {zones.filter(Boolean).map((z) => <option key={z} value={z}>{z}</option>)}
        </select>
        {see && <button onClick={async () => printPaper(lang, <ReportPaper inv={inv} c={await company()} />)}>{t("stk_print_report")}</button>}
        <button onClick={() => exportCsv(t, lang, inv)}>{t("stk_export")}</button>
        {manager && selected.size > 0 && (
          <button onClick={() => recount(inv.lines.filter((l) => selected.has(lineKey(l))))}>{t("stk_recount_selected", { n: selected.size })}</button>
        )}
        {manager && see && (
          <button onClick={() => {
            const v = window.prompt(t("stk_recount_big_q"), "1000");
            if (v === null) return;
            const limit = toCentimes(v);
            const rows = inv.lines.filter((l) => l.counted !== null && Math.abs(l.gap_value ?? 0) >= limit && (l.gap ?? 0) !== 0);
            if (rows.length) recount(rows);
            else setMsg(t("stk_recount_asked", { n: 0 }));
          }}>{t("stk_recount_big")}</button>
        )}
        <span className="spacer" />
        {mayValidate && (
          <button className="primary" onClick={() => setValidating(true)}>{t("stk_validate")}</button>
        )}
        {draft && allowed("stock.inventory") && (
          <button className="ghost" onClick={() => window.confirm(t("stk_confirm_cancel")) && run(() => stockApi.cancelInventory(id))}>
            {t("stk_cancel_doc")}
          </button>
        )}
      </div>
      {validating && (
        <ValidateDialog inv={inv} notCounted={notCounted} onClose={() => setValidating(false)}
          onDone={() => (setValidating(false), load(), setMsg(t("stk_saved")))} />
      )}
      {me.store_id === null && <p className="msg warn">{t("err_no_store")}</p>}
    </>
  );
}

function ValidateDialog({ inv, notCounted, onClose, onDone }: { inv: Inventory; notCounted: number; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const [policy, setPolicy] = useState<NotCounted>("keep");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const zeroValue = inv.lines.filter((l) => l.counted === null).reduce((s, l) => s - Math.round(Math.max(l.expected ?? 0, 0) * l.cost_price), 0);

  async function go() {
    setBusy(true);
    try {
      await stockApi.validateInventory(inv.id, policy);
      onDone();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal modal-form inv-validate" role="dialog" aria-modal="true" onClick={(e) => e.stopPropagation()}>
        <h2>{t("stk_validate_title")}</h2>
        {inv.totals && (
          <div className="sum-lines">
            <div><span>{t("stk_losses")}</span><strong className="neg">{money(inv.totals.losses)}</strong></div>
            <div><span>{t("stk_gains")}</span><strong className="pos">{money(inv.totals.gains)}</strong></div>
            <div className="big"><span>{t("stk_net_gap")}</span><strong>{money(inv.totals.net)}</strong></div>
          </div>
        )}
        {notCounted > 0 && (
          <fieldset className="choice">
            <legend>{t("stk_not_counted_q", { n: notCounted })}</legend>
            <label className="check">
              <input type="radio" name="nc" checked={policy === "keep"} onChange={() => setPolicy("keep")} />
              <span><strong>{t("stk_keep")}</strong><span className="hint">{t("stk_keep_hint")}</span></span>
            </label>
            <label className="check">
              <input type="radio" name="nc" checked={policy === "zero"} onChange={() => setPolicy("zero")} />
              <span>
                <strong>{t("stk_zero")}</strong>
                <span className="hint">{t("stk_zero_hint")} {inv.see_expected ? `(${money(zeroValue)})` : ""}</span>
              </span>
            </label>
          </fieldset>
        )}
        <p className="hint">{t("stk_validate_summary")}</p>
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button className="primary" disabled={busy} onClick={go}>{t("stk_validate_go")}</button>
        </div>
      </div>
    </div>
  );
}
