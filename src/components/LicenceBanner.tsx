import { developerContact } from "../developer";
import { useCallback, useEffect, useRef, useState } from "react";
import { dmy, LICENCE_CHANGED, LicenceSummary, licenceApi, SCREENS_VERSION, ServerInfo } from "../api/licence";
import { useAuth } from "../auth";
import { useT } from "../i18n";
import Licence from "../pages/licence/Licence";
import "../pages/licence/licence.css";

type Tone = "info" | "warn" | "red";

function message(t: ReturnType<typeof useT>["t"], l: LicenceSummary): { text: string; tone: Tone; contact: boolean } | null {
  const date = dmy(l.expiry);
  switch (l.state) {
    case "trial":
      return { text: t("lic_trial", { n: l.days_left, date }), tone: l.days_left <= 10 ? "red" : "info", contact: false };
    case "reminder":
    case "urgent":
      return {
        text: l.days_left <= 1 ? t("lic_expires_today", { date }) : t("lic_expires_in", { n: l.days_left, date }),
        tone: l.state === "urgent" ? "red" : "warn",
        contact: true,
      };
    case "grace":
      return { text: t("lic_grace", { date, end: dmy(l.grace_end) }), tone: "red", contact: true };
    case "expired":
      return { text: t(l.mode === "trial" ? "lic_trial_expired" : "lic_expired"), tone: "red", contact: true };
    default:
      return null;
  }
}

// On every screen, the till included: the licence reminders (from 30 days before the end, red in the last 10 days,
// in the grace period and after) and the version check of this post against the server.
// Admins get a dialog at login with "Entrer une nouvelle clé".
export default function LicenceBanner() {
  const { t } = useT();
  const { can, logout } = useAuth();
  const admin = can("admin.settings");
  const [info, setInfo] = useState<ServerInfo | null>(null);
  const [dialog, setDialog] = useState<"ask" | "enter" | null>(null);
  const [hidden, setHidden] = useState(false);
  const asked = useRef(false);

  const load = useCallback(() => licenceApi.serverInfo().then(setInfo, () => {}), []);
  useEffect(() => {
    load();
    const timer = setInterval(load, 5 * 60 * 1000);
    window.addEventListener(LICENCE_CHANGED, load);
    return () => {
      clearInterval(timer);
      window.removeEventListener(LICENCE_CHANGED, load);
    };
  }, [load]);

  useEffect(() => {
    if (!info || asked.current) return;
    asked.current = true;
    if (admin && info.licence.state !== "ok") setDialog("ask");
  }, [info, admin]);

  if (!info) return null;

  if (info.version !== SCREENS_VERSION) {
    return (
      <div className="modal-backdrop" role="alertdialog" aria-modal="true" aria-labelledby="lic-update-title">
        <div className="card modal licence-update">
          <h2 id="lic-update-title">{t("lic_update_title")}</h2>
          <p>{t("lic_update_needed", { mine: SCREENS_VERSION, server: info.version })}</p>
          <p className="muted">{t("lic_update_help")}</p>
          <div className="modal-actions">
            <button onClick={logout}>{t("logout")}</button>
          </div>
        </div>
      </div>
    );
  }

  const l = info.licence;
  const m = message(t, l);
  const vendor = l.vendor_contact || developerContact();
  const contact = vendor ? <>{t("lic_contact")} <bdi dir="ltr">{vendor}</bdi></> : t("lic_contact_none");
  const closeEnter = () => {
    setDialog(null);
    load();
  };

  return (
    <>
      {l.clock_warning && (
        <div className="licence-banner red" role="alert">{t("lic_clock_short")}</div>
      )}
      {m && !(hidden && m.tone !== "red") && (
        <div className={`licence-banner ${m.tone}`} role={m.tone === "red" ? "alert" : "status"}>
          <span>{m.text}{m.contact && <> {contact}</>}</span>
          {admin && <button className="ghost" onClick={() => setDialog("enter")}>{t("lic_enter")}</button>}
          {m.tone !== "red" && <button className="ghost" aria-label={t("lic_later")} onClick={() => setHidden(true)}>×</button>}
        </div>
      )}
      {dialog === "ask" && m && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="lic-ask-title" onClick={() => setDialog(null)}>
          <div className="card modal" onClick={(e) => e.stopPropagation()}>
            <h2 id="lic-ask-title">{t("lic_title")}</h2>
            <p>{m.text}</p>
            {m.contact && <p>{contact}</p>}
            <div className="modal-actions">
              <button className="ghost" onClick={() => setDialog(null)}>{t("lic_later")}</button>
              <button className="primary" onClick={() => setDialog("enter")}>{t("lic_enter")}</button>
            </div>
          </div>
        </div>
      )}
      {dialog === "enter" && (
        <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label={t("lic_title")} onClick={closeEnter}>
          <div className="card modal licence-dialog" onClick={(e) => e.stopPropagation()}>
            <Licence onChanged={load} />
            <div className="modal-actions">
              <button onClick={closeEnter}>{t("lic_close")}</button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
