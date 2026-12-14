import { useEffect, useRef, useState } from "react";
import { AttrValue, Attribute, catalogApi, GridCell, Variant, VariantGrid } from "../../api/catalog";
import { money } from "../../i18n";
import { qty } from "../stock/common";
import { inLang, MoneyInput, useCatT } from "./common";

// Rows are the size by default: "Taille", "Pointure", "مقاس"…
export const isSizeAttribute = (name: string) => /taille|pointure|size|مقاس|قياس/i.test(name);

const sumOrNull = (values: (number | null)[]) => (values.some((v) => v === null) ? null : values.reduce<number>((s, v) => s + (v ?? 0), 0));

// Stock of an article by size × colour, on the article sheet. storeId null: all stores together.
export function GridView({
  templateId,
  storeId,
  selected,
  onPick,
}: {
  templateId: number;
  storeId: number | null;
  selected: number | null;
  onPick: (productId: number | null) => void;
}) {
  const { t, lang } = useCatT();
  const [rowAttr, setRowAttr] = useState<number | null>(null);
  const [grid, setGrid] = useState<VariantGrid | null>(null);
  useEffect(() => {
    catalogApi.variantGrid(templateId, rowAttr).then(setGrid, () => setGrid(null));
  }, [templateId, rowAttr]);
  if (!grid?.available) return null;

  const rows = grid.rows!;
  const cols = grid.cols!;
  const cellAt = new Map(grid.cells!.map((c) => [`${c.row}-${c.col}`, c]));
  const q = (c: GridCell) => (storeId === null ? c.qty : c.stock[String(storeId)] ?? null);
  const rowTotal = (id: number) => sumOrNull(grid.cells!.filter((c) => c.row === id).map(q));
  const colTotal = (id: number) => sumOrNull(grid.cells!.filter((c) => c.col === id).map(q));
  const total = sumOrNull(grid.cells!.map(q));
  const shown = (v: number | null) => (v === null ? t("stk_blind_on") : qty(v));

  return (
    <section className="card variant-grid">
      <div className="card-head">
        <h3>{t("grid_title", { rows: inLang(lang, grid.row_attribute!.name, grid.row_attribute!.name_ar), cols: inLang(lang, grid.col_attribute!.name, grid.col_attribute!.name_ar) })}</h3>
        <button type="button" className="ghost small" onClick={() => setRowAttr(grid.col_attribute!.id)}>
          {t("grid_swap")}
        </button>
      </div>
      <div className="table-wrap">
        <table className="table grid-table">
          <thead>
            <tr>
              <th />
              {cols.map((c) => (
                <th key={c.id} className="num">{inLang(lang, c.name, c.name_ar)}</th>
              ))}
              <th className="num grid-total">{t("grid_total")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.id}>
                <th scope="row">{inLang(lang, r.name, r.name_ar)}</th>
                {cols.map((c) => {
                  const cell = cellAt.get(`${r.id}-${c.id}`);
                  if (!cell) return <td key={c.id} className="num muted" title={t("grid_missing")}>·</td>;
                  const v = q(cell);
                  return (
                    <td key={c.id} className={`num cell${cell.active ? "" : " off"}${selected === cell.product_id ? " on" : ""}${v !== null && v < 0 ? " neg" : ""}${v === 0 ? " zero" : ""}`}>
                      <button
                        type="button"
                        title={[inLang(lang, cell.name, cell.name_ar), money(cell.sale_price), cell.barcode, cell.active ? null : t("grid_archived")].filter(Boolean).join(" · ")}
                        aria-pressed={selected === cell.product_id}
                        onClick={() => onPick(selected === cell.product_id ? null : cell.product_id)}
                      >
                        {shown(v)}
                      </button>
                    </td>
                  );
                })}
                <td className="num grid-total">{shown(rowTotal(r.id))}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row">{t("grid_total")}</th>
              {cols.map((c) => (
                <td key={c.id} className="num grid-total">{shown(colTotal(c.id))}</td>
              ))}
              <td className="num grid-total">{shown(total)}</td>
            </tr>
          </tfoot>
        </table>
      </div>
    </section>
  );
}

export type GridRow = Variant & { uid: number };

