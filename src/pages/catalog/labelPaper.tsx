import { LabelData, unitPrice } from "../../api/sheet";
import { money, useT } from "../../i18n";
import { Barcode } from "./barcode";

export type LabelFormat = "small" | "medium" | "large";

// Label sheets on A4: size of one label in mm, labels per row and per column.
export const FORMATS: Record<LabelFormat, { w: number; h: number; cols: number; rows: number }> = {
  small: { w: 38, h: 21, cols: 5, rows: 13 },
  medium: { w: 70, h: 37, cols: 3, rows: 8 },
  large: { w: 105, h: 74, cols: 2, rows: 4 },
};

// Black on white, fixed mm cells; the light grey border is the cut line.
export const LABEL_CSS = `
@page { size: A4; margin: 0; }
* { box-sizing: border-box; }
html, body { margin: 0; background: #fff; color: #000; }
body { font-family: "Inter Variable", "Noto Sans Arabic Variable", "Segoe UI", Tahoma, Arial, sans-serif; }
.sheet { width: 210mm; height: 296.8mm; display: grid; align-content: start; justify-content: center; overflow: hidden; break-after: page; }
.sheet:last-child { break-after: auto; }
.lbl {
  display: grid; grid-template-columns: 1fr auto; grid-template-rows: auto 1fr auto;
  grid-template-areas: "names names" "price price" "code meta";
  overflow: hidden; border: 0.2mm dashed #c8c8c8; line-height: 1.15;
}
.names { grid-area: names; min-width: 0; }
.fr, .ar { font-weight: 700; overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; }
.ar { font-weight: 600; text-align: right; }
.price { grid-area: price; display: flex; flex-direction: column; justify-content: center; min-height: 0; }
.price .line { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 1.5mm; }
.price .now { font-weight: 800; white-space: nowrap; font-variant-numeric: tabular-nums; }
.price .per { font-weight: 700; }
.price .old { text-decoration: line-through; white-space: nowrap; flex-basis: 100%; }
.small .price .old { flex-basis: auto; }
.price .unit { white-space: nowrap; }
.code { grid-area: code; min-width: 0; display: flex; align-items: flex-end; }
.code svg { display: block; height: 100%; max-width: 100%; }
.code .scale { font-family: Consolas, monospace; font-weight: 700; }
.meta { grid-area: meta; display: flex; flex-direction: column; justify-content: flex-end; align-items: flex-end; text-align: right; min-width: 0; }
.meta .shelf { font-weight: 700; }

.small .lbl { padding: 0.8mm 1mm; line-height: 1.08; }
.small .fr, .small .ar { font-size: 6.5pt; -webkit-line-clamp: 1; }
.small .now { font-size: 10.5pt; }
.small .old, .small .per, .small .unit { font-size: 5.5pt; }
.small .code { height: 7mm; }
.small .meta { font-size: 5pt; max-width: 11mm; }
.small .scale { font-size: 7pt; }

.medium .lbl { padding: 1.8mm 2.2mm; }
.medium .fr, .medium .ar { font-size: 9pt; }
.medium .now { font-size: 20pt; }
.medium .old { font-size: 9pt; }
.medium .per, .medium .unit { font-size: 7pt; }
.medium .code { height: 11mm; }
.medium .meta { font-size: 6.5pt; max-width: 22mm; }
.medium .scale { font-size: 10pt; }

.large .lbl { padding: 4mm 5mm; }
.large .fr, .large .ar { font-size: 15pt; }
.large .now { font-size: 40pt; }
.large .old { font-size: 16pt; }
.large .per { font-size: 14pt; }
.large .unit { font-size: 10pt; }
.large .code { height: 18mm; }
.large .meta { font-size: 9pt; max-width: 40mm; }
.large .scale { font-size: 14pt; }
`;

function Label({ d, format }: { d: LabelData; format: LabelFormat }) {
  const { t } = useT();
  const per = d.by_weight || d.uom === "kg" ? t("lbl_per_kg") : d.uom === "l" ? t("lbl_per_l") : null;
  const unit = per ? null : unitPrice(d.price, d.net_qty, d.net_uom);
  return (
    <div className="lbl">
      <div className="names">
        <div className="fr">{d.name}</div>
        {d.name_ar && (
          <div className="ar" dir="rtl" lang="ar">
            {d.name_ar}
          </div>
        )}
      </div>
      <div className="price">
        <div className="line">
          {d.price < d.sale_price && <span className="old">{money(d.sale_price)}</span>}
          <span className="now">{money(d.price)}</span>
          {per && <span className="per">{per}</span>}
        </div>
        {unit && (
          <span className="unit">
            {money(unit.value)} {t(unit.per === "kg" ? "lbl_per_kg" : "lbl_per_l")}
          </span>
        )}
      </div>
      <div className="code">
        {d.barcode ? (
          <Barcode code={d.barcode} barHeight={format === "small" ? 26 : format === "medium" ? 36 : 44} />
        ) : d.scale_code ? (
          <span className="scale">{t("lbl_scale_code", { x: d.scale_code })}</span>
        ) : null}
      </div>
      <div className="meta">
        {d.brand && <span>{d.brand}</span>}
        {d.shelf && <span className="shelf">{d.shelf}</span>}
      </div>
    </div>
  );
}

// labels: one entry per label to print (an article printed 3 times comes 3 times).
export function LabelSheets({ labels, format }: { labels: LabelData[]; format: LabelFormat }) {
  const f = FORMATS[format];
  const perPage = f.cols * f.rows;
  const pages: LabelData[][] = [];
  for (let i = 0; i < labels.length; i += perPage) pages.push(labels.slice(i, i + perPage));
  const top = Math.max(0, Math.floor(((297 - f.rows * f.h) / 2) * 10) / 10);
  return (
    <div className={format} dir="ltr">
      {pages.map((page, p) => (
        <div
          key={p}
          className="sheet"
          style={{ paddingTop: `${top}mm`, gridTemplateColumns: `repeat(${f.cols}, ${f.w}mm)`, gridAutoRows: `${f.h}mm` }}
        >
          {page.map((d, i) => (
            <Label key={i} d={d} format={format} />
          ))}
        </div>
      ))}
    </div>
  );
}
