import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { api, Company } from "../../api";
import { SavDetail } from "../../api/sav";
import { Lang, LangContext, money, useT } from "../../i18n";
import { accKey, dateText, methodKey } from "./common";

export type Paper = "a5" | "80";

// Printed from its own frame, black on white whatever the theme; A5 sheet or 80 mm roll.
const css = (paper: Paper) => `
@page { size: ${paper === "a5" ? "A5" : "80mm auto"}; margin: ${paper === "a5" ? "10mm 9mm" : "2mm"}; }
:root { --ink: #111; --soft: #555; --line: #bbb; }
* { box-sizing: border-box; }
body { margin: 0; color: var(--ink); background: #fff; font: ${paper === "a5" ? "9.5pt" : "9pt"}/1.35 "Inter Variable", "Noto Sans Arabic Variable", "Segoe UI", Tahoma, sans-serif; }
#paper { ${paper === "80" ? "width: 72mm; margin: 0 auto;" : ""} }
.shop { text-align: center; border-bottom: 1px dashed var(--line); padding-bottom: 6px; margin-bottom: 8px; }
.shop strong { font-size: 12pt; }
h1 { margin: 6px 0; font-size: ${paper === "a5" ? "14pt" : "12pt"}; text-align: center; }
.no { text-align: center; font-size: ${paper === "a5" ? "18pt" : "16pt"}; font-weight: 800; letter-spacing: 0.04em; margin-bottom: 6px; }
.rows { display: grid; grid-template-columns: ${paper === "a5" ? "34% 66%" : "38% 62%"}; gap: 2px 6px; margin: 6px 0; }
.rows .k { color: var(--soft); }
.rows .v { font-weight: 600; overflow-wrap: anywhere; }
.block { border: 1px solid var(--line); border-radius: 4px; padding: 5px 7px; margin: 6px 0; white-space: pre-wrap; overflow-wrap: anywhere; }
.block .k { display: block; color: var(--soft); font-size: 8pt; }
table { width: 100%; border-collapse: collapse; margin: 6px 0; font: inherit; }
td, th { padding: 2px 3px; border-bottom: 1px solid var(--line); text-align: start; vertical-align: top; }
th { font-size: 8pt; color: var(--soft); }
.num { text-align: end; white-space: nowrap; font-variant-numeric: tabular-nums; }
.total td { font-weight: 800; border-top: 2px solid var(--ink); border-bottom: none; }
.small { font-size: 7.5pt; color: var(--soft); margin-top: 8px; }
.sign { display: flex; gap: 10px; margin-top: 14px; }
.sign div { flex: 1; border-top: 1px solid var(--ink); padding-top: 3px; min-height: ${paper === "a5" ? "60px" : "46px"}; font-size: 8pt; }
`;

export async function printSav(lang: Lang, paper: Paper, kind: "receipt" | "delivery", d: SavDetail) {
  const company: Company | null = await api.getCompany().catch(() => null);
  const frame = document.createElement("iframe");
  frame.setAttribute("aria-hidden", "true");
  frame.style.cssText = "position:fixed;width:0;height:0;border:0;inset-inline-start:-10000px";
  document.body.appendChild(frame);
  const doc = frame.contentDocument!;
  doc.open();
  doc.write(
    `<!doctype html><html lang="${lang}" dir="${lang === "ar" ? "rtl" : "ltr"}"><head><meta charset="utf-8"><style>${css(paper)}</style></head><body><div id="paper"></div></body></html>`,
  );
  doc.close();
  const root = createRoot(doc.getElementById("paper")!);
  flushSync(() =>
    root.render(
      <LangContext.Provider value={lang}>
        {kind === "receipt" ? <Receipt d={d} c={company} /> : <Delivery d={d} c={company} />}
      </LangContext.Provider>,
    ),
  );
  await new Promise((r) => setTimeout(r, 150));
  frame.contentWindow!.focus();
  frame.contentWindow!.print();
  setTimeout(() => {
    root.unmount();
    frame.remove();
  }, 1000);
}

function Shop({ c }: { c: Company | null }) {
  if (!c) return null;
  return (
    <div className="shop">
      <strong>{c.name}</strong>
      {c.address && <div>{c.address}</div>}
      {c.phone && <div><bdi dir="ltr">{c.phone}</bdi></div>}
    </div>
  );
}

function Who({ d }: { d: SavDetail }) {
  const { t } = useT();
  return (
    <div className="rows">
      <span className="k">{t("sav_customer")}</span>
      <span className="v">{d.customer_name}</span>
      {d.customer_phone && (
        <>
          <span className="k">{t("sav_customer_phone")}</span>
          <span className="v"><bdi dir="ltr">{d.customer_phone}</bdi></span>
        </>
      )}
      <span className="k">{t("sav_device")}</span>
      <span className="v">{d.device || d.product}</span>
      {d.imei && (
        <>
          <span className="k">{t("sav_imei")}</span>
          <span className="v"><bdi dir="ltr">{d.imei}</bdi></span>
        </>
      )}
      {d.warranty === 1 && (
        <>
          <span className="k">{t("sav_warranty_badge")}</span>
          <span className="v">{t("sav_under_warranty")}{d.warranty_until ? ` — ${dateText(d.warranty_until)}` : ""}</span>
        </>
      )}
    </div>
  );
}

