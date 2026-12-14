import { FormEvent, useEffect, useState } from "react";
import { api, BackupList, call, session } from "../../api";
import { useT } from "../../i18n";

const size = (b: number) => `⁦${(b / 1048576).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} Mo⁩`;
// supermarche-2026-12-14-193000.db -> 14/12/2026 19:30
const when = (name: string) => {
  const m = name.match(/(\d{4})-(\d{2})-(\d{2})-(\d{2})(\d{2})/);
  return m ? `${m[3]}/${m[2]}/${m[1]} ${m[4]}:${m[5]}` : name;
};

// A copy of the whole database, now: in the backups folder of the server, or on a USB key.
export default function Backup() {
  const { t, err } = useT();
  const [list, setList] = useState<BackupList | null>(null);
  const [folder, setFolder] = useState("");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [restoring, setRestoring] = useState<string | null>(null);

  const reload = () => api.backupList().then(setList, (x) => setMsg({ ok: false, text: err(x) }));
  useEffect(() => {
    reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function save(to: string | null) {
    setBusy(true);
    setMsg(null);
    try {
      const out = await api.backupCreate(to);
      setMsg({ ok: true, text: t("adm_backup_done", { file: out.file, size: size(out.size) }) });
      reload();
    } catch (x) {
      setMsg({ ok: false, text: err(x) });
    }
    setBusy(false);
  }

  return (
    <>
      <section className="card form">
        <p className="help">{t("adm_backup_help")}</p>
        {list && (
          <p className="help">
            {t("adm_backup_database")} : <bdi>{list.database}</bdi>
          </p>
        )}
        <div className="form-actions">
          <button className="primary" disabled={busy} onClick={() => save(null)}>
            {busy ? t("adm_backup_busy") : t("adm_backup_now")}
          </button>
        </div>
        <label>
          {t("adm_backup_folder")}
          <input dir="ltr" value={folder} placeholder={t("adm_backup_folder_hint")} onChange={(e) => setFolder(e.target.value)} />
        </label>
        <div className="form-actions">
          <button disabled={busy || !folder.trim()} onClick={() => save(folder)}>{t("adm_backup_to_folder")}</button>
        </div>
      </section>
      {msg && <p className={`msg ${msg.ok ? "ok" : "error"}`} role="status">{msg.text}</p>}
      {list && (
        <>
          <h3>{t("adm_backup_list")}</h3>
          <p className="muted">
            {t("adm_backup_in")} <bdi>{list.folder}</bdi>
          </p>
          {list.files.length === 0 ? (
            <p className="empty">{t("adm_backup_none")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("adm_date")}</th>
                    <th>{t("adm_backup_file")}</th>
                    <th className="num">{t("adm_backup_size")}</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {list.files.map((f) => (
                    <tr key={f.name}>
                      <td className="nowrap">{when(f.name)}</td>
                      <td><bdi>{f.name}</bdi></td>
                      <td className="num">{size(f.size)}</td>
                      <td className="actions">
                        <button className="ghost" onClick={() => setRestoring(f.name)}>{t("adm_restore")}</button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}
      {restoring && <RestoreDialog name={restoring} onClose={() => setRestoring(null)} />}
    </>
  );
}

// Puts a backup back in place of today's data, after a copy of it; the admin's password confirms.
// Every session ends on the server: the app reloads on the login screen.
function RestoreDialog({ name, onClose }: { name: string; onClose: () => void }) {
  const { t, err } = useT();
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && !busy && !done && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, done, onClose]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const out = await call<{ before: string }>("backup_restore", { name, password });
      setDone(out.before);
    } catch (x) {
      setError(err(x));
    }
    setBusy(false);
  }

  function reload() {
    session.clear();
    window.location.reload();
  }

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="restore-title">
      <form className="card modal modal-form" onSubmit={submit}>
        <h2 id="restore-title">{t("adm_restore_title")}</h2>
        {done ? (
          <>
            <p className="msg ok">{t("adm_restore_done", { when: when(name) })}</p>
            <p className="help">{t("adm_restore_before")} <bdi>{done}</bdi></p>
            <div className="modal-actions">
              <button type="button" className="primary" autoFocus onClick={reload}>{t("adm_restore_reload")}</button>
            </div>
          </>
        ) : (
          <>
            <p>{t("adm_restore_what", { when: when(name) })}</p>
            <p className="msg warn">{t("adm_restore_warning")}</p>
            <label>
              {t("adm_restore_password")}
              <input type="password" autoFocus required autoComplete="current-password" value={password}
                onChange={(e) => setPassword(e.target.value)} />
            </label>
            {error && <p className="msg error">{error}</p>}
            <div className="modal-actions">
              <button type="button" className="ghost" disabled={busy} onClick={onClose}>{t("cancel")}</button>
              <button type="submit" className="danger" disabled={busy || !password}>
                {busy ? t("adm_restore_busy") : t("adm_restore_confirm")}
              </button>
            </div>
          </>
        )}
      </form>
    </div>
  );
}
