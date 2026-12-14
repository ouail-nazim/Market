import { FormEvent, useEffect, useMemo, useState } from "react";
import { MarkdownLot, MarkdownSettings, stockApi } from "../../api/stock";
import { useAuth } from "../../auth";
import { money, toCentimes, useT } from "../../i18n";
import { LABEL_CSS, LabelSheets } from "../catalog/labelPaper";
import { printPaper } from "../customers/print";
import { label, qty } from "./common";

type Filter = "all" | "todo" | "marked";
const day = (d: string | null) => (d ? d.split("-").reverse().join("/") : "");
const pctOff = (price: number, list: number) => Math.round((1 - price / list) * 100);

// Expiry markdowns: the lots close to their date, a price or a % for each, the labels to print.
export default function Markdowns() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const canPrice = allowed("product.price");
  const [list, setList] = useState<MarkdownLot[]>([]);
  const [filter, setFilter] = useState<Filter>("all");
  const [editing, setEditing] = useState<number | null>(null);
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [showSettings, setShowSettings] = useState(false);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");

  const reload = () => stockApi.markdowns().then(setList, (x) => setError(err(x)));
  useEffect(() => {
    reload();
  }, []);

  const shown = list.filter((l) => (filter === "all" ? true : filter === "marked" ? l.markdown_price !== null : l.markdown_price === null));
  const marked = list.filter((l) => l.markdown_price !== null);
  const toPrint = marked.filter((l) => picked.has(l.lot_id));

  async function run(action: () => Promise<string>) {
    try {
      setMsg(await action());
      setError("");
      reload();
    } catch (x) {
      setMsg("");
      setError(err(x));
    }
  }

  async function print(lotIds: number[]) {
    try {
      const data = await stockApi.markdownLabels(lotIds);
      const labels = data.map((d) => ({
        ...d,
        brand: [`\u2066-${d.markdown_pct ?? pctOff(d.price, d.sale_price)} %\u2069`, t("md_label_dlc", { d: day(d.expiry), c: d.lot_code })].join(" · "),
      }));
      if (labels.length) await printPaper(lang, <LabelSheets labels={labels} format="medium" />, LABEL_CSS);
    } catch (x) {
      setError(err(x));
    }
  }

  const toggle = (id: number) =>
    setPicked((s) => {
      const n = new Set(s);
      if (n.has(id)) n.delete(id);
      else n.add(id);
      return n;
    });

  return (
    <>
      <p className="hint">{t("md_intro")}</p>
      <div className="toolbar">
        <div className="segmented" role="tablist">
          {(["all", "todo", "marked"] as Filter[]).map((f) => (
            <button key={f} role="tab" aria-selected={filter === f} className={filter === f ? "active" : ""} onClick={() => setFilter(f)}>
              {f === "all" ? t("stk_all") : t(f === "todo" ? "md_filter_todo" : "md_filter_marked")}
            </button>
          ))}
        </div>
        <span className="muted">{t("md_summary", { n: list.length, m: marked.length })}</span>
        <span className="spacer" />
        {marked.length > 0 && (
          <button onClick={() => print((toPrint.length ? toPrint : marked).map((l) => l.lot_id))}>
            {t("md_print", { n: (toPrint.length ? toPrint : marked).length })}
          </button>
        )}
        {canPrice && <button className="ghost" onClick={() => setShowSettings((v) => !v)}>{t("md_settings")}</button>}
      </div>
      {showSettings && <Settings onSaved={() => (setShowSettings(false), setMsg(t("md_settings_saved")), reload())} />}
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      {shown.length === 0 ? (
        <p className="empty">{t("md_none")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th aria-label={t("md_print_one")}></th>
                <th>{t("product")}</th>
                <th>{t("stk_lot")}</th>
                <th>{t("stk_expiry")}</th>
                <th className="num">{t("qty")}</th>
                <th className="num">{t("md_list_price")}</th>
                <th className="num">{t("md_markdown")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {shown.map((l) => (
                <Row
                  key={l.lot_id}
                  l={l}
                  lang={lang}
                  canPrice={canPrice}
                  editing={editing === l.lot_id}
                  picked={picked.has(l.lot_id)}
                  onPick={() => toggle(l.lot_id)}
                  onEdit={() => setEditing(editing === l.lot_id ? null : l.lot_id)}
                  onSave={(price, pct) =>
                    run(async () => {
                      const p = await stockApi.setMarkdown(l.lot_id, price, pct);
                      setEditing(null);
                      setPicked((s) => new Set(s).add(l.lot_id));
                      return t("md_saved", { price: money(p) });
                    })
                  }
                  onClear={() =>
                    window.confirm(t("md_confirm_remove")) && run(async () => (await stockApi.clearMarkdown(l.lot_id), t("md_removed")))
                  }
                  onPrint={() => print([l.lot_id])}
                />
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}

function Row({ l, lang, canPrice, editing, picked, onPick, onEdit, onSave, onClear, onPrint }: {
  l: MarkdownLot;
  lang: "fr" | "ar";
  canPrice: boolean;
  editing: boolean;
  picked: boolean;
  onPick: () => void;
  onEdit: () => void;
  onSave: (price: number | null, pct: number | null) => void;
  onClear: () => void;
  onPrint: () => void;
}) {
  const { t } = useT();
  const [mode, setMode] = useState<"pct" | "price">("pct");
  const [value, setValue] = useState(l.markdown_pct ? String(l.markdown_pct) : "30");
  const pct = Number(value.replace(",", "."));
  const preview = mode === "pct" ? Math.round(l.list_price * (1 - pct / 100)) : toCentimes(value);
  const below = preview > 0 && preview < l.cost_price;
  const level = l.days_left <= 3 ? "d3" : l.days_left <= 7 ? "d7" : "ok";

  function submit(e: FormEvent) {
    e.preventDefault();
    if (mode === "pct") onSave(null, pct);
    else onSave(toCentimes(value), null);
  }

  return (
    <>
      <tr>
        <td>{l.markdown_price !== null && <input type="checkbox" checked={picked} onChange={onPick} aria-label={t("md_print_one")} />}</td>
        <td>
          {label(lang, l)}
          {(l.category || l.category_ar) && <div className="muted small">{lang === "ar" && l.category_ar ? l.category_ar : l.category}</div>}
        </td>
        <td>{l.code}</td>
        <td className="nowrap">
          {day(l.expiry)} <span className={`badge ${level}`}>{t("md_days_left", { n: l.days_left })}</span>
          <div className="muted small">{t("md_window", { n: l.window })}</div>
        </td>
        <td className="num">{l.qty === null ? <span className="muted">{t("stk_blind_on")}</span> : qty(l.qty)}</td>
        <td className="num">{money(l.list_price)}</td>
        <td className="num">
          {l.markdown_price !== null ? (
            <>
              <strong>{money(l.markdown_price)}</strong> <span className="badge warn">{`\u2066-${l.markdown_pct ?? pctOff(l.markdown_price, l.list_price)} %\u2069`}</span>
            </>
          ) : (
            <span className="muted">—</span>
          )}
        </td>
        <td className="actions">
          {canPrice && (
            <button className={l.markdown_price === null ? "primary" : "ghost"} onClick={onEdit}>
              {l.markdown_price === null ? t("md_action") : t("md_change")}
            </button>
          )}
          {l.markdown_price !== null && <button className="ghost" onClick={onPrint}>{t("md_print_one")}</button>}
        </td>
      </tr>
      {editing && (
        <tr>
          <td colSpan={8}>
            <form className="toolbar" onSubmit={submit}>
              <select value={mode} onChange={(e) => (setMode(e.target.value as "pct" | "price"), setValue(e.target.value === "pct" ? "30" : ""))}>
                <option value="pct">{t("md_mode_pct")}</option>
                <option value="price">{t("md_mode_price")}</option>
              </select>
              <label className="inline-field">
                {mode === "pct" ? t("md_pct") : t("md_new_price")}
                <input autoFocus required inputMode="decimal" className="num" value={value} onChange={(e) => setValue(e.target.value)} />
              </label>
              {preview > 0 && (
                <span>
                  → <strong>{money(preview)}</strong>
                  {below && <span className="badge danger">{t("md_below_cost", { cost: money(l.cost_price) })}</span>}
                </span>
              )}
              <button type="submit" className="primary">{t("md_action")}</button>
              <button type="button" className="ghost" onClick={onEdit}>{t("cancel")}</button>
              {l.markdown_price !== null && <button type="button" className="ghost" onClick={onClear}>{t("md_remove")}</button>}
            </form>
          </td>
        </tr>
      )}
    </>
  );
}

// Days before the expiry date per category; a blank category follows its parent, then the default.
function Settings({ onSaved }: { onSaved: () => void }) {
  const { t, err, lang } = useT();
  const [s, setS] = useState<MarkdownSettings | null>(null);
  const [days, setDays] = useState("30");
  const [cats, setCats] = useState<Record<number, string>>({});
  const [error, setError] = useState("");

  useEffect(() => {
    stockApi.markdownSettings().then((v) => {
      setS(v);
      setDays(String(v.days));
      setCats(Object.fromEntries(v.categories.filter((c) => c.days !== null).map((c) => [c.category_id, String(c.days)])));
    }, (x) => setError(err(x)));
  }, []);

  // What a blank category gets: its nearest parent with days, else the default.
  const inherited = useMemo(() => {
    const byId = new Map((s?.categories ?? []).map((c) => [c.category_id, c]));
    return (id: number) => {
      let cur = byId.get(id)?.parent_id ?? null;
      for (let i = 0; cur !== null && i < 20; i++) {
        if (cats[cur]) return Number(cats[cur]);
        cur = byId.get(cur)?.parent_id ?? null;
      }
      return Number(days) || 0;
    };
  }, [s, cats, days]);

  async function save(e: FormEvent) {
    e.preventDefault();
    try {
      await stockApi.saveMarkdownSettings(
        Number(days),
        Object.entries(cats).filter(([, v]) => v.trim() !== "").map(([k, v]) => ({ category_id: Number(k), days: Number(v) })),
      );
      onSaved();
    } catch (x) {
      setError(err(x));
    }
  }

  if (!s) return error ? <p className="msg error">{error}</p> : null;
  return (
    <form className="card form" onSubmit={save}>
      <label>
        {t("md_global")}
        <input required inputMode="numeric" value={days} onChange={(e) => setDays(e.target.value)} />
      </label>
      <div className="table-wrap" style={{ gridColumn: "1 / -1" }}>
        <table className="table">
          <thead>
            <tr>
              <th>{t("cat_category")}</th>
              <th className="num">{t("md_cat_days")}</th>
            </tr>
          </thead>
          <tbody>
            {s.categories.map((c) => (
              <tr key={c.category_id}>
                <td>{label(lang, c)}</td>
                <td className="num">
                  <input
                    className="num"
                    inputMode="numeric"
                    placeholder={t("md_inherit", { n: inherited(c.category_id) })}
                    value={cats[c.category_id] ?? ""}
                    onChange={(e) => setCats({ ...cats, [c.category_id]: e.target.value })}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {error && <p className="msg error">{error}</p>}
      <div className="form-actions">
        <button type="submit" className="primary">{t("save")}</button>
      </div>
    </form>
  );
}