// The variants of the article form as a grid: create cells, set prices by row, column or cell, archive a cell.
export function GridEditor({
  rowAttr,
  colAttr,
  rowValues,
  colValues,
  rows,
  editable,
  priceLocked,
  canStock,
  unit,
  onPatch,
  onAdd,
  onRemove,
  onSwap,
}: {
  rowAttr: Attribute;
  colAttr: Attribute;
  rowValues: AttrValue[];
  colValues: AttrValue[];
  rows: GridRow[];
  editable: boolean;
  priceLocked: (r: GridRow) => boolean;
  canStock: boolean;
  unit: boolean;
  onPatch: (patches: { uid: number; patch: Partial<Variant> }[]) => void;
  onAdd: (combos: number[][]) => void;
  onRemove: (uid: number) => void;
  onSwap: () => void;
}) {
  const { t, lang } = useCatT();
  // Bumped after a bulk change, so the price fields show the new values.
  const [version, setVersion] = useState(0);
  const of = (r: GridRow, values: AttrValue[]) => values.find((v) => v.id !== null && r.value_ids.includes(v.id))?.id ?? null;
  const at = (rv: number, cv: number) => rows.find((r) => r.value_ids.includes(rv) && r.value_ids.includes(cv) && r.value_ids.length === 2);
  const inGrid = rows.filter((r) => r.value_ids.length === 2 && of(r, rowValues) !== null && of(r, colValues) !== null);
  const outside = rows.length - inGrid.length;
  const missing = rowValues.flatMap((rv) => colValues.filter((cv) => !at(rv.id!, cv.id!)).map((cv) => [rv.id!, cv.id!]));

  function apply(price: number | null, which: GridRow[]) {
    if (price === null) return;
    const patches = which.filter((r) => !priceLocked(r)).map((r) => ({ uid: r.uid, patch: { sale_price: price } }));
    if (patches.length) onPatch(patches);
    setVersion((n) => n + 1);
  }
  function applyCost(cost: number | null) {
    if (cost === null) return;
    onPatch(inGrid.filter((r) => r.id === null).map((r) => ({ uid: r.uid, patch: { cost_price: cost } })));
    setVersion((n) => n + 1);
  }
  const bulk = (label: string, which: GridRow[]) => (
    <BulkAmount key={`b${version}`} label={label} placeholder={t("cat_price")} disabled={!editable || which.length === 0}
      onApply={(v) => apply(v, which)} />
  );
  const name = (v: AttrValue) => inLang(lang, v.name, v.name_ar);

  return (
    <div className="grid-editor">
      <p className="help">{t("grid_help")}</p>
      <div className="toolbar">
        <label className="inline">
          {t("grid_all_price")}
          {bulk(t("grid_all_price"), inGrid)}
        </label>
        {inGrid.some((r) => r.id === null) && (
          <label className="inline">
            {t("grid_new_cost")}
            <BulkAmount key={`c${version}`} label={t("grid_new_cost")} disabled={!editable} onApply={applyCost} />
          </label>
        )}
        <span className="spacer" />
        <button type="button" className="ghost" onClick={onSwap}>{t("grid_swap")}</button>
        {editable && missing.length > 0 && (
          <button type="button" onClick={() => onAdd(missing)}>{t("grid_create_all", { n: missing.length })}</button>
        )}
      </div>
      {outside > 0 && <p className="msg warn">{t("grid_outside", { n: outside })}</p>}
      <div className="table-wrap">
        <table className="table grid-table edit">
          <thead>
            <tr>
              <th>{inLang(lang, rowAttr.name, rowAttr.name_ar)} \ {inLang(lang, colAttr.name, colAttr.name_ar)}</th>
              {colValues.map((cv) => (
                <th key={cv.id} className="num">
                  <div>{name(cv)}</div>
                  {bulk(t("grid_col_price", { x: name(cv) }), inGrid.filter((r) => r.value_ids.includes(cv.id!)))}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rowValues.map((rv) => (
              <tr key={rv.id}>
                <th scope="row">
                  <div>{name(rv)}</div>
                  {bulk(t("grid_row_price", { x: name(rv) }), inGrid.filter((r) => r.value_ids.includes(rv.id!)))}
                </th>
                {colValues.map((cv) => {
                  const r = at(rv.id!, cv.id!);
                  const label = `${name(rv)} · ${name(cv)}`;
                  if (!r)
                    return (
                      <td key={cv.id} className="num missing">
                        {editable && (
                          <button type="button" className="ghost" aria-label={t("grid_create_x", { x: label })} title={t("grid_create_x", { x: label })}
                            onClick={() => onAdd([[rv.id!, cv.id!]])}>
                            +
                          </button>
                        )}
                      </td>
                    );
                  return (
                    <td key={cv.id} className={"num cell" + (r.active ? "" : " off") + (r.active && r.sale_price <= 0 ? " bad" : "")}>
                      <MoneyInput
                        key={`${r.uid}-${version}`}
                        className="money"
                        disabled={priceLocked(r)}
                        value={r.sale_price || null}
                        aria-label={`${t("sale_price")} ${label}`}
                        onChange={(v) => onPatch([{ uid: r.uid, patch: { sale_price: v ?? 0 } }])}
                      />
                      <div className="cell-foot">
                        {r.id === null ? (
                          canStock ? (
                            <input type="number" min="0" step={unit ? "1" : "any"} disabled={!editable} value={r.initial_qty || ""}
                              placeholder={t("grid_opening")} aria-label={`${t("cat_initial_qty")} ${label}`} title={t("cat_initial_qty")}
                              onChange={(e) => onPatch([{ uid: r.uid, patch: { initial_qty: Number(e.target.value) || 0 } }])} />
                          ) : <span />
                        ) : (
                          <span className="muted small" title={t("stock")}>{r.stock_qty === null ? t("stk_blind_on") : qty(r.stock_qty)}</span>
                        )}
                        {editable && (r.id === null ? (
                          <button type="button" className="ghost small" onClick={() => onRemove(r.uid)}>{t("cat_remove")}</button>
                        ) : (
                          <button type="button" className="ghost small" onClick={() => onPatch([{ uid: r.uid, patch: { active: !r.active } }])}>
                            {t(r.active ? "grid_archive_cell" : "grid_restore_cell")}
                          </button>
                        ))}
                      </div>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

// An amount for several cells, applied when the field is left (Enter moves on in the article form).
function BulkAmount({ label, placeholder, disabled, onApply }: { label: string; placeholder?: string; disabled: boolean; onApply: (v: number | null) => void }) {
  const typed = useRef<number | null>(null);
  return (
    <MoneyInput className="money" value={null} disabled={disabled} placeholder={placeholder} aria-label={label} title={label}
      onChange={(v) => (typed.current = v)} onBlur={() => typed.current !== null && onApply(typed.current)} />
  );
}
