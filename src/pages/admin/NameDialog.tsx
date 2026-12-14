import { FormEvent, useEffect, useState } from "react";
import { useT } from "../../i18n";

// Asks for a name in the app (window.prompt does not open in the desktop app).
// `onSave` throws the error to show, or resolves when the dialog can close.
export default function NameDialog({
  title,
  label,
  initial = "",
  onSave,
  onClose,
}: {
  title: string;
  label: string;
  initial?: string;
  onSave: (name: string) => Promise<unknown>;
  onClose: () => void;
}) {
  const { t, err } = useT();
  const [name, setName] = useState(initial);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const clean = name.trim();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!clean) return;
    if (clean === initial.trim()) return onClose();
    setBusy(true);
    try {
      await onSave(clean);
      onClose();
    } catch (x) {
      setError(err(x));
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="name-dialog-title" onClick={onClose}>
      <form className="card modal modal-form" onSubmit={submit} onClick={(e) => e.stopPropagation()}>
        <h2 id="name-dialog-title">{title}</h2>
        <label>
          {label}
          <input autoFocus required value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy || !clean}>{t("save")}</button>
        </div>
      </form>
    </div>
  );
}
