import { FormEvent, Fragment, KeyboardEvent, ReactNode, useEffect, useRef, useState } from "react";
import { ArticleCheck, Attribute, Brand, catalogApi, Category, PackCode, Season, Template, Variant } from "../../api/catalog";
import { RegisterNeed, serialApi } from "../../api/serial";
import { sheetApi } from "../../api/sheet";
import { stockApi } from "../../api/stock";
import { Business } from "../../api/business";
import { useAuth } from "../../auth";
import { useBusiness } from "../../business";
import Icon from "../../components/Icon";
import { money } from "../../i18n";
import { marginRate, priceHt } from "../../margin";
import { dateText } from "../purchases/common";
import { resizeImage } from "../../theme";
import { qty } from "../stock/common";
import { eanBad, inLang, MoneyInput, useCatT } from "./common";
import { GridEditor, isSizeAttribute } from "./VariantGrid";

type Row = Variant & { uid: number };

let nextUid = 1;
const row = (v: Variant): Row => ({ ...v, uid: nextUid++ });
const blankVariant = (value_ids: number[] = [], from?: Variant): Row =>
  row({
    id: null, value_ids, sale_price: 0, cost_price: 0, scale_code: null, active: true, barcodes: [],
    initial_qty: 0, name: "", stock_qty: 0, net_qty: null, net_uom: null, max_price: null,
    ...(from ? copied(from) : {}),
  });
// What a new variant takes from the main form (or the first variant with a price): prices and net content, never codes or stock.
const copied = (v: Variant): Partial<Variant> => ({
  sale_price: v.sale_price, cost_price: v.cost_price, max_price: v.max_price, net_qty: v.net_qty, net_uom: v.net_uom,
});
const modelRow = (rows: Variant[]) => rows.find((r) => r.sale_price > 0) ?? rows[0];
const EMPTY: Template = {
  id: null, name: "", name_ar: null, category_id: null, brand_id: null, tva_rate: 19, uom: "unit",
  by_weight: false, track_lots: false, track_serials: false, warranty_months: 0, service: false, season_id: null, max_price: null, image: null,
  active: true,
};
// A new article starts with the defaults of the type of shop (Administration › Activité).
const newTemplate = (b: Business): Template => ({
  ...EMPTY, tva_rate: b.defaults.tva, uom: b.defaults.uom, track_lots: b.features.expiry !== false && b.defaults.track_lots,
});
const comboKey = (ids: number[]) => [...ids].sort((a, b) => a - b).join(",");
const NO_CHECK: ArticleCheck = { names: [], codes: [] };

// One article = one variant without attribute values: its price, codes and stock sit in the short form.
const isSimple = (rows: Row[]) => rows.length === 1 && rows[0].value_ids.length === 0;
const mainIndex = (codes: PackCode[]) => codes.findIndex((b) => b.qty === 1);

// Opens on the options when the article already uses one of them.
const usesOptions = (t: Template, rows: Row[]) =>
  !!(t.name_ar || t.brand_id || t.by_weight || t.track_lots || t.track_serials || t.warranty_months || t.max_price || t.image) ||
  !isSimple(rows) || rows.some((r) => r.barcodes.length > 1 || !!r.max_price);

function Margin({ price, cost, tva }: { price: number; cost: number; tva: number }) {
  const { t } = useCatT();
  const ready = price > 0 && cost > 0;
  const ht = priceHt(price, tva);
  const pct = ready ? Math.round((marginRate(ht, cost) ?? 0) * 10) / 10 : 0;
  return (
    <div className={"field-stat" + (ready && ht < cost ? " bad" : "")} aria-live="polite">
      <span>{t("cat_margin")}</span>
      <strong>
        {ready ? t("cat_margin_value", { amount: money(ht - cost), pct: pct.toLocaleString("fr-FR") }) : "—"}
      </strong>
      <span className="hint">{ready ? t("cat_margin_hint") : t("cat_margin_none")}</span>
    </div>
  );
}

