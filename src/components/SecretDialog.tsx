import { FormEvent, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { useT } from "../i18n";

// The signed-in user changes their own password or PIN; the current one is asked first.
export default function SecretDialog({ kind, onClose }: { kind: "password" | "pin"; onClose: () => void }) {
  const { t, err } = useT();
  const [old, setOld] = useState("");
  const [secret, setSecret] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState(false);
  const [busy, setBusy] = useState(false);
  const first = useRef<HTMLInputElement>(null);
  const pin = kind === "pin";

  useEffect(() => {
    first.current?.focus();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (pin && !/^\d{4,6}$/.test(secret)) return setError(t("me_pin_short"));
    if (!pin && secret.length < 6) return setError(t("me_password_short"));
    if (secret !== confirm) return setError(t(pin ? "me_pins_differ" : "passwords_differ"));
    setBusy(true);
    try {
      await api.changeMySecret(kind, old, secret);
      setDone(true);
      setError("");
    } catch (x) {
      setError(err(x));
    }
    setBusy(false);
  }

  const digits = (v: string) => (pin ? v.replace(/\D/g, "").slice(0, 6) : v);
  const secretProps = pin
    ? { inputMode: "numeric" as const, maxLength: 6, autoComplete: "off" }
    : { autoComplete: "new-password" };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="secret-title">
      <form className="card modal modal-form" onSubmit={submit}>
        <h2 id="secret-title">{t(pin ? "me_change_pin" : "me_change_password")}</h2>
        {done ? (
          <>
            <p className="msg ok">{t(pin ? "me_pin_changed" : "me_password_changed")}</p>
            <div className="modal-actions">
              <button type="button" className="primary" autoFocus onClick={onClose}>
                {t("till_ok")}
              </button>
            </div>
          </>
        ) : (
          <>
            <label>
              {t(pin ? "me_old_pin" : "me_old_password")}
              <input ref={first} type="password" required autoComplete="current-password" value={old}
                onChange={(e) => (setOld(e.target.value), setError(""))} />
              <span className="hint">{t(pin ? "me_old_pin_hint" : "me_old_password_hint")}</span>
            </label>
            <label>
              {t(pin ? "me_new_pin" : "me_new_password")}
              <input type="password" required {...secretProps} value={secret}
                onChange={(e) => (setSecret(digits(e.target.value)), setError(""))} />
            </label>
            <label>
              {t("me_confirm")}
              <input type="password" required {...secretProps} value={confirm}
                onChange={(e) => (setConfirm(digits(e.target.value)), setError(""))} />
            </label>
            {error && <p className="msg error" role="alert">{error}</p>}
            <div className="modal-actions">
              <button type="button" className="ghost" onClick={onClose}>
                {t("cancel")}
              </button>
              <button type="submit" className="primary" disabled={busy}>
                {t("save")}
              </button>
            </div>
          </>
        )}
      </form>
    </div>
  );
}
