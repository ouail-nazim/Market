import { FormEvent, useEffect, useState } from "react";
import { RES_STATES, reservationApi, ResFilter, ResKpis, ResRow, ResSettings } from "../../api/reservation";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { dateText, Kpi, Modal, StateBadge, stateKey } from "./common";

export default function List({ onOpen, onNew }: { onOpen: (id: number) => void; onNew: () => void }) {
  const { t, err } = useT();
  const { allowed, can } = useAuth();
  const [filter, setFilter] = useState<ResFilter>({ query: "", state: "open" });
  const [rows, setRows] = useState<ResRow[] | null>(null);
  const [kpis, setKpis] = useState<ResKpis | null>(null);
  const [settings, setSettings] = useState(false);
  const [error, setError] = useState("");
  const set = (p: Partial<ResFilter>) => setFilter({ ...filter, ...p });

  useEffect(() => {
    reservationApi.kpis().then(setKpis, () => {});
  }, []);
  useEffect(() => {
    const id = setTimeout(() => reservationApi.list(filter).then((r) => (setRows(r), setError("")), (x) => setError(err(x))), 150);
    return () => clearTimeout(id);
  }, [filter]);

  const filtered = filter.query || filter.state !== "open";
  return (
    <div className="res-view">
      {kpis && (
        <div className="res-kpis">
          <Kpi label={t("res_kpi_pending")} active={filter.state === "open"} onClick={() => set({ state: "open" })}>
            {kpis.pending}
          </Kpi>
          <Kpi label={t("res_kpi_today")} tone={kpis.today ? "warn" : undefined} active={filter.state === "today"} onClick={() => set({ state: "today" })}>
            {kpis.today}
          </Kpi>
          <Kpi label={t("res_kpi_expired")} tone={kpis.expired ? "danger" : undefined} active={filter.state === "expired"} onClick={() => set({ state: "expired" })}>
            {kpis.expired}
          </Kpi>
          <Kpi label={t("res_kpi_deposits")} tone="ok">{money(kpis.deposits)}</Kpi>
        </div>
      )}
      <div className="toolbar">
        <input placeholder={t("res_search")} aria-label={t("res_search")} value={filter.query} onChange={(e) => set({ query: e.target.value })} />
        <select aria-label={t("res_state")} value={filter.state} onChange={(e) => set({ state: e.target.value as ResFilter["state"] })}>
          <option value="open">{t("res_filter_open")}</option>
          <option value="today">{t("res_filter_today")}</option>
          <option value="expired">{t("res_filter_expired")}</option>
          <option value="">{t("res_filter_all")}</option>
          {RES_STATES.map((s) => (
            <option key={s} value={s}>
              {t(stateKey(s))}
            </option>
          ))}
        </select>
        <span className="spacer" />
        {can("admin.settings") && (
          <button className="ghost" onClick={() => setSettings(true)}>
            {t("res_settings")}
          </button>
        )}
        {allowed("reservation.edit") && (
          <button className="primary" onClick={onNew}>
            {t("res_new")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {rows && rows.length === 0 ? (
        <p className="empty">{filtered ? t("res_none_found") : t("res_none_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table res-table">
            <thead>
              <tr>
                <th>{t("res_number")}</th>
                <th>{t("res_customer")}</th>
                <th className="res-col-wide">{t("res_items")}</th>
                <th className="res-col-wide">{t("res_state")}</th>
                <th className="res-col-wide">{t("res_pickup")}</th>
                <th className="num res-col-wide">{t("res_deposit")}</th>
                <th className="num">{t("res_rest")}</th>
              </tr>
            </thead>
            <tbody>
              {rows?.map((r) => {
                const open = r.state === "pending" || r.state === "ready";
                return (
                  <tr key={r.id} className="res-row" onClick={() => onOpen(r.id)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && onOpen(r.id)}>
                    <td className="nowrap">
                      <strong><bdi dir="ltr">{r.number}</bdi></strong>
                      <div className="muted res-small">{dateText(r.created)}</div>
                      <div className="res-phone-only">
                        <StateBadge state={r.state} expired={r.expired} />
                      </div>
                    </td>
                    <td>
                      {r.customer_name}
                      {r.customer_phone && <div className="muted res-small"><bdi dir="ltr">{r.customer_phone}</bdi></div>}
                      <div className="res-phone-only res-small">{r.items}</div>
                      {r.pickup_date && <div className="res-phone-only muted res-small">{t("res_pickup")} : {dateText(r.pickup_date)}</div>}
                    </td>
                    <td className="res-col-wide res-items">{r.items}</td>
                    <td className="res-col-wide">
                      <StateBadge state={r.state} expired={r.expired} />
                    </td>
                    <td className="nowrap res-col-wide">
                      {dateText(r.pickup_date) || "—"}
                      {open && <div className="muted res-small">{t("res_hold_short", { d: dateText(r.hold_until) })}</div>}
                    </td>
                    <td className="num res-col-wide">{money(r.paid)}</td>
                    <td className="num">{open ? money(r.total - r.paid) : ""}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {settings && <SettingsDialog onClose={() => setSettings(false)} />}
    </div>
  );
}

function SettingsDialog({ onClose }: { onClose: () => void }) {
  const { t, err } = useT();
  const [s, setS] = useState<ResSettings | null>(null);
  const [days, setDays] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    reservationApi.settings().then((x) => (setS(x), setDays(String(x.hold_days))), (x) => setError(err(x)));
  }, []);
  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!s) return;
    try {
      await reservationApi.saveSettings({ ...s, hold_days: Number(days) });
      onClose();
    } catch (x) {
      setError(err(x));
    }
  }
  return (
    <Modal title={t("res_settings")} onClose={onClose}>
      <form className="modal-form res-dialog" onSubmit={submit}>
        {s && (
          <>
            <label>
              {t("res_settings_days")}
              <input autoFocus inputMode="numeric" value={days} onChange={(e) => setDays(e.target.value)} />
            </label>
            <label>
              {t("res_settings_expired")}
              <select value={s.expired_deposit} onChange={(e) => setS({ ...s, expired_deposit: e.target.value as ResSettings["expired_deposit"] })}>
                <option value="refund">{t("res_settings_refund")}</option>
                <option value="keep">{t("res_settings_keep")}</option>
              </select>
            </label>
            <p className="muted res-small">{t("res_settings_hint")}</p>
          </>
        )}
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={!s}>{t("save")}</button>
        </div>
      </form>
    </Modal>
  );
}
