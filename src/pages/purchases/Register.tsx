import { useEffect, useState } from "react";
import { purchaseApi, Register as Reg } from "../../api/purchase";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { downloadCsv } from "../stock/common";
import { dateText, todayIso } from "./common";
import { company, printPaper, registerKind, RegisterPaper } from "./print";

function monthBounds(month: string) {
  const [y, m] = month.split("-").map(Number);
  const last = new Date(y, m, 0).getDate();
  return { from: `${month}-01`, to: `${month}-${String(last).padStart(2, "0")}` };
}

// 1234,56 for the spreadsheet (French decimals), no "DA".
const csvAmount = (c: number) => (c / 100).toFixed(2).replace(".", ",");

// Purchase register for the accountant (G50): supplier invoices, returns and credit notes of a month or a period.
export default function Register() {
  const { t, err, lang } = useT();
  const { me } = useAuth();
  const [mode, setMode] = useState<"month" | "period">("month");
  const [month, setMonth] = useState(todayIso().slice(0, 7));
  const [from, setFrom] = useState(`${todayIso().slice(0, 7)}-01`);
  const [to, setTo] = useState(todayIso());
  const [g, setG] = useState<Reg | null>(null);
  const [error, setError] = useState("");
  const range = mode === "month" ? monthBounds(month) : { from, to };

  useEffect(() => {
    if (!range.from || !range.to) return;
    purchaseApi.register(range.from, range.to).then((x) => {
      setG(x);
      setError("");
    }, (x) => setError(err(x)));
  }, [range.from, range.to]);

  function exportCsv() {
    if (!g) return;
    const head = [t("stk_date"), t("pur_doc_kind"), t("pur_supplier"), t("pur_nif"), t("pur_rc"), t("pur_doc"),
      t("pur_base_n", { n: 0 }), t("pur_base_n", { n: 9 }), t("pur_base_n", { n: 19 }), t("pur_total_ht"),
      t("pur_tva_n", { n: 9 }), t("pur_tva_n", { n: 19 }), t("pur_tva_total"), t("pur_stamp"), t("pur_total_ttc")];
    const rows = g.rows.map((x) => [x.date, registerKind(t, x), x.supplier, x.nif, x.rc, x.number,
      csvAmount(x.base_0), csvAmount(x.base_9), csvAmount(x.base_19), csvAmount(x.ht),
      csvAmount(x.tva_9), csvAmount(x.tva_19), csvAmount(x.tva_9 + x.tva_19), csvAmount(x.stamp), csvAmount(x.ttc)]);
    const s = g.totals;
    rows.push(["", t("total"), "", "", "", "", csvAmount(s.base_0), csvAmount(s.base_9), csvAmount(s.base_19), csvAmount(s.ht),
      csvAmount(s.tva_9), csvAmount(s.tva_19), csvAmount(s.tva), csvAmount(s.stamp), csvAmount(s.ttc)]);
    downloadCsv(`registre-achats-${g.from}-${g.to}.csv`, [head, ...rows]);
  }

  async function print() {
    if (!g) return;
    const store = me.stores.find((x) => x.id === me.store_id)?.name ?? "";
    await printPaper(lang, <RegisterPaper g={g} c={await company()} store={store} />);
  }

  const z = (n: number) => (n ? money(n) : "");
  return (
    <>
      <div className="toolbar">
        <div className="segmented" role="tablist">
          {(["month", "period"] as const).map((k) => (
            <button key={k} type="button" className={mode === k ? "active" : ""} aria-selected={mode === k} onClick={() => setMode(k)}>
              {t(k === "month" ? "pur_by_month" : "pur_by_period")}
            </button>
          ))}
        </div>
        {mode === "month" ? (
          <label className="pur-field">
            {t("pur_month")}
            <input type="month" value={month} onChange={(e) => e.target.value && setMonth(e.target.value)} />
          </label>
        ) : (
          <>
            <label className="pur-field">
              {t("pur_from")}
              <input type="date" value={from} onChange={(e) => setFrom(e.target.value)} />
            </label>
            <label className="pur-field">
              {t("pur_to")}
              <input type="date" value={to} onChange={(e) => setTo(e.target.value)} />
            </label>
          </>
        )}
        <span className="spacer" />
        <button disabled={!g?.rows.length} onClick={exportCsv}>{t("pur_export_csv")}</button>
        <button disabled={!g} onClick={print}>{t("pur_print")}</button>
      </div>
      {error && <p className="msg error">{error}</p>}
      {g && (
        <>
          <div className="pur-kpis">
            <div className="card">
              <span className="muted">{t("pur_total_ht")}</span>
              <strong>{money(g.totals.ht)}</strong>
              <span className="muted">{t("pur_register_docs", { n: g.rows.length })}</span>
            </div>
            <div className="card">
              <span className="muted">{t("pur_tva_deductible")}</span>
              <strong>{money(g.totals.tva)}</strong>
              <span className="muted">{t("pur_tva_n", { n: 9 })} {money(g.totals.tva_9)} · {t("pur_tva_n", { n: 19 })} {money(g.totals.tva_19)}</span>
            </div>
            <div className="card">
              <span className="muted">{t("pur_stamp")}</span>
              <strong>{money(g.totals.stamp)}</strong>
            </div>
            <div className="card">
              <span className="muted">{t("pur_total_ttc")}</span>
              <strong>{money(g.totals.ttc)}</strong>
            </div>
          </div>
          {g.totals.untaxed !== 0 && <p className="msg warn">{t("pur_untaxed_hint", { x: money(g.totals.untaxed) })}</p>}
          {g.rows.length === 0 ? (
            <p className="empty">{t("pur_register_empty")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table pur-register">
                <thead>
                  <tr>
                    <th>{t("stk_date")}</th>
                    <th>{t("pur_supplier")}</th>
                    <th>{t("pur_doc")}</th>
                    <th className="num">{t("pur_total_ht")}</th>
                    <th className="num">{t("pur_tva_n", { n: 9 })}</th>
                    <th className="num">{t("pur_tva_n", { n: 19 })}</th>
                    <th className="num">{t("pur_stamp")}</th>
                    <th className="num">{t("pur_total_ttc")}</th>
                  </tr>
                </thead>
                <tbody>
                  {g.rows.map((x) => (
                    <tr key={`${x.kind}-${x.id}-${x.date}`} className={x.ttc < 0 ? "pur-minus" : ""}>
                      <td className="nowrap">{dateText(lang, x.date)}</td>
                      <td>
                        {x.supplier}
                        {x.nif && <span className="sub">{t("pur_nif")} {x.nif}</span>}
                      </td>
                      <td>
                        {x.number ?? "—"}
                        <span className="sub">{registerKind(t, x)}{x.kind === "receipt" && !x.with_tva ? ` · ${t("pur_no_tva_typed")}` : ""}</span>
                      </td>
                      <td className="num">{money(x.ht)}</td>
                      <td className="num">{z(x.tva_9)}</td>
                      <td className="num">{z(x.tva_19)}</td>
                      <td className="num">{z(x.stamp)}</td>
                      <td className="num">{money(x.ttc)}</td>
                    </tr>
                  ))}
                </tbody>
                <tfoot>
                  <tr>
                    <td colSpan={3}>{t("total")}</td>
                    <td className="num">{money(g.totals.ht)}</td>
                    <td className="num">{money(g.totals.tva_9)}</td>
                    <td className="num">{money(g.totals.tva_19)}</td>
                    <td className="num">{money(g.totals.stamp)}</td>
                    <td className="num">{money(g.totals.ttc)}</td>
                  </tr>
                </tfoot>
              </table>
            </div>
          )}
        </>
      )}
    </>
  );
}
