import { useEffect, useState } from "react";
import { api } from "../api";
import { Key, useT } from "../i18n";
import PinPad from "./PinPad";

// Shown when the user's role needs a manager for this action; resolves with an approval token or null.
export default function ApprovalDialog({
  action,
  onClose,
}: {
  action: string;
  onClose: (approval: string | null) => void;
}) {
  const { t, err } = useT();
  const [pin, setPin] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => (document.activeElement as HTMLElement | null)?.blur(), []);
  const label = t(`perm_${action.replace(/\./g, "_")}` as Key) || action;

  // Escape cancels the approval only, not the till dialog underneath (captured before its listener).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (e.preventDefault(), e.stopPropagation(), onClose(null));
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  async function submit(typed: string) {
    setBusy(true);
    try {
      const { approval } = await api.approve(action, typed);
      onClose(approval);
    } catch (x) {
      setError(err(x));
      setPin("");
    }
    setBusy(false);
  }

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true">
      <div className="card modal">
        <h2>{t("approval_title")}</h2>
        <p>{t("approval_intro", { action: label })}</p>
        <p className="muted">{t("approval_pin")}</p>
        <PinPad value={pin} onChange={(v) => (setPin(v), setError(""))} onSubmit={submit} disabled={busy} />
        {error && <p className="msg error">{error}</p>}
        <button type="button" className="ghost" onClick={() => onClose(null)}>
          {t("cancel")}
        </button>
      </div>
    </div>
  );
}