export default function ArticleForm({
  id,
  categories,
  brands,
  onClose,
  onOpen,
}: {
  id: number | null;
  categories: Category[];
  brands: Brand[];
  onClose: () => void;
  onOpen: (id: number) => void;
}) {
  const { t, catErr, warn, lang } = useCatT();
  const { allowed, me } = useAuth();
  // A switched-off feature hides its fields, unless this article already uses it.
  const { business, on } = useBusiness();
  const [templateId, setTemplateId] = useState(id);
  const [tpl, setTpl] = useState<Template | null>(id === null ? newTemplate(business) : null);
  const [rows, setRows] = useState<Row[]>(id === null ? [blankVariant()] : []);
  const [attributes, setAttributes] = useState<Attribute[]>([]);
  const [seasons, setSeasons] = useState<Season[]>([]);
  // Two attributes (size and colour): the variants show as a grid, or as the list.
  const [layout, setLayout] = useState<"grid" | "list">("grid");
  const [swapped, setSwapped] = useState(false);
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [openCodes, setOpenCodes] = useState<Set<number>>(new Set());
  const [more, setMore] = useState(false);
  const [check, setCheck] = useState<ArticleCheck>(NO_CHECK);
  const [error, setError] = useState("");
  const [warnings, setWarnings] = useState<string[]>([]);
  const [ok, setOk] = useState("");
  const [busy, setBusy] = useState(false);
  // Serial tracking as saved, and the scan of the serials in stock when it is turned on for an article with stock.
  const [savedTrack, setSavedTrack] = useState(false);
  const [registering, setRegistering] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const editable = allowed("product.edit");
  // Shelf place in the session's store and last count date, for a one-variant article already saved.
  const [shelf, setShelf] = useState<{ value: string; saved: string; last: string | null } | null>(null);
  const shelfProduct = rows.length === 1 && rows[0].value_ids.length === 0 && me.store_id !== null ? rows[0].id : null;
  useEffect(() => {
    if (shelfProduct === null) return setShelf(null);
    stockApi.productShelf(shelfProduct).then(
      (s) => setShelf({ value: s.shelf ?? "", saved: s.shelf ?? "", last: s.last_counted }),
      () => setShelf(null),
    );
  }, [shelfProduct]);

  async function load(tid: number) {
    try {
      const r = await catalogApi.getTemplate(tid);
      const rs = r.variants.map(row);
      setTpl(r.template);
      setSavedTrack(!!r.template.track_serials);
      setRows(rs);
      setPicked(new Set(r.variants.flatMap((v) => v.value_ids)));
      setMore((m) => m || usesOptions(r.template, rs));
    } catch (x) {
      setError(catErr(x));
    }
  }
  useEffect(() => {
    catalogApi.listAttributes().then(setAttributes).catch(() => {});
    catalogApi.listSeasons().then(setSeasons).catch(() => {});
    if (id !== null) load(id);
  }, [id]);

  // Same name or a barcode of another article: told while typing, refused by the server anyway.
  const allCodes = rows.flatMap((r) => r.barcodes.map((b) => b.code.trim())).filter(Boolean);
  const codesKey = allCodes.join("|");
  useEffect(() => {
    if (!tpl || (!tpl.name.trim() && !allCodes.length)) return setCheck(NO_CHECK);
    const timer = setTimeout(
      () => catalogApi.check(templateId, tpl.name, allCodes).then(setCheck, () => setCheck(NO_CHECK)),
      250,
    );
    return () => clearTimeout(timer);
  }, [tpl?.name, codesKey, templateId]);

  // Ctrl+S saves from anywhere in the form.
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (editable) form.current?.requestSubmit();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [editable]);

  if (!tpl) return error ? <p className="msg error">{error}</p> : <p className="empty">{t("till_loading")}</p>;

  const simple = isSimple(rows);
  const first = rows[0];
  const set = <K extends keyof Template>(k: K, v: Template[K]) => setTpl({ ...tpl, [k]: v });
  const setRow = (uid: number, patch: Partial<Variant>) =>
    setRows((rs) => rs.map((r) => (r.uid === uid ? { ...r, ...patch } : r)));
  const used = attributes.filter((a) => a.values.some((v) => v.id !== null && picked.has(v.id)));
  // The size goes in the rows unless swapped.
  const gridAxes: [Attribute, Attribute] | null =
    used.length === 2 ? ((isSizeAttribute(used[1].name) ? !swapped : swapped) ? [used[1], used[0]] : [used[0], used[1]]) : null;
  const axisValues = (a: Attribute) => a.values.filter((v) => v.id !== null && (picked.has(v.id) || rows.some((r) => r.value_ids.includes(v.id!))));
  const valueOf = (r: Row, a: Attribute) => a.values.find((v) => v.id !== null && r.value_ids.includes(v.id))?.id ?? null;
  const takenBy = (code: string) => check.codes.find((c) => c.code === code.trim());
  const sameName = check.names[0];
  const unit = tpl.uom === "unit";

  // Code counted twice in this form, and variants with the same values.
  const seen = new Map<string, number>();
  allCodes.forEach((c) => seen.set(c, (seen.get(c) ?? 0) + 1));
  const twice = (code: string) => (seen.get(code.trim()) ?? 0) > 1;
  const combos = new Map<string, number>();
  rows.forEach((r) => r.value_ids.length && combos.set(comboKey(r.value_ids), (combos.get(comboKey(r.value_ids)) ?? 0) + 1));
  const comboTwice = (r: Row) => r.value_ids.length > 0 && (combos.get(comboKey(r.value_ids)) ?? 0) > 1;

  function setValue(r: Row, a: Attribute, valueId: number | null) {
    const others = r.value_ids.filter((v) => !a.values.some((x) => x.id === v));
    setRow(r.uid, { value_ids: valueId === null ? others : [...others, valueId] });
  }

  function togglePick(valueId: number) {
    const next = new Set(picked);
    if (!next.delete(valueId)) next.add(valueId);
    setPicked(next);
  }

  // Every combination of the picked values that is not a variant yet; the user removes the ones not sold.
  function generate() {
    let list: number[][] = [[]];
    for (const a of used) {
      const values = a.values.filter((v) => v.id !== null && picked.has(v.id)).map((v) => v.id!);
      list = list.flatMap((c) => values.map((v) => [...c, v]));
    }
    const kept = rows.filter((r) => r.id !== null || r.value_ids.length > 0 || r.barcodes.length > 0);
    const existing = new Set(kept.map((r) => comboKey(r.value_ids)));
    const model = modelRow(rows);
    setRows([...kept, ...list.filter((c) => !existing.has(comboKey(c))).map((c) => blankVariant(c, model))]);
  }

  // Main barcode of a simple article: its code for one unit.
  const mainAt = mainIndex(first?.barcodes ?? []);
  const mainCode = mainAt >= 0 ? first.barcodes[mainAt].code : "";
  function setMainCode(code: string) {
    const codes = [...first.barcodes];
    if (mainAt >= 0) {
      if (code.trim()) codes[mainAt] = { ...codes[mainAt], code };
      else codes.splice(mainAt, 1);
    } else if (code.trim()) {
      codes.unshift({ code, qty: 1, label: null });
    }
    setRow(first.uid, { barcodes: codes });
  }

  // Enter goes to the next field (a scanner ends with Enter too); on the last one it saves.
  function enterNext(e: KeyboardEvent<HTMLFormElement>) {
    const el = e.target as HTMLElement;
    if (e.key !== "Enter" || e.ctrlKey || !(el instanceof HTMLInputElement || el instanceof HTMLSelectElement)) return;
    if (el instanceof HTMLInputElement && ["file", "submit", "button"].includes(el.type)) return;
    e.preventDefault();
    const fields = [...form.current!.querySelectorAll<HTMLElement>("input, select, textarea")].filter(
      (f) => !(f as HTMLInputElement).disabled && f.offsetParent !== null && (f as HTMLInputElement).type !== "file",
    );
    const next = fields[fields.indexOf(el) + 1];
    if (next) {
      next.focus();
      if (next instanceof HTMLInputElement) next.select();
    } else form.current?.requestSubmit();
  }

  async function pickPhoto(file: File | undefined) {
    if (!file) return;
    try {
      set("image", await resizeImage(file, 480, "image/jpeg"));
    } catch (x) {
      setError(catErr(x));
    }
  }

  function startNew() {
    setTemplateId(null);
    setSavedTrack(false);
    setTpl({ ...newTemplate(business), category_id: tpl!.category_id, tva_rate: tpl!.tva_rate, service: tpl!.service, season_id: tpl!.season_id ?? null });
    setRows([blankVariant()]);
    setPicked(new Set());
    setOpenCodes(new Set());
    setMore(false);
    setTimeout(() => form.current?.querySelector<HTMLInputElement>("input")?.focus(), 0);
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    const andNew = ((e.nativeEvent as SubmitEvent).submitter as HTMLElement | null)?.dataset.next === "new";
    setOk("");
    setWarnings([]);
    if (!tpl!.name.trim()) return setError(t("err_name_required"));
    if (rows.some((r) => r.active && r.sale_price <= 0)) return setError(t("cat_price_positive"));
    setBusy(true);
    try {
      const variants: Variant[] = rows.map(({ uid: _, ...v }) => v);
      const out = await catalogApi.saveTemplate({ ...tpl!, id: templateId }, variants);
      if (shelf && shelfProduct !== null && shelf.value.trim().toUpperCase() !== shelf.saved) {
        await stockApi.saveShelf([shelfProduct], shelf.value.trim() || null);
        setShelf({ ...shelf, value: shelf.value.trim().toUpperCase(), saved: shelf.value.trim().toUpperCase() });
      }
      setError("");
      setWarnings(out.warnings);
      if (andNew) {
        setOk(t("cat_saved_new"));
        startNew();
      } else {
        setOk(t("cat_saved"));
        setTemplateId(out.id);
        setOpenCodes(new Set());
        await load(out.id);
      }
    } catch (x) {
      setError(catErr(x));
    }
    setBusy(false);
  }

  const max = tpl.max_price !== null && tpl.max_price > 0 ? tpl.max_price : null;
  // A variant may have its own legal max price (a bigger size); without one, the article's applies.
  const rowMax = (r: Row) => (r.max_price && r.max_price > 0 ? r.max_price : max);
  const showMax = more || rows.some((r) => !!r.max_price);
  // Net content (price per kg or litre on the label): shops selling by weight or volume, or an article that has one.
  const showNet = !tpl.by_weight && (on("unit_price") || rows.some((r) => r.net_qty !== null));
  const columns = used.length + 6 + (showMax ? 1 : 0) + (tpl.by_weight || showNet ? 1 : 0);
  const service = !!tpl.service;
  const canStock = me.store_id !== null && !service;
  // A service has no average cost from receipts: its cost stays editable.
  const costEditable = (r: Row) => r.id === null || service;
  function setService(on: boolean) {
    setTpl({ ...tpl!, service: on, ...(on ? { track_lots: false, track_serials: false, by_weight: false } : {}) });
    if (on) setRows(rows.map((r) => ({ ...r, initial_qty: 0 })));
  }
  // Turning the tracking on for an article that already has stock: its serials in stock are scanned first.
  function setTrack(on: boolean) {
    const hasStock = rows.some((r) => r.id !== null && r.stock_qty !== 0);
    if (on && templateId !== null && !savedTrack && hasStock) return setRegistering(true);
    set("track_serials", on);
  }
  // Phones, tablets…: a new article of these categories gets its serial number (IMEI) and the usual warranty.
  function pickCategory(categoryId: number | null) {
    const serial = templateId === null && categoryId !== null && on("serials") && !service && !tpl!.by_weight
      && business.defaults.serial_category_ids.includes(categoryId);
    setTpl({
      ...tpl!, category_id: categoryId,
      ...(serial ? { track_serials: true, warranty_months: tpl!.warranty_months || business.defaults.warranty_months } : {}),
    });
    if (serial) setMore(true);
  }
  const qtyStep = unit ? "1" : "any";

  const codeWarning = (code: string) => {
    const hit = takenBy(code);
    if (hit)
      return (
        <span className="field-warn">
          <Icon name="alert" size={16} />
          <span>{t("cat_code_taken", { name: hit.name })}</span>
          <button type="button" className="ghost small" onClick={() => onOpen(hit.template_id)}>
            {t("cat_open_existing")}
          </button>
        </span>
      );
    if (code.trim() && twice(code)) return <span className="field-warn">{t("cat_code_twice")}</span>;
    if (eanBad(code)) return <span className="field-warn">{t("cat_ean_bad")}</span>;
    return null;
  };

  const variantsTable = (
    <div className="table-wrap variant-table">
      <table className="table">
        <thead>
          <tr>
            {used.map((a) => (
              <th key={a.id}>{a.name}</th>
            ))}
            <th className="num">{t(tpl.by_weight ? "cat_price_kg" : "sale_price")}</th>
            <th className="num">{t("cost_price")}</th>
            {showMax && <th className="num">{t("cat_variant_max")}</th>}
            {tpl.by_weight && <th>{t("cat_scale_code")}</th>}
            {showNet && <th>{t("sh_net_content")}</th>}
            <th className="num">{t("stock")}</th>
            <th>{t("barcode")}</th>
            <th>{t("cat_active")}</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const limit = rowMax(r);
            const above = limit !== null && r.sale_price > limit;
            const below = r.sale_price > 0 && priceHt(r.sale_price, tpl.tva_rate) < r.cost_price;
            const priceLocked = !editable || (r.id !== null && !allowed("product.price"));
            const codeProblem = r.barcodes.some((b) => takenBy(b.code) || twice(b.code) || eanBad(b.code));
            return (
              <Fragment key={r.uid}>
                <tr className={r.active ? "" : "off"}>
                  {used.map((a) => (
                    <td key={a.id} className={comboTwice(r) ? "bad" : ""}>
                      <select
                        disabled={!editable}
                        value={valueOf(r, a) ?? ""}
                        onChange={(e) => setValue(r, a, e.target.value ? Number(e.target.value) : null)}
                        aria-label={a.name}
                      >
                        <option value="">{t("cat_pick_value")}</option>
                        {a.values
                          .filter((v) => picked.has(v.id!) || r.value_ids.includes(v.id!))
                          .map((v) => (
                            <option key={v.id} value={v.id!}>
                              {v.name}
                            </option>
                          ))}
                      </select>
                    </td>
                  ))}
                  <td className={"num" + (above || (r.active && r.sale_price <= 0) ? " bad" : "")}>
                    <MoneyInput
                      className="money"
                      disabled={priceLocked}
                      value={r.sale_price || null}
                      onChange={(v) => setRow(r.uid, { sale_price: v ?? 0 })}
                      aria-label={t("sale_price")}
                    />
                    {above && <div className="small field-warn">{t("cat_above_max")}</div>}
                    {!above && below && <span className="badge warn">{t("cat_below_cost")}</span>}
                  </td>
                  <td className="num">
                    {costEditable(r) ? (
                      <MoneyInput
                        className="money"
                        disabled={!editable}
                        value={r.cost_price || null}
                        onChange={(v) => setRow(r.uid, { cost_price: v ?? 0 })}
                        aria-label={t("cost_price")}
                      />
                    ) : (
                      <span title={t("cat_cost_avg")}>{money(r.cost_price)}</span>
                    )}
                  </td>
                  {showMax && (
                    <td className="num">
                      <MoneyInput
                        className="money"
                        disabled={priceLocked}
                        value={r.max_price ?? null}
                        placeholder={max !== null ? money(max) : ""}
                        title={t("cat_variant_max_hint")}
                        onChange={(v) => setRow(r.uid, { max_price: v })}
                        aria-label={t("cat_variant_max")}
                      />
                    </td>
                  )}
                  {showNet && (
                    <td>
                      <NetContent row={r} disabled={!editable} uom={tpl.uom} onChange={(p) => setRow(r.uid, p)}
                        hint={[tpl.name, ...used.map((a) => a.values.find((v) => v.id === valueOf(r, a))?.name ?? "")].join(" ")} />
                    </td>
                  )}
                  {tpl.by_weight && (
                    <td>
                      <input
                        className="code"
                        inputMode="numeric"
                        maxLength={5}
                        disabled={!editable}
                        value={r.scale_code ?? ""}
                        onChange={(e) => setRow(r.uid, { scale_code: e.target.value.replace(/\D/g, "") })}
                        aria-label={t("cat_scale_code")}
                      />
                    </td>
                  )}
                  <td className="num">
                    {service ? (
                      <span className="muted">—</span>
                    ) : r.id === null && canStock ? (
                      <input
                        type="number"
                        min="0"
                        step={qtyStep}
                        disabled={!editable}
                        value={r.initial_qty || ""}
                        placeholder={t("cat_initial_qty")}
                        aria-label={t("cat_initial_qty")}
                        onChange={(e) => setRow(r.uid, { initial_qty: Number(e.target.value) || 0 })}
                      />
                    ) : r.stock_qty === null ? (
                      t("stk_blind_on")
                    ) : (
                      qty(r.stock_qty)
                    )}
                  </td>
                  <td>
                    <button
                      type="button"
                      className={"ghost" + (codeProblem ? " danger" : "")}
                      onClick={() => {
                        const next = new Set(openCodes);
                        if (!next.delete(r.uid)) next.add(r.uid);
                        setOpenCodes(next);
                      }}
                    >
                      {r.barcodes[0]?.code ?? ""} {t("cat_barcodes_n", { n: r.barcodes.length })}
                    </button>
                  </td>
                  <td>
                    <input
                      type="checkbox"
                      disabled={!editable}
                      checked={r.active}
                      onChange={(e) => setRow(r.uid, { active: e.target.checked })}
                      aria-label={t("cat_active")}
                    />
                  </td>
                  <td className="actions">
                    {editable && rows.length > 1 && (
                      <button type="button" className="ghost" onClick={() => setRows(rows.filter((x) => x.uid !== r.uid))}>
                        {t("cat_remove")}
                      </button>
                    )}
                  </td>
                </tr>
                {openCodes.has(r.uid) && (
                  <tr className="sub">
                    <td colSpan={columns}>
                      <CodeList codes={r.barcodes} editable={editable} unit={unit} warning={codeWarning}
                        onChange={(barcodes) => setRow(r.uid, { barcodes })} />
                    </td>
                  </tr>
                )}
              </Fragment>
            );
          })}
        </tbody>
      </table>
    </div>
  );

  return (
    <form ref={form} className="page article-form" onSubmit={submit} onKeyDown={enterNext} noValidate>
      {registering && templateId !== null && (
        <RegisterSerials
          templateId={templateId}
          warrantyMonths={tpl.warranty_months ?? 0}
          onClose={() => setRegistering(false)}
          onDone={async (n) => {
            setRegistering(false);
            setError("");
            setOk(t("ser_register_done", { n }));
            setSavedTrack(true);
            setTpl({ ...tpl, track_serials: true });
          }}
        />
      )}
      <div className="toolbar">
        <button type="button" className="ghost" onClick={onClose}>
          {t("back")}
        </button>
        <strong className="form-title">{templateId === null ? t("cat_new_article") : tpl.name}</strong>
        {!tpl.active && <span className="badge off">{t("cat_archived")}</span>}
        <span className="spacer" />
        {editable && <span className="muted small keys-hint">{t("cat_keys_hint")}</span>}
      </div>
      {error && <p className="msg error" role="alert">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {warnings.length > 0 && (
        <div className="msg warn">
          <ul>
            {warnings.map((w) => (
              <li key={w}>{warn(w)}</li>
            ))}
          </ul>
        </div>
      )}

      <fieldset className="card form" disabled={!editable}>
        <div className="card-head">
          <h3>{t("cat_general")}</h3>
          <button type="button" className="more-toggle" aria-expanded={more}
            onClick={() => setMore(!more)}>
            {t(more ? "cat_less_options" : "cat_more_options")}
            <Icon name="chevron" size={18} />
          </button>
        </div>
        {simple && (
          <label className="field-barcode">
            {t("barcode")}
            <span className="input-icon">
              <Icon name="barcode" size={18} />
              <input
                value={mainCode}
                autoFocus={id === null}
                placeholder={t("cat_scan_here")}
                autoComplete="off"
                className={takenBy(mainCode) || eanBad(mainCode) ? "invalid" : ""}
                onChange={(e) => setMainCode(e.target.value)}
              />
            </span>
            {codeWarning(mainCode)}
          </label>
        )}
        <label className={simple ? "" : "wide"}>
          {t("name")}
          <input required value={tpl.name} onChange={(e) => set("name", e.target.value)} autoFocus={id === null && !simple}
            className={sameName ? "warned" : ""} />
          {sameName && (
            <span className="field-warn">
              <Icon name="alert" size={16} />
              <span>{t(sameName.active ? "cat_name_exists" : "cat_name_exists_archived", { name: sameName.name })}</span>
              <button type="button" className="ghost small" onClick={() => onOpen(sameName.id)}>
                {t("cat_open_existing")}
              </button>
            </span>
          )}
        </label>
        {(on("services") || service) && <label>
          {t("cat_kind")}
          <select value={service ? "service" : "product"} onChange={(e) => setService(e.target.value === "service")}>
            <option value="product">{t("cat_kind_product")}</option>
            <option value="service">{t("cat_kind_service")}</option>
          </select>
          {service && <span className="hint">{t("cat_service_hint")}</span>}
        </label>}
        <label>
          {t("cat_category")}
          <select value={tpl.category_id ?? ""} onChange={(e) => pickCategory(e.target.value ? Number(e.target.value) : null)}>
            <option value="">{t("cat_none")}</option>
            {categories.map((c) => (
              <option key={c.id} value={c.id}>
                {inLang(lang, c.path, c.path_ar)}
              </option>
            ))}
          </select>
        </label>
        {((on("seasons") && seasons.length > 0) || !!tpl.season_id) && (
          <label>
            {t("cat_season")}
            <select value={tpl.season_id ?? ""} onChange={(e) => set("season_id", e.target.value ? Number(e.target.value) : null)}>
              <option value="">{t("cat_none")}</option>
              {seasons
                .filter((s) => s.active || s.id === tpl.season_id)
                .map((s) => (
                  <option key={s.id} value={s.id}>
                    {inLang(lang, s.name, s.name_ar)}
                  </option>
                ))}
            </select>
          </label>
        )}
        {simple && (
          <>
            <label>
              {t(tpl.by_weight ? "cat_price_kg" : "sale_price")}
              <MoneyInput
                key={`p${first.uid}`}
                required
                disabled={first.id !== null && !allowed("product.price")}
                value={first.sale_price || null}
                onChange={(v) => setRow(first.uid, { sale_price: v ?? 0 })}
                className={max !== null && first.sale_price > max ? "invalid" : ""}
              />
              {max !== null && first.sale_price > max && <span className="field-warn">{t("cat_above_max")}</span>}
            </label>
            <label>
              {t(service ? "cat_service_cost" : tpl.by_weight ? "cat_cost_kg" : "cost_price")}
              {costEditable(first) ? (
                <MoneyInput key={`c${first.uid}`} value={first.cost_price || null}
                  onChange={(v) => setRow(first.uid, { cost_price: v ?? 0 })} />
              ) : (
                <input disabled value={money(first.cost_price)} title={t("cat_cost_avg")} />
              )}
              {first.cost_price > priceHt(first.sale_price, tpl.tva_rate) && first.sale_price > 0 && (
                <span className="field-warn">{t("cat_cost_above_price")}</span>
              )}
            </label>
            <Margin price={first.sale_price} cost={first.cost_price} tva={tpl.tva_rate} />
          </>
        )}
        <label>
          {t("tva")}
          <select value={tpl.tva_rate} onChange={(e) => set("tva_rate", Number(e.target.value))}>
            <option value={19}>19 %</option>
            <option value={9}>9 %</option>
            <option value={0}>{t("cat_tva_0")}</option>
          </select>
        </label>
        <label>
          {t("cat_uom")}
          <select value={tpl.uom} disabled={tpl.by_weight} onChange={(e) => set("uom", e.target.value as Template["uom"])}>
            <option value="unit">{t("cat_uom_unit")}</option>
            <option value="kg">{t("cat_uom_kg")}</option>
            <option value="l">{t("cat_uom_l")}</option>
          </select>
        </label>
        {simple && shelf && !service && (
          <label>
            {t("stk_shelf")}
            <input value={shelf.value} maxLength={20} placeholder="R3-E2"
              onChange={(e) => setShelf({ ...shelf, value: e.target.value.toUpperCase() })} />
            <span className="hint">
              {t("stk_last_counted")} : {shelf.last ? dateText("fr", shelf.last) : t("stk_never_counted")}
            </span>
          </label>
        )}
        {simple && first.id === null && canStock && (
          <label>
            {t(tpl.by_weight ? "cat_initial_kg" : "cat_initial_qty")}
            <input
              type="number"
              min="0"
              step={qtyStep}
              inputMode={unit ? "numeric" : "decimal"}
              value={first.initial_qty || ""}
              className={unit && first.initial_qty % 1 !== 0 ? "invalid" : ""}
              onChange={(e) => setRow(first.uid, { initial_qty: Number(e.target.value) || 0 })}
            />
            {unit && first.initial_qty % 1 !== 0 && <span className="field-warn">{t("cat_whole_hint")}</span>}
          </label>
        )}
        {!simple && <p className="help">{t("cat_per_variant")}</p>}
      </fieldset>

      {more && (
        <>
          <fieldset className="card form" disabled={!editable}>
            <label>
              {t("name_ar")}
              <input dir="rtl" value={tpl.name_ar ?? ""} onChange={(e) => set("name_ar", e.target.value)} />
            </label>
            <label>
              {t("cat_brand")}
              <select value={tpl.brand_id ?? ""} onChange={(e) => set("brand_id", e.target.value ? Number(e.target.value) : null)}>
                <option value="">{t("cat_none")}</option>
                {brands.map((b) => (
                  <option key={b.id} value={b.id}>
                    {inLang(lang, b.name, b.name_ar)}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t("cat_max_price")}
              <MoneyInput value={tpl.max_price} onChange={(v) => set("max_price", v)}
                disabled={tpl.id !== null && !allowed("product.price")} />
              <span className="hint">{t("cat_max_price_hint")}</span>
            </label>
            <div className="field-photo">
              <span className="field-label">{t("cat_photo")}</span>
              <div className="photo-row">
                <span className="photo-box">
                  {tpl.image ? <img src={tpl.image} alt="" /> : <Icon name="image" size={26} />}
                </span>
                <label className="file-btn">
                  <input type="file" accept="image/png,image/jpeg,image/webp" onChange={(e) => pickPhoto(e.target.files?.[0])} />
                  {t("cat_photo_pick")}
                </label>
                {tpl.image && (
                  <button type="button" className="ghost" onClick={() => set("image", null)}>
                    {t("cat_photo_remove")}
                  </button>
                )}
              </div>
            </div>
            {!service && (on("weighed") || tpl.by_weight) && <label className="check">
              <input
                type="checkbox"
                checked={tpl.by_weight}
                onChange={(e) => setTpl({ ...tpl, by_weight: e.target.checked, uom: e.target.checked ? "kg" : tpl.uom })}
              />
              {t("cat_by_weight")}
            </label>}
            {simple && tpl.by_weight && (
              <label>
                {t("cat_scale_code")}
                <input inputMode="numeric" maxLength={5} value={first.scale_code ?? ""} placeholder="00001"
                  onChange={(e) => setRow(first.uid, { scale_code: e.target.value.replace(/\D/g, "") })} />
              </label>
            )}
            {simple && showNet && (
              <label>
                {t("sh_net_content")}
                <NetContent row={first} disabled={!editable} hint={tpl.name} uom={tpl.uom} onChange={(p) => setRow(first.uid, p)} />
                <span className="hint">{t("sh_net_hint")}</span>
              </label>
            )}
            {!service && (on("expiry") || tpl.track_lots) && (
              <label className="check">
                <input type="checkbox" checked={tpl.track_lots} onChange={(e) => set("track_lots", e.target.checked)} />
                {t("cat_track_lots")}
              </label>
            )}
            {!tpl.by_weight && !service && (on("serials") || !!tpl.track_serials) && (
              <label className="check">
                <input type="checkbox" checked={!!tpl.track_serials} onChange={(e) => setTrack(e.target.checked)} />
                {t("ser_track")}
              </label>
            )}
            {tpl.track_serials && <p className="help">{t("ser_track_hint")}</p>}
            {!service && (on("serials") || !!tpl.warranty_months) && (
              <label>
                {t("ser_warranty_months")}
                <input type="number" min={0} max={120} step={1} value={tpl.warranty_months ?? 0}
                  onChange={(e) => set("warranty_months", Math.max(0, Math.round(Number(e.target.value) || 0)))} />
              </label>
            )}
          </fieldset>

          {simple && (
            <fieldset className="card" disabled={!editable}>
              <h3>{t("cat_codes_section")}</h3>
              <p className="help">{t("cat_codes_hint")}</p>
              <CodeList codes={first.barcodes} editable={editable} unit={unit} warning={codeWarning}
                onChange={(barcodes) => setRow(first.uid, { barcodes })} />
            </fieldset>
          )}

          {(on("variants") || !simple) && <fieldset className="card attr-pick" disabled={!editable}>
            <h3>{t("cat_variants_section")}</h3>
            {attributes.length === 0 ? (
              <p className="help">{t("cat_no_attributes")}</p>
            ) : (
              <>
                <p className="help">{t("cat_attr_pick_hint")}</p>
                {attributes.map((a) => (
                  <div key={a.id} className="attr-row">
                    <strong>{a.name}</strong>
                    {a.values.map((v) => (
                      <label key={v.id} className={"chip" + (picked.has(v.id!) ? " on" : "")}>
                        <input type="checkbox" checked={picked.has(v.id!)} onChange={() => togglePick(v.id!)} />
                        {v.name}
                      </label>
                    ))}
                  </div>
                ))}
                <div className="toolbar">
                  <button type="button" disabled={used.length === 0} onClick={generate}>
                    {t("cat_generate")}
                  </button>
                  <button type="button" className="ghost" onClick={() => setRows([...rows, blankVariant()])}>
                    {t("cat_add_variant")}
                  </button>
                </div>
              </>
            )}
          </fieldset>}
        </>
      )}

      {(!simple || gridAxes) && (
        <>
          {rows.some(comboTwice) && <p className="msg warn">{t("cat_combo_duplicate")}</p>}
          {gridAxes && (
            <div className="segmented grid-switch" role="tablist">
              <button type="button" role="tab" aria-selected={layout === "grid"} className={layout === "grid" ? "active" : ""} onClick={() => setLayout("grid")}>
                {t("grid_view")}
              </button>
              <button type="button" role="tab" aria-selected={layout === "list"} className={layout === "list" ? "active" : ""} onClick={() => setLayout("list")}>
                {t("grid_list")}
              </button>
            </div>
          )}
          {gridAxes && layout === "grid" ? (
            <fieldset className="card" disabled={!editable}>
              <GridEditor
                rowAttr={gridAxes[0]}
                colAttr={gridAxes[1]}
                rowValues={axisValues(gridAxes[0])}
                colValues={axisValues(gridAxes[1])}
                rows={rows}
                editable={editable}
                priceLocked={(r) => !editable || (r.id !== null && !allowed("product.price"))}
                canStock={canStock}
                unit={unit}
                onPatch={(patches) =>
                  setRows((rs) => rs.map((r) => ({ ...r, ...(patches.find((p) => p.uid === r.uid)?.patch ?? {}) })))
                }
                onAdd={(combos) => {
                  const model = modelRow(rows);
                  const kept = rows.filter((r) => r.id !== null || r.value_ids.length > 0 || r.barcodes.length > 0);
                  setRows([...kept, ...combos.map((c) => blankVariant(c, model))]);
                }}
                onRemove={(uid) => setRows(rows.filter((x) => x.uid !== uid))}
                onSwap={() => setSwapped(!swapped)}
              />
            </fieldset>
          ) : (
            variantsTable
          )}
        </>
      )}

      {editable && (
        <div className="form-actions sticky-actions">
          <button type="submit" className="primary" disabled={busy}>
            {t("save")} <kbd>Ctrl+S</kbd>
          </button>
          {templateId === null && (
            <button type="submit" data-next="new" disabled={busy}>
              {t("cat_save_and_new")}
            </button>
          )}
          <button type="button" className="ghost" onClick={onClose}>
            {t("cancel")}
          </button>
        </div>
      )}
    </form>
  );
}

// Codes of one variant: the unit code and its packs (6, 24…).
function CodeList({
  codes,
  editable,
  unit,
  warning,
  onChange,
}: {
  codes: PackCode[];
  editable: boolean;
  unit: boolean;
  warning: (code: string) => ReactNode;
  onChange: (codes: PackCode[]) => void;
}) {
  const { t } = useCatT();
  const patch = (i: number, p: Partial<PackCode>) => onChange(codes.map((x, j) => (j === i ? { ...x, ...p } : x)));
  return (
    <div className="codes">
      {codes.map((b, i) => (
        <div key={i} className="code-line">
          <input
            className={"code" + (eanBad(b.code) ? " invalid" : "")}
            disabled={!editable}
            value={b.code}
            placeholder={t("barcode")}
            aria-label={t("barcode")}
            onChange={(e) => patch(i, { code: e.target.value })}
          />
          <input
            type="number"
            min="1"
            step={unit ? "1" : "any"}
            className="pack-qty"
            disabled={!editable}
            value={b.qty}
            title={t("cat_pack_qty")}
            aria-label={t("cat_pack_qty")}
            onChange={(e) => patch(i, { qty: Number(e.target.value) })}
          />
          <input
            disabled={!editable}
            value={b.label ?? ""}
            placeholder={t("cat_pack_label")}
            aria-label={t("cat_pack_label")}
            onChange={(e) => patch(i, { label: e.target.value })}
          />
          {b.code.trim() && !/^\d{13}$/.test(b.code.trim()) && <span className="badge off">{t("cat_internal_code")}</span>}
          {editable && (
            <button type="button" className="ghost" onClick={() => onChange(codes.filter((_, j) => j !== i))}>
              {t("cat_remove")}
            </button>
          )}
          {warning(b.code)}
        </div>
      ))}
      {editable && (
        <div className="code-buttons">
          <button type="button" onClick={() => onChange([...codes, { code: "", qty: codes.length ? 6 : 1, label: null }])}>
            {t("cat_add_barcode")}
          </button>
          {!codes.some((b) => b.qty === 1 && b.code.trim()) && (
            <button
              type="button"
              className="ghost"
              title={t("sh_internal_code_hint")}
              onClick={async () => {
                try {
                  const code = await sheetApi.internalCode();
                  const i = codes.findIndex((b) => b.qty === 1);
                  onChange(i >= 0 ? codes.map((b, j) => (j === i ? { ...b, code } : b)) : [{ code, qty: 1, label: null }, ...codes]);
                } catch {
                  /* the save shows the error */
                }
              }}
            >
              {t("sh_internal_code")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

// The unit written in the name ("Huile 5 L", "Lait 500 ml", "33 cl"), else the stock unit: a 1 L bottle is not 1 g.
function guessUom(text: string, uom: string): NonNullable<Variant["net_uom"]> {
  const all = text.toLowerCase().match(/\d\s*(kg|g|ml|cl|l)(?![a-z])/g) ?? [];
  const u = all[all.length - 1]?.replace(/[\d\s]/g, "");
  if (u === "cl") return "ml";
  if (u === "kg" || u === "g" || u === "ml" || u === "l") return u;
  return uom === "l" ? "l" : uom === "kg" ? "kg" : "g";
}

// Content of one unit: "1,5 l", "500 g". Both or none are saved.
function NetContent({ row, disabled, hint, uom, onChange }:
  { row: Variant; disabled: boolean; hint: string; uom: string; onChange: (p: Partial<Variant>) => void }) {
  const { t } = useCatT();
  const unit = row.net_uom ?? guessUom(hint, uom);
  return (
    <span className="net-content">
      <input
        type="number"
        min="0"
        step="any"
        disabled={disabled}
        value={row.net_qty ?? ""}
        aria-label={t("sh_net_content")}
        onChange={(e) => {
          const q = Number(e.target.value);
          onChange({ net_qty: e.target.value && q > 0 ? q : null, net_uom: e.target.value && q > 0 ? unit : null });
        }}
      />
      <select
        disabled={disabled}
        value={unit}
        aria-label={t("sh_net_content")}
        onChange={(e) => onChange({ net_uom: e.target.value as Variant["net_uom"] })}
      >
        {(["g", "kg", "ml", "l"] as const).map((u) => (
          <option key={u} value={u}>{u === "l" ? "L" : u}</option>
        ))}
      </select>
    </span>
  );
}

// The serials of the units in stock, per variant and store; the quantities stay as they are.
function RegisterSerials({ templateId, warrantyMonths, onClose, onDone }: {
  templateId: number;
  warrantyMonths: number;
  onClose: () => void;
  onDone: (n: number) => void;
}) {
  const { t, catErr, lang } = useCatT();
  const [needs, setNeeds] = useState<RegisterNeed[] | null>(null);
  const [codes, setCodes] = useState<Record<string, string>>({});
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const key = (n: RegisterNeed) => `${n.product_id}-${n.store_id}`;
  const list = (n: RegisterNeed) => (codes[key(n)] ?? "").split(/\s+/).filter(Boolean);

  useEffect(() => {
    serialApi.registerNeeds(templateId).then(setNeeds, (x) => setError(catErr(x)));
  }, [templateId]);
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const total = (needs ?? []).reduce((s, n) => s + list(n).length, 0);
  const complete = !!needs && needs.every((n) => list(n).length === n.qty);

  async function go() {
    setBusy(true);
    try {
      const n = await serialApi.register(templateId, warrantyMonths,
        (needs ?? []).map((x) => ({ product_id: x.product_id, store_id: x.store_id, serials: list(x) })));
      onDone(n);
    } catch (x) {
      setError(catErr(x));
    }
    setBusy(false);
  }

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal pur-modal" role="dialog" aria-modal="true" aria-labelledby="ser-register-title" onClick={(e) => e.stopPropagation()}>
        <h2 id="ser-register-title">{t("ser_register_title")}</h2>
        <p className="hint">{t("ser_register_intro")}</p>
        {needs?.length === 0 && <p className="msg warn">{t("ser_register_none")}</p>}
        {(needs ?? []).map((n, i) => {
          const got = list(n).length;
          return (
            <label key={key(n)} className="ser-register">
              <span>
                {t("ser_register_store", { name: lang === "ar" && n.name_ar ? n.name_ar : n.name, store: n.store, n: got, qty: n.qty })}
                {got === n.qty ? " ✓" : ""}
              </span>
              <textarea rows={Math.min(7, Math.max(2, n.qty + 1))} autoFocus={i === 0} placeholder={t("ser_scan_here")} dir="ltr"
                value={codes[key(n)] ?? ""} onChange={(e) => setCodes({ ...codes, [key(n)]: e.target.value })} />
            </label>
          );
        })}
        {error && <p className="msg error" role="alert">{error}</p>}
        <div className="form-actions">
          <button type="button" className="primary" disabled={busy || !needs || needs.length === 0 || !complete} onClick={go}>
            {t("ser_register_go", { n: total })}
          </button>
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
        </div>
      </div>
    </div>
  );
}
