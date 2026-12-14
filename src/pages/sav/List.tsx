import { useEffect, useState } from "react";
import { SAV_STATES, savApi, SavFilter, SavKpis, SavRow } from "../../api/sav";
import { useAuth } from "../../auth";
import { money, useT } from "../../i18n";
import { dateText, Kpi, StateBadge, stateKey } from "./common";

export default function List({ onOpen, onNew }: { onOpen: (id: number) => void; onNew: () => void }) {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [filter, setFilter] = useState<SavFilter>({ query: "", state: "open", technician_id: null, late: false });
  const [rows, setRows] = useState<SavRow[] | null>(null);
  const [kpis, setKpis] = useState<SavKpis | null>(null);
  const [techs, setTechs] = useState<{ id: number; name: string }[]>([]);
  const [error, setError] = useState("");
  const set = (p: Partial<SavFilter>) => setFilter({ ...filter, ...p });

  useEffect(() => {
    savApi.kpis().then(setKpis, () => {});
    savApi.technicians().then(setTechs, () => {});
  }, []);
  useEffect(() => {
    const id = setTimeout(() => savApi.list(filter).then((r) => (setRows(r), setError("")), (x) => setError(err(x))), 150);
    return () => clearTimeout(id);
  }, [filter]);

  const filtered = filter.query || filter.state !== "open" || filter.technician_id || filter.late;
  return (
    <div className="sav-view">
      {kpis && (
        <div className="sav-kpis">
          <Kpi label={t("sav_kpi_open")} active={filter.state === "open" && !filter.late} onClick={() => set({ state: "open", late: false })}>
            {kpis.open}
          </Kpi>
          <Kpi label={t("sav_kpi_late")} tone={kpis.late ? "danger" : undefined} active={filter.late} onClick={() => set({ state: "open", late: true })}>
            {kpis.late}
          </Kpi>
          <Kpi label={t("sav_kpi_ready")} tone={kpis.ready ? "warn" : undefined} active={filter.state === "ready"} onClick={() => set({ state: "ready", late: false })}>
            {kpis.ready}
          </Kpi>
          <Kpi label={t("sav_kpi_revenue")} tone="ok">{money(kpis.revenue)}</Kpi>
        </div>
      )}
      <div className="toolbar">
        <input placeholder={t("sav_search")} aria-label={t("sav_search")} value={filter.query} onChange={(e) => set({ query: e.target.value })} />
        <select aria-label={t("sav_state")} value={filter.state} onChange={(e) => set({ state: e.target.value as SavFilter["state"] })}>
          <option value="open">{t("sav_filter_open")}</option>
          <option value="">{t("sav_filter_all")}</option>
          {SAV_STATES.map((s) => (
            <option key={s} value={s}>
              {t(stateKey(s))}
            </option>
          ))}
        </select>
        <select
          aria-label={t("sav_technician")}
          value={filter.technician_id ?? ""}
          onChange={(e) => set({ technician_id: e.target.value ? Number(e.target.value) : null })}
        >
          <option value="">{t("sav_all_technicians")}</option>
          {techs.map((u) => (
            <option key={u.id} value={u.id}>
              {u.name}
            </option>
          ))}
        </select>
        <label className="sav-check">
          <input type="checkbox" checked={filter.late} onChange={(e) => set({ late: e.target.checked })} />
          {t("sav_filter_late")}
        </label>
        <span className="spacer" />
        {allowed("sav.edit") && (
          <button className="primary" onClick={onNew}>
            {t("sav_new")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {rows && rows.length === 0 ? (
        <p className="empty">{filtered ? t("sav_none_found") : t("sav_none_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table sav-table">
            <thead>
              <tr>
                <th>{t("sav_number")}</th>
                <th>{t("sav_customer")}</th>
                <th className="sav-col-wide">{t("sav_device")}</th>
                <th className="sav-col-wide">{t("sav_state")}</th>
                <th className="sav-col-tech">{t("sav_technician")}</th>
                <th className="sav-col-wide">{t("sav_promised")}</th>
                <th className="num">{t("sav_due")}</th>
              </tr>
            </thead>
            <tbody>
              {rows?.map((r) => (
                <tr key={r.id} className="sav-row" onClick={() => onOpen(r.id)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && onOpen(r.id)}>
                  <td className="nowrap">
                    <strong><bdi dir="ltr">{r.number}</bdi></strong>
                    <div className="muted sav-small">{dateText(r.created)}</div>
                    <div className="sav-phone-only">
                      <StateBadge state={r.state} />
                      {r.late === 1 && <span className="badge danger">{t("sav_late")}</span>}
                    </div>
                  </td>
                  <td>
                    {r.customer_name}
                    {r.customer_phone && <div className="muted sav-small"><bdi dir="ltr">{r.customer_phone}</bdi></div>}
                    <div className="sav-phone-only sav-small">{r.device || r.imei}</div>
                  </td>
                  <td className="sav-col-wide">
                    {r.device || <bdi dir="ltr">{r.imei}</bdi>}
                    {r.warranty === 1 && <span className="badge ok">{t("sav_warranty_badge")}</span>}
                    <div className="muted sav-small sav-clip">{r.problem}</div>
                  </td>
                  <td className="sav-col-wide">
                    <StateBadge state={r.state} />
                    {r.late === 1 && <span className="badge danger">{t("sav_late")}</span>}
                  </td>
                  <td className="muted sav-col-tech">{r.technician}</td>
                  <td className="nowrap sav-col-wide">{dateText(r.promised)}</td>
                  <td className="num">{r.state === "cancelled" ? "" : money(r.charge - r.paid)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
