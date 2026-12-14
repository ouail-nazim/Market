import { FormEvent, useEffect, useState } from "react";
import { customersApi, InvoiceRow } from "../../api/customers";
import { money, useT } from "../../i18n";
import { dateText, todayIso } from "./common";
import { InvoiceForDialog, printInvoice } from "./Dialogs";
import { invoiceNumber } from "./print";

export default function Invoices({ onOpen }: { onOpen: (id: number) => void }) {
  const { t, err, lang } = useT();
  const [rows, setRows] = useState<InvoiceRow[] | null>(null);
  const [ticket, setTicket] = useState("");
  const [pick, setPick] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [version, setVersion] = useState(0);

  useEffect(() => {
    customersApi.invoices().then(setRows, (x) => setError(err(x)));
  }, [version]);

  const done = (n: string) => {
    setOk(t("cli_invoice_done", { n }));
    setTicket("");
    setVersion((v) => v + 1);
  };

  async function make(e: FormEvent) {
    e.preventDefault();
    const id = Number(ticket);
    if (!id) return;
    setError("");
    setOk("");
    try {
      done(invoiceNumber(await printInvoice(lang, id)));
    } catch (x) {
      // A ticket without a customer: choose the company to invoice.
      if (String(x) === "customer_required") setPick(id);
      else setError(err(x));
    }
  }

  return (
    <div className="cli-view">
      <form className="toolbar" onSubmit={make}>
        <input
          inputMode="numeric"
          placeholder={t("cli_ticket_number")}
          value={ticket}
          onChange={(e) => setTicket(e.target.value.replace(/\D/g, ""))}
          aria-label={t("cli_ticket_number")}
        />
        <button className="primary" type="submit" disabled={!ticket}>
          {t("cli_invoice_make")}
        </button>
      </form>
      <p className="hint">{t("cli_invoice_hint")}</p>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {rows?.length === 0 ? (
        <p className="empty">{t("cli_no_invoice")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("cli_invoice")}</th>
                <th>{t("cli_date")}</th>
                <th>{t("customer")}</th>
                <th>{t("cli_ticket")}</th>
                <th className="num">{t("total")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows?.map((r) => (
                <tr key={r.sale_id}>
                  <td className="nowrap">
                    <strong>{invoiceNumber(r)}</strong>
                    {r.credit_note && <span className="badge warn">{t("cli_credit_note")}</span>}
                  </td>
                  <td className="nowrap">{dateText(lang, r.date)}</td>
                  <td>
                    <button className="ghost small" onClick={() => onOpen(r.customer_id)}>
                      {r.customer}
                    </button>
                  </td>
                  <td>#{r.sale_id}</td>
                  <td className="num">{money(r.total)}</td>
                  <td className="actions">
                    <button className="ghost" onClick={() => printInvoice(lang, r.sale_id).catch((x) => setError(err(x)))}>
                      {t("cli_invoice_reprint")}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {pick !== null && <InvoiceForDialog saleId={pick} onClose={() => setPick(null)} onDone={(n) => (setPick(null), done(invoiceNumber({ number: n, date: todayIso() })))} />}
    </div>
  );
}
