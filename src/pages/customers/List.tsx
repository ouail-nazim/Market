import { useEffect, useState } from "react";
import { AgedReport, CustomerFilter, customersApi, CustomerRow } from "../../api/customers";
import { useAuth } from "../../auth";
import { Key, money, useT } from "../../i18n";
import { Balance, creditText, CREDIT, KindBadge, Kpi } from "./common";
import { PaymentDialog } from "./Dialogs";

const FILTERS: { id: CustomerFilter; label: Key }[] = [
  { id: "", label: "cli_filter_all" },
  { id: "debt", label: "cli_filter_debt" },
  { id: "over_limit", label: "cli_filter_over" },
  { id: "advance", label: "cli_filter_advance" },
  { id: "inactive", label: "cli_filter_inactive" },
];

export default function List({ onOpen, onNew }: { onOpen: (id: number) => void; onNew: () => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<CustomerFilter>("");
  const [rows, setRows] = useState<CustomerRow[] | null>(null);
  const [aged, setAged] = useState<AgedReport | null>(null);
  const [paying, setPaying] = useState<CustomerRow | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [version, setVersion] = useState(0);
  const credit = CREDIT.some(allowed);

  useEffect(() => {
    const id = setTimeout(() => customersApi.list(query, filter).then(setRows, (x) => setError(err(x))), 150);
    return () => clearTimeout(id);
  }, [query, filter, version]);
  useEffect(() => {
    if (credit) customersApi.aged().then(setAged, () => {});
  }, [version]);

  return (
    <div className="cli-view">
      {aged && (
        <div className="cli-kpis">
          <Kpi label={t("cli_kpi_receivable")} tone={aged.total > 0 ? "danger" : undefined}>{money(aged.total)}</Kpi>
          <Kpi label={t("cli_kpi_debtors")}>{aged.rows.length}</Kpi>
          <Kpi label={t("cli_kpi_old")} tone={aged.d60 > 0 ? "warn" : undefined}>{money(aged.d60)}</Kpi>
          <Kpi label={t("cli_kpi_advances")}>{money(aged.advances)}</Kpi>
        </div>
      )}
      <div className="toolbar">
        <input placeholder={t("cli_search")} value={query} onChange={(e) => setQuery(e.target.value)} aria-label={t("cli_search")} />
        <div className="segmented cli-wrap" role="tablist">
          {FILTERS.map((f) => (
            <button key={f.id} role="tab" aria-selected={filter === f.id} className={filter === f.id ? "active" : ""} onClick={() => setFilter(f.id)}>
              {t(f.label)}
            </button>
          ))}
        </div>
        <span className="spacer" />
        {allowed("customer.create") && (
          <button className="primary" onClick={onNew}>
            {t("cli_new")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {rows && rows.length === 0 ? (
        <p className="empty">{query || filter ? t("cli_none_found") : t("cli_none_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("phone")}</th>
                <th>{t("loyalty_card")}</th>
                <th className="num">{t("points")}</th>
                <th className="num">{t("cli_limit")}</th>
                <th className="num">{t("cli_owes")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows?.map((c) => (
                <tr key={c.id} className="cli-row" onClick={() => onOpen(c.id)}>
                  <td>
                    <strong>{c.name}</strong>
                    <KindBadge kind={c.kind} />
                    {!c.active && <span className="badge off">{t("cli_inactive")}</span>}
                    {c.over_limit && <span className="badge danger">{t("cli_over_limit")}</span>}
                  </td>
                  <td className="nowrap"><bdi dir="ltr">{c.phone}</bdi></td>
                  <td className="muted">{c.loyalty_card}</td>
                  <td className="num">{c.points}</td>
                  <td className="num muted">{creditText(t, c)}</td>
                  <td className="num">
                    <Balance value={c.balance} />
                  </td>
                  <td className="actions">
                    {c.balance > 0 && allowed("customer.payment") && (
                      <button className="ghost" onClick={(e) => (e.stopPropagation(), setPaying(c))}>
                        {t("cli_payment_do")}
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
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
