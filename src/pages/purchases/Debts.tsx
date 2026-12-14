import { useEffect, useState } from "react";
import { Aged, Payment, purchaseApi, Summary, SupplierRow } from "../../api/purchase";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { BalanceText, cancelledText, Kpis, PaymentDialog, termsText } from "./common";
import SupplierSheet, { PaymentTable } from "./SupplierSheet";

// What we owe, supplier by supplier (largest first), and the last payments.
export default function Debts() {
  const { t, err, lang } = useT();
  const { allowed } = useAuth();
  const [summary, setSummary] = useState<Summary | null>(null);
  const [owed, setOwed] = useState<SupplierRow[]>([]);
  const [payments, setPayments] = useState<Payment[]>([]);
  const [aged, setAged] = useState<Aged | null>(null);
  const [paying, setPaying] = useState<SupplierRow | null>(null);
  const [open, setOpen] = useState<{ id: number; tab: "statement" | "info" } | null>(null);
  const [msg, setMsg] = useState("");
  const [error, setError] = useState("");
  const [version, setVersion] = useState(0);

  useEffect(() => {
    if (open !== null) return;
    purchaseApi.summary().then(setSummary, () => {});
    purchaseApi.suppliers("", true).then(
      (l) => setOwed(l.filter((s) => s.balance !== 0).sort((a, b) => b.overdue - a.overdue || b.balance - a.balance)),
      (x) => setError(err(x)),
    );
    purchaseApi.payments(null).then((l) => setPayments(l.slice(0, 50)), () => {});
    purchaseApi.aged().then(setAged, () => {});
  }, [open, version]);

  if (open !== null)
    return <SupplierSheet id={open.id} initialTab={open.tab} onBack={() => setOpen(null)} onCreated={() => {}} />;

  return (
    <>
      <Kpis s={summary} />
      {msg && <p className="msg ok">{msg}</p>}
      {error && <p className="msg error">{error}</p>}
      <h3 className="pur-section-title">{t("pur_debts_by_supplier")}</h3>
      {owed.length === 0 ? (
        <p className="empty">{t("pur_no_debt")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("pur_supplier")}</th>
                <th className="num">{t("pur_balance")}</th>
                <th className="num">{t("pur_overdue")}</th>
                <th>{t("pur_terms")}</th>
                <th>{t("phone")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {owed.map((s) => (
                <tr key={s.id}>
                  <td>
                    <strong>{s.name}</strong>
                    {s.contact && <span className="sub">{s.contact}</span>}
                  </td>
                  <td className="num"><BalanceText value={s.balance} /></td>
                  <td className="num">{s.overdue > 0 ? <BalanceText value={s.overdue} /> : ""}</td>
                  <td className="nowrap">{termsText(t, s.payment_days)}</td>
                  <td className="nowrap"><bdi dir="ltr">{s.phone}</bdi></td>
                  <td className="actions">
                    <button className="ghost" onClick={() => setOpen({ id: s.id, tab: "statement" })}>{t("pur_statement")}</button>
                    {allowed("purchase.pay") && s.balance > 0 && (
                      <button className="primary" onClick={() => setPaying(s)}>{t("pur_pay")}</button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {aged && aged.rows.length > 0 && (
        <>
          <h3 className="pur-section-title">{t("pur_aged_title")}</h3>
          <p className="hint">{t("pur_aged_hint")}</p>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>{t("pur_supplier")}</th>
                  <th className="num">{t("pur_balance")}</th>
                  <th className="num">{t("pur_aged_0_30")}</th>
                  <th className="num">{t("pur_aged_31_60")}</th>
                  <th className="num">{t("pur_aged_61_90")}</th>
                  <th className="num">{t("pur_aged_90")}</th>
                  <th className="num">{t("pur_aged_oldest")}</th>
                </tr>
              </thead>
              <tbody>
                {aged.rows.map((a) => (
                  <tr key={a.id} className="clickable" onClick={() => setOpen({ id: a.id, tab: "statement" })}>
                    <td><strong>{a.name}</strong></td>
                    <td className="num">{money(a.balance)}</td>
                    <td className="num">{a.d0_30 ? money(a.d0_30) : ""}</td>
                    <td className="num">{a.d31_60 ? money(a.d31_60) : ""}</td>
                    <td className="num warn">{a.d61_90 ? money(a.d61_90) : ""}</td>
                    <td className="num debt">{a.d90 ? money(a.d90) : ""}</td>
                    <td className="num nowrap">{t("pur_days_short", { n: a.oldest_days })}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <th>{t("total")}</th>
                  <th className="num">{money(aged.total)}</th>
                  <th className="num">{money(aged.d0_30)}</th>
                  <th className="num">{money(aged.d31_60)}</th>
                  <th className="num">{money(aged.d61_90)}</th>
                  <th className="num">{money(aged.d90)}</th>
                  <th></th>
                </tr>
              </tfoot>
            </table>
          </div>
        </>
      )}
      <h3 className="pur-section-title">{t("pur_recent_payments")}</h3>
      <PaymentTable
        list={payments}
        withSupplier
        canCancel={allowed("purchase.pay")}
        onCancel={(p) =>
          window.confirm(t("pur_confirm_cancel_payment")) &&
          purchaseApi.cancelPayment(p.id).then((r) => { setMsg(cancelledText(t, r)); setVersion((v) => v + 1); }, (x) => setError(err(x)))
        }
        lang={lang}
      />
      {paying && (
        <PaymentDialog
          supplierId={paying.id}
          supplierName={paying.name}
          balance={paying.balance}
          onClose={() => setPaying(null)}
          onDone={() => {
            setPaying(null);
            setMsg(t("pur_payment_saved"));
            setVersion((v) => v + 1);
          }}
        />
      )}
    </>
  );
}
