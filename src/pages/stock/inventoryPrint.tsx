import { Company } from "../../api";
import { Inventory, InventoryHead, InventoryLine, RotatingBy } from "../../api/stock";
import { Key, money, useT } from "../../i18n";
import { CompanyBox } from "../purchases/print";
import { dateText, nowText } from "../purchases/common";
import { downloadCsv, label, qty } from "./common";

type T = (k: Key, v?: Record<string, string | number>) => string;

// "Rayons : R3, R4", "Tournant : 30 articles · les moins récemment comptés"…
export function scopeText(t: T, lang: string, inv: Pick<InventoryHead, "scope" | "scope_names">) {
  const kind = t(`stk_scope_${inv.scope}` as Key);
  const names = inv.scope_names;
  if (inv.scope === "full" || names === null) return kind;
  if (typeof names === "number") return `${kind} : ${t("stk_scope_products_n", { n: names })}`;
  if (!Array.isArray(names)) {
    return `${kind} : ${t("stk_rotating_text", { n: names.n, by: t(`stk_rotating_${names.by as RotatingBy}` as Key) })}`;
  }
  return `${kind} : ${names.map((x) => (lang === "ar" && x.name_ar ? x.name_ar : x.name)).join(", ")}`;
}

export const unitText = (t: T, l: Pick<InventoryLine, "uom">) => (l.uom === "kg" ? "kg" : l.uom === "l" ? "L" : t("cat_uom_unit" as Key));

// Paper sheets for counting by hand: one page per zone, an empty column to write the quantity.
export function SheetsPaper({ inv, c, zone }: { inv: Inventory; c: Company | null; zone: string }) {
  const { t, lang } = useT();
  const lines = inv.lines.filter((l) => !zone || (l.shelf ?? "") === zone || (l.shelf ?? "").startsWith(zone + "-"));
  const groups = new Map<string, InventoryLine[]>();
  for (const l of lines) {
    const k = l.shelf ?? "";
    groups.set(k, [...(groups.get(k) ?? []), l]);
  }
  return (
    <>
      {[...groups.entries()].map(([shelf, rows], gi) => (
        <section key={shelf} style={{ pageBreakAfter: gi < groups.size - 1 ? "always" : "auto" }}>
          <div className="top">
            <CompanyBox c={c} store={inv.store_name} />
            <div className="box">
              <div className="soft">{t("stk_zone")}</div>
              <strong style={{ fontSize: "20pt" }}>{shelf || t("stk_no_zone")}</strong>
            </div>
          </div>
          <h1>{t("stk_sheet_title")} — {inv.name}</h1>
          <div className="meta">
            <span>n° {inv.id}</span>
            <span>{scopeText(t, lang, inv)}</span>
            <span>{t("stk_date")} : {dateText(lang, inv.created)}</span>
          </div>
          <table>
            <thead>
              <tr>
                <th>#</th>
                <th>{t("product")}</th>
                <th>{t("barcode")}</th>
                <th>{t("stk_lot")}</th>
                <th>{t("stk_unit")}</th>
                <th style={{ width: "22%" }}>{t("stk_counted")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((l, i) => (
                <tr key={`${l.product_id}-${l.lot_id}`}>
                  <td>{i + 1}</td>
                  <td>{label(lang, l)}</td>
                  <td>{l.barcode}</td>
                  <td>{l.lot_code ? `${l.lot_code}${l.expiry ? ` · ${dateText(lang, l.expiry)}` : ""}` : ""}</td>
                  <td>{unitText(t, l)}</td>
                  <td style={{ height: "26px" }} />
                </tr>
              ))}
            </tbody>
          </table>
          <div className="sign">
            <div>{t("stk_sheet_counted_by")}</div>
            <div>{t("stk_sheet_time")}</div>
          </div>
        </section>
      ))}
      <p className="foot">{t("pur_printed" as Key, { d: dateText(lang, nowText(), true) })}</p>
    </>
  );
}