function Receipt({ d, c }: { d: SavDetail; c: Company | null }) {
  const { t } = useT();
  const deposits = d.payments.filter((p) => p.amount > 0).reduce((s, p) => s + p.amount, 0);
  return (
    <>
      <Shop c={c} />
      <h1>{t("sav_receipt_title")}</h1>
      <div className="no"><bdi dir="ltr">{d.number}</bdi></div>
      <div className="rows">
        <span className="k">{t("sav_p_date")}</span>
        <span className="v">{dateText(d.created, true)}</span>
        {d.promised && (
          <>
            <span className="k">{t("sav_promised")}</span>
            <span className="v">{dateText(d.promised)}</span>
          </>
        )}
      </div>
      <Who d={d} />
      <div className="block"><span className="k">{t("sav_problem")}</span>{d.problem}</div>
      <div className="block">
        <span className="k">{t("sav_accessories")}</span>
        {d.accessories.length ? d.accessories.map((a) => (a in ACC ? t(accKey(a)) : a)).join(", ") : t("sav_none")}
      </div>
      {d.condition && <div className="block"><span className="k">{t("sav_condition")}</span>{d.condition}</div>}
      {d.has_unlock_code === 1 && <div className="small">{t("sav_p_unlock")}</div>}
      <table>
        <tbody>
          {d.estimate > 0 && (
            <tr>
              <td>{t("sav_estimate").replace(/\s*\(.*\)/, "")}</td>
              <td className="num">{money(d.estimate)}</td>
            </tr>
          )}
          <tr>
            <td>{t("sav_p_deposit")}</td>
            <td className="num">{money(deposits)}</td>
          </tr>
        </tbody>
      </table>
      <div className="small">{t("sav_p_conditions")}</div>
      <div className="sign">
        <div>{t("sav_p_sign_customer")}</div>
        <div>{t("sav_p_sign_shop")}</div>
      </div>
    </>
  );
}

const ACC = { charger: 1, cable: 1, case: 1, sim: 1, memory: 1, box: 1, earphones: 1 };

function Delivery({ d, c }: { d: SavDetail; c: Company | null }) {
  const { t, lang } = useT();
  const parts = d.parts.reduce((s, p) => s + p.total, 0);
  return (
    <>
      <Shop c={c} />
      <h1>{t("sav_delivery_title")}</h1>
      <div className="no"><bdi dir="ltr">{d.number}</bdi></div>
      <div className="rows">
        <span className="k">{t("sav_p_date")}</span>
        <span className="v">{dateText(d.created, true)}</span>
        {d.closed && (
          <>
            <span className="k">{t("sav_state_delivered")}</span>
            <span className="v">{dateText(d.closed, true)}</span>
          </>
        )}
      </div>
      <Who d={d} />
      {d.diagnosis && <div className="block"><span className="k">{t("sav_p_work")}</span>{d.diagnosis}</div>}
      <table>
        <tbody>
          {d.parts.map((p) => (
            <tr key={p.id}>
              <td>{p.qty} × {lang === "ar" && p.name_ar ? p.name_ar : p.name}</td>
              <td className="num">{d.warranty ? "" : money(p.total)}</td>
            </tr>
          ))}
          {d.labour > 0 && (
            <tr>
              <td>{t("sav_charge_labour")}</td>
              <td className="num">{d.warranty ? "" : money(d.labour)}</td>
            </tr>
          )}
          {d.warranty === 1 && (
            <tr>
              <td colSpan={2}>{t("sav_charge_warranty")}</td>
            </tr>
          )}
          <tr className="total">
            <td>{t("sav_charge_total")}</td>
            <td className="num">{money(d.warranty ? 0 : d.labour + parts)}</td>
          </tr>
          {d.payments.map((p) => (
            <tr key={p.id}>
              <td>
                {t(p.kind === "deposit" ? "sav_pay_deposit" : p.kind === "final" ? "sav_pay_final" : "sav_pay_refund")} · {t(methodKey(p.method))} ·{" "}
                {dateText(p.date)}
              </td>
              <td className="num">{money(p.amount)}</td>
            </tr>
          ))}
          <tr className="total">
            <td>{t("sav_p_rest")}</td>
            <td className="num">{money(d.charge - d.paid)}</td>
          </tr>
        </tbody>
      </table>
      {!d.warranty && d.state === "delivered" && <div className="small">{t("sav_p_repair_warranty")}</div>}
      <div className="sign">
        <div>{t("sav_p_received")}</div>
        <div>{t("sav_p_sign_shop")}</div>
      </div>
    </>
  );
}
