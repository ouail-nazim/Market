import { useEffect, useState } from "react";
import { AgedReport, customersApi, ReminderRow } from "../../api/customers";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { dateText, Kpi } from "./common";
import { PaymentDialog } from "./Dialogs";
import { AgedPaper, company, printPaper } from "./print";

type View = "aged" | "reminders";

// The notebook as a whole: who owes what and since when, and who to call.
export default function Credit({ onOpen }: { onOpen: (id: number) => void }) {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [view, setView] = useState<View>("reminders");
  const [aged, setAged] = useState<AgedReport | null>(null);
  const [reminders, setReminders] = useState<{ days: number; rows: ReminderRow[] } | null>(null);
  const [paying, setPaying] = useState<{ id: number; name: string; balance: number } | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [version, setVersion] = useState(0);

  useEffect(() => {
    customersApi.aged().then(setAged, (x) => setError(err(x)));
    customersApi.reminders().then(setReminders, (x) => setError(err(x)));
  }, [version]);

  async function remind(id: number) {
    try {
      await customersApi.remind(id);
      setVersion((v) => v + 1);
    } catch (x) {
      setError(err(x));
    }
  }

  const payButton = (c: { id: number; name: string; balance: number }) =>
    allowed("customer.payment") && (
      <button className="ghost" onClick={(e) => (e.stopPropagation(), setPaying(c))}>
        {t("cli_payment_do")}
      </button>
    );

  return (
    <div className="cli-view">
      {aged && (
        <div className="cli-kpis">
          <Kpi label={t("cli_kpi_receivable")} tone={aged.total ? "danger" : undefined}>{money(aged.total)}</Kpi>
          <Kpi label={t("cli_d0_30")}>{money(aged.d0_30)}</Kpi>
          <Kpi label={t("cli_d31_60")} tone={aged.d31_60 ? "warn" : undefined}>{money(aged.d31_60)}</Kpi>
          <Kpi label={t("cli_d60")} tone={aged.d60 ? "danger" : undefined}>{money(aged.d60)}</Kpi>
        </div>
      )}
      <div className="toolbar">
        <div className="segmented" role="tablist">
          <button role="tab" aria-selected={view === "reminders"} className={view === "reminders" ? "active" : ""} onClick={() => setView("reminders")}>
            {t("cli_view_reminders")}
            {reminders && reminders.rows.length > 0 && <span className="badge danger">{reminders.rows.length}</span>}
          </button>
          <button role="tab" aria-selected={view === "aged"} className={view === "aged" ? "active" : ""} onClick={() => setView("aged")}>
            {t("cli_view_aged")}
          </button>
        </div>
        <span className="spacer" />
        {view === "aged" && aged && aged.rows.length > 0 && (
          <button onClick={async () => printPaper(lang, <AgedPaper r={aged} c={await company()} />)}>{t("cli_print_list")}</button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      {view === "reminders" && reminders && (
        <>
          <p className="hint">{t("cli_reminders_hint", { n: reminders.days })}</p>
          {reminders.rows.length === 0 ? (
            <p className="empty">{t("cli_reminders_none")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("customer")}</th>
                    <th>{t("phone")}</th>
                    <th>{t("cli_why")}</th>
                    <th>{t("cli_last_payment")}</th>
                    <th>{t("cli_reminded")}</th>
                    <th className="num">{t("cli_owes")}</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {reminders.rows.map((r) => (
                    <tr key={r.customer.id} className="cli-row" onClick={() => onOpen(r.customer.id)}>
                      <td>
                        <strong>{r.customer.name}</strong>
                      </td>
                      <td className="nowrap">{r.customer.phone && <a href={`tel:${r.customer.phone.replace(/\s/g, "")}`} onClick={(e) => e.stopPropagation()} dir="ltr">{r.customer.phone}</a>}</td>
                      <td>
                        {r.over_limit && <span className="badge danger">{t("cli_over_limit")}</span>}
                        {r.late && <span className="badge warn">{t("cli_old_debt", { n: r.customer.oldest_days })}</span>}
                      </td>
                      <td className="muted nowrap">
                        {r.customer.last_payment ? t("cli_days_ago", { n: r.since_payment ?? 0 }) : t("cli_never")}
                      </td>
                      <td className="muted nowrap">
                        {r.reminded_days === null ? "" : r.reminded_days === 0 ? t("cli_today") : t("cli_days_ago", { n: r.reminded_days })}
                      </td>
                      <td className="num">
                        <strong className="cli-debt">{money(r.customer.balance)}</strong>
                      </td>
                      <td className="actions">
                        {r.reminded_days !== 0 && (
                          <button className="ghost" onClick={(e) => (e.stopPropagation(), remind(r.customer.id))}>
                            {t("cli_mark_reminded")}
                          </button>
                        )}
                        {payButton(r.customer)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}

      {view === "aged" && aged && (
        aged.rows.length === 0 ? (
          <p className="empty">{t("cli_nobody_owes")}</p>
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("customer")}</th>
                  <th>{t("phone")}</th>
                  <th className="num">{t("cli_d0_30")}</th>
                  <th className="num">{t("cli_d31_60")}</th>
                  <th className="num">{t("cli_d60")}</th>
                  <th className="num">{t("cli_owes")}</th>
                  <th>{t("cli_last_payment")}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {aged.rows.map((a) => (
                  <tr key={a.id} className="cli-row" onClick={() => onOpen(a.id)}>
                    <td>
                      <strong>{a.name}</strong>
                      {(!a.credit_allowed || (a.credit_limit > 0 && a.balance > a.credit_limit)) && (
                        <span className="badge danger">{t("cli_over_limit")}</span>
                      )}
                    </td>
                    <td className="nowrap"><bdi dir="ltr">{a.phone}</bdi></td>
                    <td className="num">{a.d0_30 ? money(a.d0_30) : ""}</td>
                    <td className="num">{a.d31_60 ? money(a.d31_60) : ""}</td>
                    <td className={`num${a.d60 ? " cli-debt" : ""}`}>{a.d60 ? money(a.d60) : ""}</td>
                    <td className="num">
                      <strong>{money(a.balance)}</strong>
                    </td>
                    <td className="muted nowrap">{a.last_payment ? dateText(lang, a.last_payment) : t("cli_never")}</td>
                    <td className="actions">{payButton(a)}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <td colSpan={2}>{t("total")}</td>
                  <td className="num">{money(aged.d0_30)}</td>
                  <td className="num">{money(aged.d31_60)}</td>
                  <td className="num">{money(aged.d60)}</td>
                  <td className="num">{money(aged.total)}</td>
                  <td colSpan={2} />
                </tr>
              </tfoot>
            </table>
          </div>
        )
      )}
      {paying && (
        <PaymentDialog
          c={paying}
          onClose={() => setPaying(null)}
          onDone={() => {
            setOk(t("cli_payment_saved", { name: paying.name }));
            setPaying(null);
            setVersion((v) => v + 1);
          }}
        />
      )}
    </div>
  );
}