// The final report: header, scope, people, dates, the lines with a gap, the totals and the signatures.
export function ReportPaper({ inv, c }: { inv: Inventory; c: Company | null }) {
  const { t, lang } = useT();
  const gaps = inv.lines.filter((l) => (l.gap ?? 0) !== 0);
  const tot = inv.totals;
  return (
    <div className="dense">
      <div className="top">
        <CompanyBox c={c} store={inv.store_name} />
        <div className="box">
          <div className="soft">{t("stk_report_title")}</div>
          <strong>n° {inv.id} — {inv.name}</strong>
          <div>{scopeText(t, lang, inv)}{inv.blind ? ` · ${t("stk_blind_on")}` : ""}</div>
          {inv.state !== "done" && <div><strong>{t("stk_provisional")}</strong></div>}
        </div>
      </div>
      <h1>{t("stk_report_title")}</h1>
      <div className="meta">
        <span>{t("stk_store")} : {inv.store_name}</span>
        <span>{t("stk_date")} : {dateText(lang, inv.created, true)}</span>
        <span>{t("stk_started")} : {dateText(lang, inv.started, true) || "—"}</span>
        <span>{t("stk_ended")} : {dateText(lang, inv.validated ?? inv.ended, true) || "—"}</span>
        <span>{t("stk_created_by")} : {inv.user_name ?? "—"}</span>
        {inv.validated_by_name && <span>{t("stk_validated_by")} : {inv.validated_by_name}</span>}
        <span>{t("stk_lines_counted")} : {inv.counted} / {inv.lines.length}</span>
      </div>
      {inv.people.length > 0 && (
        <p className="note">
          {t("stk_people")} : {inv.people.map((p) => `${p.name ?? "—"} (${t("stk_entries_n", { n: p.entries })})`).join(" · ")}
        </p>
      )}
      <h3>{t("stk_report_gaps")}</h3>
      {gaps.length === 0 ? (
        <p>{t("stk_no_gap")}</p>
      ) : (
        <table>
          <thead>
            <tr>
              <th>{t("stk_zone")}</th>
              <th>{t("product")}</th>
              <th className="num">{t("stk_expected")}</th>
              <th className="num">{t("stk_counted")}</th>
              <th className="num">{t("stk_gap")}</th>
              <th className="num">{t("stk_gap_cost")}</th>
              <th className="num">{t("stk_gap_sale")}</th>
            </tr>
          </thead>
          <tbody>
            {gaps.map((l) => (
              <tr key={`${l.product_id}-${l.lot_id}`}>
                <td>{l.shelf}</td>
                <td>{label(lang, l)}{l.lot_code ? ` · ${t("stk_lot")} ${l.lot_code}` : ""}</td>
                <td className="num">{qty(l.expected)}</td>
                <td className="num">{qty(l.counted)}</td>
                <td className="num">{qty(l.gap)}</td>
                <td className="num">{money(l.gap_value ?? 0)}</td>
                <td className="num">{money(l.gap_sale ?? 0)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {tot && (
        <div className="sum">
          <div><span>{t("stk_losses")} ({t("stk_at_cost")})</span><span>{money(tot.losses)}</span></div>
          <div><span>{t("stk_gains")} ({t("stk_at_cost")})</span><span>{money(tot.gains)}</span></div>
          <div className="big"><span>{t("stk_net_gap")}</span><span>{money(tot.net)}</span></div>
          <div><span>{t("stk_at_sale", { v: money(tot.net_sale) })}</span><span /></div>
        </div>
      )}
      <div className="sign">
        <div>{t("stk_sign_counter")}</div>
        <div>{t("stk_sign_manager")}</div>
      </div>
      <p className="foot">{t("pur_printed" as Key, { d: dateText(lang, nowText(), true) })}</p>
    </div>
  );
}

export function exportCsv(t: T, lang: string, inv: Inventory) {
  const see = inv.see_expected;
  const head = [t("stk_zone"), t("product"), t("barcode"), t("stk_lot"), t("stk_expiry"), t("stk_unit"),
    ...(see ? [t("stk_expected")] : []), t("stk_counted"),
    ...(see ? [t("stk_gap"), t("stk_cost"), t("stk_gap_cost"), t("sale_price" as Key), t("stk_gap_sale")] : []), t("stk_user")];
  const rows = inv.lines.map((l) => [
    l.shelf, lang === "ar" && l.name_ar ? l.name_ar : l.name, l.barcode, l.lot_code, l.expiry, unitText(t, l),
    ...(see ? [l.expected ?? null] : []), l.counted,
    ...(see ? [l.gap ?? null, l.cost_price / 100, l.gap_value != null ? l.gap_value / 100 : null, l.sale_price / 100,
      l.gap_sale != null ? l.gap_sale / 100 : null] : []),
    l.counted_by,
  ].map((v) => (typeof v === "number" ? String(v).replace(".", ",") : v)));
  downloadCsv(`inventaire-${inv.id}.csv`, [head, ...rows]);
}
