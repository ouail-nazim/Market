import { ChangeEvent, useEffect, useRef, useState } from "react";
import { dmy, LICENCE_CHANGED, LicenceEntry, licenceApi, LicenceStatus } from "../../api/licence";
import { Key, useT } from "../../i18n";
import "./licence.css";

const BADGE: Record<string, string> = { ok: "ok", reminder: "warn", trial: "warn", urgent: "danger", grace: "danger", expired: "danger" };

// Admin › Licence: what the key allows, a new key (typed or from a .lic file), the vendor's contact, the keys entered.
export default function Licence({ onChanged }: { onChanged?: () => void }) {
  const { t, err } = useT();
  // The banner of every screen follows a key entered here at once.
  const changed = () => {
    window.dispatchEvent(new Event(LICENCE_CHANGED));
    onChanged?.();
  };
  const [status, setStatus] = useState<LicenceStatus | null>(null);
  const [history, setHistory] = useState<LicenceEntry[]>([]);
  const [key, setKey] = useState("");
  const [vendor, setVendor] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const file = useRef<HTMLInputElement>(null);

  const reload = () =>
    licenceApi.get().then((r) => {
      setStatus(r.status);
      setHistory(r.history);
      setVendor(r.status.vendor_contact);
    }, (x) => setMsg({ ok: false, text: err(x) }));
  useEffect(() => {
    reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function enter() {
    setBusy(true);
    setMsg(null);
    try {
      const st = await licenceApi.enter(key);
      setMsg({ ok: true, text: t("lic_entered", { date: dmy(st.expiry) }) });
      setKey("");
      await reload();
      changed();
    } catch (x) {
      setMsg({ ok: false, text: err(x) });
    }
    setBusy(false);
  }

  async function importFile(e: ChangeEvent<HTMLInputElement>) {
    const picked = e.target.files?.[0];
    e.target.value = "";
    if (picked) setKey((await picked.text()).trim());
  }

  async function saveVendor() {
    setMsg(null);
    try {
      await licenceApi.saveVendor(vendor);
      setMsg({ ok: true, text: t("lic_vendor_saved") });
      changed();
    } catch (x) {
      setMsg({ ok: false, text: err(x) });
    }
  }

  const lic = status?.licence;
  const limit = (used: number, max: number | null | undefined) =>
    max ? t("lic_used_of", { used, max }) : t("lic_no_limit", { used });

  return (
    <div className="licence">
      {status && (
        <section className="card licence-status">
          <h3>
            {t("lic_title")}
            <span className={`badge ${BADGE[status.state] ?? ""}`}>{t(`lic_state_${status.state}` as Key)}</span>
          </h3>
          <dl className="licence-facts">
            {lic ? (
              <>
                <dt>{t("lic_client")}</dt><dd><bdi>{lic.client}</bdi></dd>
                <dt>{t("lic_shop")}</dt><dd><bdi>{lic.shop}</bdi></dd>
                <dt>{t("lic_edition")}</dt><dd><bdi>{lic.edition}</bdi></dd>
                <dt>{t("lic_number")}</dt><dd>{lic.id}</dd>
                <dt>{t("lic_validity")}</dt><dd>{t("lic_from_to", { from: dmy(lic.start), to: dmy(status.expiry) })}</dd>
              </>
            ) : (
              <><dt>{t("lic_validity")}</dt><dd>{t("lic_trial_until", { date: dmy(status.expiry) })}</dd></>
            )}
            <dt>{t("lic_days_left")}</dt><dd className={status.days_left <= 10 ? "licence-red" : ""}>{status.days_left}</dd>
            <dt>{t("lic_posts")}</dt><dd>{limit(status.posts_used, lic?.max_posts)}</dd>
            <dt>{t("lic_stores")}</dt><dd>{limit(status.stores_used, lic?.max_stores)}</dd>
          </dl>
          {status.clock_warning && <p className="msg warn">{t("lic_clock", { date: dmy(status.today) })}</p>}
        </section>
      )}

      <section className="card form licence-enter">
        <label className="licence-key">
          {t("lic_key")}
          <textarea dir="ltr" rows={3} spellCheck={false} value={key} placeholder={t("lic_key_hint")}
            onChange={(e) => setKey(e.target.value)} />
        </label>
        <div className="form-actions">
          <button className="primary" disabled={busy || !key.trim()} onClick={enter}>{t("lic_validate")}</button>
          <button className="ghost" onClick={() => file.current?.click()}>{t("lic_import")}</button>
          <input ref={file} type="file" hidden accept=".lic,.txt,text/plain" onChange={importFile} />
        </div>
      </section>

      {msg && <p className={`msg ${msg.ok ? "ok" : "error"}`} role="status">{msg.text}</p>}

      <section className="card form">
        <label>
          {t("lic_vendor")}
          <input value={vendor} placeholder={t("lic_vendor_hint")} onChange={(e) => setVendor(e.target.value)} />
        </label>
        <div className="form-actions">
          <button disabled={vendor === (status?.vendor_contact ?? "")} onClick={saveVendor}>{t("save")}</button>
        </div>
      </section>

      <h3>{t("lic_history")}</h3>
      {history.length === 0 ? (
        <p className="empty">{t("lic_history_none")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("lic_entered_on")}</th>
                <th>{t("lic_entered_by")}</th>
                <th className="num">{t("lic_number")}</th>
                <th>{t("lic_client")}</th>
                <th>{t("lic_shop")}</th>
                <th>{t("lic_validity")}</th>
                <th className="num">{t("lic_posts")}</th>
              </tr>
            </thead>
            <tbody>
              {history.map((h, i) => (
                <tr key={i}>
                  <td className="nowrap">{dmy(h.entered)} {h.entered.slice(11, 16)}</td>
                  <td><bdi>{h.entered_by ?? ""}</bdi></td>
                  <td className="num">{h.licence_id}</td>
                  <td><bdi>{h.client}</bdi></td>
                  <td><bdi>{h.shop}</bdi></td>
                  <td className="nowrap">{t("lic_from_to", { from: dmy(h.start), to: dmy(h.expiry) })}</td>
                  <td className="num">{h.max_posts ?? "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
