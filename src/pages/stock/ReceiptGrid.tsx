import { useState } from "react";
import { VariantGrid } from "../../api/catalog";
import { useT } from "../../i18n";
import { label, qty, toQty } from "./common";

// Size × colour entry of a receipt: one quantity per variant; onAdd gets the cells with a quantity.
export default function ReceiptGrid({ grid, onAdd, onOne, onClose }: {
  grid: VariantGrid;
  onAdd: (cells: { product_id: number; qty: number }[]) => void;
  onOne: () => void;
  onClose: () => void;
}) {
  const { t, lang } = useT();
  const [typed, setTyped] = useState<Record<number, string>>({});
  const cell = (row: number, col: number) => grid.cells?.find((c) => c.row === row && c.col === col);
  const picked = Object.entries(typed)
    .map(([id, v]) => ({ product_id: Number(id), qty: toQty(v) }))
    .filter((c) => c.qty > 0);
  const total = picked.reduce((s, c) => s + c.qty, 0);
  const bad = Object.values(typed).some((v) => v.trim() !== "" && !(toQty(v) >= 0));

  return (
    <div className="card form">
      <p className="hint">
        <strong>{t("stk_grid_title")}</strong> · {grid.row_attribute && label(lang, grid.row_attribute)} × {grid.col_attribute && label(lang, grid.col_attribute)}
      </p>
      <div className="table-wrap" style={{ gridColumn: "1 / -1" }}>
        <table className="table">
          <thead>
            <tr>
              <th></th>
              {grid.cols?.map((c) => <th key={c.id} className="num">{label(lang, c)}</th>)}
            </tr>
          </thead>
          <tbody>
            {grid.rows?.map((r) => (
              <tr key={r.id}>
                <th>{label(lang, r)}</th>
                {grid.cols?.map((c) => {
                  const x = cell(r.id, c.id);
                  return (
                    <td key={c.id} className="num">
                      {x && x.active ? (
                        <input
                          className="num"
                          inputMode="decimal"
                          aria-label={`${label(lang, r)} ${label(lang, c)}`}
                          title={x.qty !== null ? `${t("stock")} ${qty(x.qty)}` : ""}
                          value={typed[x.product_id] ?? ""}
                          onChange={(e) => setTyped({ ...typed, [x.product_id]: e.target.value })}
                        />
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="hint">{t("stk_grid_total", { n: qty(total), v: picked.length })}</p>
      <div className="form-actions">
        <button type="button" className="primary" disabled={!picked.length || bad} onClick={() => onAdd(picked)}>{t("stk_grid_add")}</button>
        <button type="button" className="ghost" onClick={onOne}>{t("stk_grid_one")}</button>
        <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
      </div>
    </div>
  );
}
