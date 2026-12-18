import { useEffect, useState } from "react";
import { catalogApi, Category } from "../../api/catalog";
import { LabelData, LabelRow, MissingCode, sheetApi } from "../../api/sheet";
import { useAuth } from "../../auth";
import { lastBusiness } from "../../business";
import { Key, money } from "../../i18n";
import { dateText } from "../customers/common";
import { printPaper } from "../customers/print";
import { inLang, twoNames, useCatT } from "./common";
import { FORMATS, LABEL_CSS, LabelFormat, LabelSheets } from "./labelPaper";

const FORMAT_KEY = "labels_format";
const readFormat = (): LabelFormat => {
  const f = localStorage.getItem(FORMAT_KEY);
  // Not chosen yet on this computer: the size proposed for the type of shop (Administration › Activité).
  return f === "small" || f === "medium" || f === "large" ? f : lastBusiness().defaults.label_format;
};

type Pick = { row: LabelRow; copies: number };

export default function Labels() {
  const { t, lang, catErr } = useCatT();
  const { allowed } = useAuth();
  const [format, setFormat] = useState<LabelFormat>(readFormat);
  const [queue, setQueue] = useState<LabelRow[]>([]);
  const [chosen, setChosen] = useState<Set<number>>(new Set());
  const [query, setQuery] = useState("");
  const [categoryId, setCategoryId] = useState<number | null>(null);
  const [shelf, setShelf] = useState("");
  const [categories, setCategories] = useState<Category[]>([]);
  const [results, setResults] = useState<LabelRow[]>([]);
  const [picks, setPicks] = useState<Pick[]>([]);
  const [missing, setMissing] = useState<MissingCode[]>([]);
  const [missingChosen, setMissingChosen] = useState<Set<number>>(new Set());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const mayFill = allowed("product.edit");

  const reloadQueue = () =>
    sheetApi
      .labelQueue()
      .then((q) => {
        setQueue(q);
        setChosen(new Set(q.map((r) => r.product_id)));
      })
      .catch((x) => setError(catErr(x)));
  const reloadMissing = () =>
    mayFill
      ? sheetApi
          .missingCodes()
          .then((m) => {
            setMissing(m);
            setMissingChosen(new Set(m.map((r) => r.id)));
          })
          .catch((x) => setError(catErr(x)))
      : Promise.resolve();

  useEffect(() => {
    reloadQueue();
    reloadMissing();
    catalogApi.listCategories().then(setCategories).catch(() => {});
  }, []);

  const searching = query.trim() !== "" || categoryId !== null || shelf.trim() !== "";
  useEffect(() => {
    if (!searching) {
      setResults([]);
      return;
    }
    const timer = setTimeout(() => {
      sheetApi
        .labelSearch({ query, category_id: categoryId, shelf })
        .then(setResults)
        .catch((x) => setError(catErr(x)));
    }, 250);
    return () => clearTimeout(timer);
  }, [query, categoryId, shelf]);

  function pickFormat(f: LabelFormat) {
    localStorage.setItem(FORMAT_KEY, f);
    setFormat(f);
  }

  // Prints the labels; gives back false when nothing was printed.
  async function print(items: { id: number; copies: number }[]) {
    setError("");
    setOk("");
    setBusy(true);
    try {
      const data = await sheetApi.labelData(items.map((i) => i.id));
      const byId = new Map(data.map((d) => [d.id, d]));
      const labels: LabelData[] = items.flatMap((i) => {
        const d = byId.get(i.id);
        return d ? Array.from({ length: i.copies }, () => d) : [];
      });
      if (labels.length === 0) return false;
      await printPaper(lang, <LabelSheets labels={labels} format={format} />, LABEL_CSS);
      return true;
    } catch (x) {
      setError(catErr(x));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function printQueue() {
    const ids = queue.filter((r) => chosen.has(r.product_id)).map((r) => r.product_id);
    if (!(await print(ids.map((id) => ({ id, copies: 1 }))))) return;
    if (!window.confirm(t("lbl_confirm_posed", { n: ids.length }))) return;
    try {
      await sheetApi.labelsPrinted(ids);
      setOk(t("lbl_done", { n: ids.length }));
      reloadQueue();
    } catch (x) {
      setError(catErr(x));
    }
  }

  async function fillCodes() {
    setError("");
    setOk("");
    setBusy(true);
    try {
      const done = await sheetApi.fillInternalCodes([...missingChosen]);
      setOk(t("lbl_codes_done", { n: done.length }));
      await Promise.all([reloadMissing(), reloadQueue()]);
    } catch (x) {
      setError(catErr(x));
    } finally {
      setBusy(false);
    }
  }

  const add = (row: LabelRow) =>
    setPicks((ps) =>
      ps.some((p) => p.row.product_id === row.product_id)
        ? ps.map((p) => (p.row.product_id === row.product_id ? { ...p, copies: p.copies + 1 } : p))
        : [...ps, { row, copies: 1 }],
    );
  const addAll = () => results.forEach(add);
  const setCopies = (id: number, copies: number) =>
    setPicks((ps) => ps.map((p) => (p.row.product_id === id ? { ...p, copies: Math.max(1, Math.min(99, copies || 1)) } : p)));
  const picked = new Set(picks.map((p) => p.row.product_id));
  const totalCopies = picks.reduce((s, p) => s + p.copies, 0);

  const toggle = (set: Set<number>, id: number) => {
    const next = new Set(set);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  };

  const names = (r: { name: string; name_ar: string | null }) => {
    const n = twoNames(lang, r);
    return (
      <>
        {n.main}
        {n.other && (
          <div className="muted small" dir={n.otherDir}>
            {n.other}
          </div>
        )}
      </>
    );
  };

  return (
    <div className="labels-page">
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      <section className="card format-card">
        <h3>{t("lbl_format")}</h3>
        <div className="formats" role="radiogroup" aria-label={t("lbl_format")}>
          {(Object.keys(FORMATS) as LabelFormat[]).map((f) => (
            <button
              key={f}
              type="button"
              role="radio"
              aria-checked={format === f}
              className={"format" + (format === f ? " on" : "")}
              onClick={() => pickFormat(f)}
            >
              <span className={"format-shape " + f} aria-hidden="true" />
              <span className="format-text">
                <strong>{t(`lbl_format_${f}` as Key)}</strong>
                <span className="muted small">
                  {t("lbl_format_size", { w: FORMATS[f].w, h: FORMATS[f].h, n: FORMATS[f].cols * FORMATS[f].rows })}
                </span>
                <span className="muted small">{t(`lbl_format_${f}_use` as Key)}</span>
              </span>
            </button>
          ))}
        </div>
      </section>

      <section className="card">
        <div className="section-head">
          <div>
            <h3>{t("lbl_queue")}</h3>
            <p className="help">{t("lbl_queue_help")}</p>
          </div>
          <button className="primary" disabled={busy || chosen.size === 0} onClick={printQueue}>
            {t("lbl_print_selection", { n: chosen.size })}
          </button>
        </div>
        {queue.length === 0 ? (
          <p className="empty">{t("lbl_queue_empty")}</p>
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th className="check-col">
                    <input
                      type="checkbox"
                      aria-label={t("lbl_select_all")}
                      checked={chosen.size === queue.length}
                      onChange={(e) => setChosen(e.target.checked ? new Set(queue.map((r) => r.product_id)) : new Set())}
                    />
                  </th>
                  <th>{t("name")}</th>
                  <th>{t("lbl_shelf")}</th>
                  <th className="num">{t("cat_price")}</th>
                  <th>{t("lbl_date")}</th>
                </tr>
              </thead>
              <tbody>
                {queue.map((r) => (
                  <tr key={r.product_id} className="clickable" onClick={() => setChosen(toggle(chosen, r.product_id))}>
                    <td className="check-col" onClick={(e) => e.stopPropagation()}>
                      <input
                        type="checkbox"
                        aria-label={r.name}
                        checked={chosen.has(r.product_id)}
                        onChange={() => setChosen(toggle(chosen, r.product_id))}
                      />
                    </td>
                    <td>
                      {names(r)}
                      {r.category && <div className="muted small">{inLang(lang, r.category, r.category_ar)}</div>}
                    </td>
                    <td className="shelf">{r.shelf}</td>
                    <td className="num">
                      {r.reason === "new" || r.old_price == null ? (
                        <>
                          <span className="badge ok">{t("lbl_new")}</span> {money(r.sale_price)}
                        </>
                      ) : (
                        <span className="price-change">
                          <s className="muted">{money(r.old_price)}</s>
                          <span aria-hidden="true">{lang === "ar" ? "←" : "→"}</span>
                          <strong>{money(r.sale_price)}</strong>
                        </span>
                      )}
                    </td>
                    <td className="muted">{dateText(lang, r.date, true)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <section className="card">
        <div className="section-head">
          <div>
            <h3>{t("lbl_choose")}</h3>
            <p className="help">{t("lbl_choose_help")}</p>
          </div>
        </div>
        <div className="toolbar">
          <input placeholder={t("lbl_search")} aria-label={t("lbl_search")} value={query} onChange={(e) => setQuery(e.target.value)} />
          <select
            aria-label={t("cat_category")}
            value={categoryId ?? ""}
            onChange={(e) => setCategoryId(e.target.value ? Number(e.target.value) : null)}
          >
            <option value="">{t("cat_all_categories")}</option>
            {categories.map((c) => (
              <option key={c.id} value={c.id}>
                {inLang(lang, c.path, c.path_ar)}
              </option>
            ))}
          </select>
          <input
            className="shelf-filter"
            placeholder={t("lbl_shelf_placeholder")}
            aria-label={t("lbl_shelf")}
            value={shelf}
            onChange={(e) => setShelf(e.target.value)}
          />
          {results.length > 0 && <button onClick={addAll}>{t("lbl_add_all", { n: results.length })}</button>}
        </div>
        {searching && results.length === 0 && <p className="help">{t("lbl_no_result")}</p>}
        {results.length > 0 && (
          <div className="table-wrap results-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("name")}</th>
                  <th>{t("lbl_shelf")}</th>
                  <th className="num">{t("cat_price")}</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {results.map((r) => (
                  <tr key={r.product_id}>
                    <td>
                      {names(r)}
                      {r.category && <div className="muted small">{inLang(lang, r.category, r.category_ar)}</div>}
                    </td>
                    <td className="shelf">{r.shelf}</td>
                    <td className="num">{money(r.sale_price)}</td>
                    <td className="actions">
                      <button className={picked.has(r.product_id) ? "ghost" : ""} onClick={() => add(r)}>
                        {picked.has(r.product_id) ? t("lbl_add_one_more") : t("lbl_add")}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        <div className="section-head print-list-head">
          <h3>{t("lbl_print_list", { n: totalCopies })}</h3>
          <span className="spacer" />
          {picks.length > 0 && (
            <button className="ghost" onClick={() => setPicks([])}>
              {t("lbl_clear")}
            </button>
          )}
          <button
            className="primary"
            disabled={busy || picks.length === 0}
            onClick={() => print(picks.map((p) => ({ id: p.row.product_id, copies: p.copies })))}
          >
            {t("lbl_print_list_btn")}
          </button>
        </div>
        {picks.length === 0 ? (
          <p className="help">{t("lbl_print_list_empty")}</p>
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("name")}</th>
                  <th>{t("lbl_shelf")}</th>
                  <th className="num">{t("lbl_copies")}</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {picks.map((p) => (
                  <tr key={p.row.product_id}>
                    <td>{names(p.row)}</td>
                    <td className="shelf">{p.row.shelf}</td>
                    <td className="num">
                      <input
                        type="number"
                        className="copies"
                        min={1}
                        max={99}
                        aria-label={t("lbl_copies")}
                        value={p.copies}
                        onChange={(e) => setCopies(p.row.product_id, Number(e.target.value))}
                      />
                    </td>
                    <td className="actions">
                      <button className="ghost" onClick={() => setPicks(picks.filter((x) => x !== p))}>
                        {t("lbl_remove")}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {mayFill && missing.length > 0 && (
        <section className="card">
          <div className="section-head">
            <div>
              <h3>{t("lbl_missing", { n: missing.length })}</h3>
              <p className="help">{t("lbl_missing_help")}</p>
            </div>
            <button className="primary" disabled={busy || missingChosen.size === 0} onClick={fillCodes}>
              {t("lbl_fill_codes", { n: missingChosen.size })}
            </button>
          </div>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th className="check-col">
                    <input
                      type="checkbox"
                      aria-label={t("lbl_select_all")}
                      checked={missingChosen.size === missing.length}
                      onChange={(e) => setMissingChosen(e.target.checked ? new Set(missing.map((r) => r.id)) : new Set())}
                    />
                  </th>
                  <th>{t("name")}</th>
                  <th>{t("cat_category")}</th>
                  <th className="num">{t("cat_price")}</th>
                </tr>
              </thead>
              <tbody>
                {missing.map((r) => (
                  <tr key={r.id} className="clickable" onClick={() => setMissingChosen(toggle(missingChosen, r.id))}>
                    <td className="check-col" onClick={(e) => e.stopPropagation()}>
                      <input
                        type="checkbox"
                        aria-label={r.name}
                        checked={missingChosen.has(r.id)}
                        onChange={() => setMissingChosen(toggle(missingChosen, r.id))}
                      />
                    </td>
                    <td>{names(r)}</td>
                    <td className="muted">{inLang(lang, r.category, r.category_ar)}</td>
                    <td className="num">{money(r.sale_price)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
