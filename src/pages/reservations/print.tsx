import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { api, Company } from "../../api";
import { ResDetail, reservationApi, ResSettings } from "../../api/reservation";
import { Lang, LangContext, money, useT } from "../../i18n";
import { dateText, lineName, methodKey, qtyText } from "./common";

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
.rows { display: grid; grid-template-columns: ${paper === "a5" ? "34% 66%" : "40% 60%"}; gap: 2px 6px; margin: 6px 0; }
.rows .k { color: var(--soft); }
.rows .v { font-weight: 600; overflow-wrap: anywhere; }
table { width: 100%; border-collapse: collapse; margin: 6px 0; font: inherit; }
td, th { padding: 2px 3px; border-bottom: 1px solid var(--line); text-align: start; vertical-align: top; }
.num { text-align: end; white-space: nowrap; font-variant-numeric: tabular-nums; }
.total td { font-weight: 800; border-top: 2px solid var(--ink); border-bottom: none; }
.small { font-size: 7.5pt; color: var(--soft); margin-top: 8px; }
.cond { font-size: 8pt; border: 1px solid var(--line); border-radius: 4px; padding: 5px 7px; margin-top: 8px; }
.cond ul { margin: 2px 0 0; padding-inline-start: 14px; }
.sign { display: flex; gap: 10px; margin-top: 14px; }
.sign div { flex: 1; border-top: 1px solid var(--ink); padding-top: 3px; min-height: ${paper === "a5" ? "60px" : "46px"}; font-size: 8pt; }
`;

export async function printReservation(lang: Lang, paper: Paper, d: ResDetail) {
  const [company, settings] = await Promise.all([
    api.getCompany().catch(() => null as Company | null),
    reservationApi.settings().catch(() => null as ResSettings | null),
  ]);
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
        <Receipt d={d} c={company} s={settings} />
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

function Receipt({ d, c, s }: { d: ResDetail; c: Company | null; s: ResSettings | null }) {
  const { t, lang } = useT();
  const open = d.state === "pending" || d.state === "ready";
  return (
    <>
      {c && (
        <div className="shop">
          <strong>{c.name}</strong>
          {c.address && <div>{c.address}</div>}
          {c.phone && <div><bdi dir="ltr">{c.phone}</bdi></div>}
        </div>
      )}
      <h1>{t("res_p_title")}</h1>
      <div className="no"><bdi dir="ltr">{d.number}</bdi></div>
      <div className="rows">
        <span className="k">{t("res_created")}</span>
        <span className="v">{dateText(d.created, true)}</span>
        <span className="k">{t("res_customer")}</span>
        <span className="v">{d.customer_name}</span>
        {d.customer_phone && (
          <>
            <span className="k">{t("res_customer_phone")}</span>
            <span className="v"><bdi dir="ltr">{d.customer_phone}</bdi></span>
          </>
        )}
        {d.pickup_date && (
          <>
            <span className="k">{t("res_pickup_date")}</span>
            <span className="v">{dateText(d.pickup_date)}</span>
          </>
        )}
        <span className="k">{t("res_hold_until")}</span>
        <span className="v">{dateText(d.hold_until)}</span>
        {!open && (
          <>
            <span className="k">{t("res_state")}</span>
            <span className="v">{t(`res_state_${d.state}`)}</span>
          </>
        )}
      </div>
      <table>
        <tbody>
          {d.lines.map((l) => (
            <tr key={l.id}>
              <td>{qtyText(l.qty)} × {lineName(lang, l)}</td>
              <td className="num">{money(l.total)}</td>
            </tr>
          ))}
          <tr className="total">
            <td>{t("res_total")}</td>
            <td className="num">{money(d.total)}</td>
          </tr>
          {d.payments.map((p) => (
            <tr key={p.id}>
              <td>{t(p.kind === "deposit" ? "res_pay_deposit" : "res_pay_refund")} · {t(methodKey(p.method))} · {dateText(p.date)}</td>
              <td className="num">{money(p.amount)}</td>
            </tr>
          ))}
          {open && (
            <tr className="total">
              <td>{t("res_rest")}</td>
              <td className="num">{money(d.total - d.paid)}</td>
            </tr>
          )}
        </tbody>
      </table>
      {open && (
        <div className="cond">
          <strong>{t("res_p_conditions")}</strong>
          <ul>
            <li>{t("res_p_cond_hold", { d: dateText(d.hold_until) })}</li>
            <li>{t(s?.expired_deposit === "keep" ? "res_p_cond_keep" : "res_p_cond_refund")}</li>
            <li>{t("res_p_cond_price")}</li>
            <li>{t("res_p_cond_receipt")}</li>
          </ul>
        </div>
      )}
      <div className="sign">
        <div>{t("res_p_sign_customer")}</div>
        <div>{t("res_p_sign_shop")}</div>
      </div>
    </>
  );
}
