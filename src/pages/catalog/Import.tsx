import { useState } from "react";
import { catalogApi, ImportRow } from "../../api/catalog";
import { money } from "../../i18n";
import { fileToBase64, useCatT } from "./common";

export default function Import() {
  const { t, catErr, warn } = useCatT();
  const [file, setFile] = useState<File | null>(null);
  const [rows, setRows] = useState<ImportRow[] | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [busy, setBusy] = useState(false);

  async function downloadTemplate() {
    try {
      const csv = await catalogApi.importTemplate();
      // BOM so that Excel reads the Arabic names as UTF-8.
      const url = URL.createObjectURL(new Blob(["﻿" + csv], { type: "text/csv;charset=utf-8" }));
      const a = document.createElement("a");
      a.href = url;
      a.download = "modele_articles.csv";
      a.click();
      URL.revokeObjectURL(url);
    } catch (x) {
      setError(catErr(x));
    }
  }

  async function run(apply: boolean) {
    if (!file) return;
    setBusy(true);
    setOk("");
    try {
      const data = await fileToBase64(file);
      if (apply) {
        const out = await catalogApi.importApply(file.name, data);
        setOk(t("cat_import_done", { t: out.templates, v: out.variants }));
        setRows(null);
      } else {
        setRows(await catalogApi.importPreview(file.name, data));
      }
      setError("");
    } catch (x) {
      setError(catErr(x));
    } finally {
      setBusy(false);
    }
  }

  const bad = rows?.filter((r) => r.errors.length > 0).length ?? 0;

  return (
    <>
      <div className="card page">
        <h3 style={{ margin: 0 }}>{t("cat_import_title")}</h3>
        <p className="help">{t("cat_import_help")}</p>
        <div className="toolbar">
          <button onClick={downloadTemplate}>{t("cat_download_template")}</button>
          <input
            type="file"
            accept=".csv,.txt,.xlsx,.xls,.xlsm,.ods"
            style={{ maxWidth: 360 }}
            onChange={(e) => {
              setFile(e.target.files?.[0] ?? null);
              setRows(null);
              setOk("");
            }}
          />
          <button disabled={!file || busy} onClick={() => run(false)}>
            {t("cat_preview")}
          </button>
          {rows && (
            <button className="primary" disabled={bad > 0 || busy} onClick={() => run(true)}>
              {t("cat_import_do", { n: rows.length })}
            </button>
          )}
        </div>
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {rows && (
        <>
          <p className={"msg " + (bad ? "error" : "ok")}>{t("cat_rows_summary", { ok: rows.length - bad, bad })}</p>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th className="num">{t("cat_line")}</th>
                  <th>{t("name")}</th>
                  <th>{t("cat_variant")}</th>
                  <th>{t("barcode")}</th>
                  <th className="num">{t("sale_price")}</th>
                  <th className="num">{t("cat_opening")}</th>
                  <th>{t("cat_problems")}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={r.line}>
                    <td className="num">{r.line}</td>
                    <td>{r.name}</td>
                    <td>{r.variant}</td>
                    <td className="muted">{r.barcode}</td>
                    <td className="num">{money(r.sale_price)}</td>
                    <td className="num">{r.opening_qty || ""}</td>
                    <td>
                      {r.errors.map((e) => (
                        <span key={e} className="badge danger">
                          {catErr(e)}
                        </span>
                      ))}
                      {r.warnings.map((w) => (
                        <span key={w} className="badge warn">
                          {warn(w)}
                        </span>
                      ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </>
  );
}
