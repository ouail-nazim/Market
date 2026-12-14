import { ReactNode, useEffect, useState } from "react";
import { CashTill, SAV_METHODS, SavMethod, savApi, SavState } from "../../api/sav";
import { Key, money, useT } from "../../i18n";

export const stateKey = (s: SavState) => `sav_state_${s}` as Key;
export const methodKey = (m: string) => `till_method_${m}` as Key;
export const accKey = (a: string) => `sav_acc_${a}` as Key;

const TONE: Record<SavState, string> = {
  received: "off",
  diagnosis: "info",
  quote_sent: "warn",
  repairing: "info",
  ready: "ok",
  delivered: "done",
  cancelled: "off",
  unrepairable: "danger",
};

export function StateBadge({ state }: { state: SavState }) {
  const { t } = useT();
  return <span className={`badge sav-state ${TONE[state]}`}>{t(stateKey(state))}</span>;
}

// "2026-12-11 10:05:00" → 11/12/2026 (10:05 with the time), kept left to right in Arabic.
export function dateText(d: string | null | undefined, withTime = false) {
  if (!d) return "";
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?/.exec(d);
  if (!m) return d;
  return `⁦${m[3]}/${m[2]}/${m[1]}${withTime && m[4] ? ` ${m[4]}:${m[5]}` : ""}⁩`;
}

export const todayIso = () => new Date().toLocaleDateString("sv-SE");
export const dinars = (c: number) => (c ? String(c / 100).replace(".", ",") : "");

// A dinar amount typed by hand: null when it is not a number.
export function centimes(text: string): number | null {
  const v = text.replace(/\s/g, "").replace(",", ".");
  if (!v) return 0;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? Math.round(n * 100) : null;
}

export function Modal({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  const { t } = useT();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (e.preventDefault(), onClose());
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label={title}>
      <div className={`modal sav-modal${wide ? " wide" : ""}`}>
        <div className="sav-modal-head">
          <h2>{title}</h2>
          <button type="button" className="icon-btn" onClick={onClose} aria-label={t("cancel")}>
            ✕
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function Kpi({ label, children, tone, onClick, active }: { label: string; children: ReactNode; tone?: "danger" | "warn" | "ok"; onClick?: () => void; active?: boolean }) {
  return (
    <button type="button" className={`card sav-kpi${tone ? ` ${tone}` : ""}${active ? " active" : ""}`} onClick={onClick} disabled={!onClick}>
      <span className="muted">{label}</span>
      <strong>{children}</strong>
    </button>
  );
}

// Method of payment, and for cash the drawer that gets it (the user's own open till first).
export function PayFields({ method, onMethod, till, onTill, myName }: {
  method: SavMethod;
  onMethod: (m: SavMethod) => void;
  till: number | null;
  onTill: (s: number | null) => void;
  myName: string;
}) {
  const { t } = useT();
  const [tills, setTills] = useState<CashTill[] | null>(null);
  useEffect(() => {
    savApi.tills().then((l) => {
      setTills(l);
      const mine = l.find((x) => x.user_name === myName) ?? (l.length === 1 ? l[0] : undefined);
      if (mine) onTill(mine.session_id);
    }, () => setTills([]));
  }, []);
  return (
    <>
      <label>
        {t("sav_method")}
        <select value={method} onChange={(e) => onMethod(e.target.value as SavMethod)}>
          {SAV_METHODS.map((m) => (
            <option key={m} value={m}>
              {t(methodKey(m))}
            </option>
          ))}
        </select>
      </label>
      {method === "cash" && tills && (
        <div className="sav-cash">
          <span>{t("sav_cash_to")}</span>
          {tills.length === 0 ? (
            <span className="muted">{t("sav_no_open_till")}</span>
          ) : (
            <div className="segmented">
              {tills.map((x) => (
                <button key={x.session_id} type="button" className={x.session_id === till ? "active" : ""} onClick={() => onTill(x.session_id)}>
                  {t("sav_cash_till", { register: x.register, user: x.user_name })} · {money(x.cash)}
                </button>
              ))}
              <button type="button" className={till === null ? "active" : ""} onClick={() => onTill(null)}>
                {t("sav_cash_safe")}
              </button>
            </div>
          )}
        </div>
      )}
    </>
  );
}
