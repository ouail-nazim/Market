import { FormEvent, useEffect, useState } from "react";
import { api, Role, Store, User, UserInput } from "../../api";
import { useAuth } from "../../auth";
import { useT } from "../../i18n";
import { useRoleName } from "./Admin";

interface Form extends Omit<UserInput, "login" | "password" | "pin" | "badge"> {
  login: string;
  password: string;
  pin: string;
  badge: string;
}

export default function Users() {
  const { t, err } = useT();
  const { me, refresh } = useAuth();
  const roleName = useRoleName();
  const [list, setList] = useState<User[]>([]);
  const [roles, setRoles] = useState<Role[]>([]);
  const [stores, setStores] = useState<Store[]>([]);
  const [form, setForm] = useState<Form | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [resetting, setResetting] = useState<User | null>(null);

  const reload = () => api.listUsers().then(setList).catch((x) => setError(err(x)));
  useEffect(() => {
    reload();
    api.listRoles().then((r) => setRoles(r.roles)).catch((x) => setError(err(x)));
    api.listStores().then(setStores).catch((x) => setError(err(x)));
  }, []);

  const activeStores = stores.filter((s) => s.active);

  function create() {
    const role = roles.find((r) => r.code === "cashier") ?? roles[0];
    setError("");
    setForm({
      id: null, name: "", login: "", password: "", pin: "", badge: "", role_id: role?.id ?? 0, active: true,
      store_ids: activeStores.length === 1 ? [activeStores[0].id!] : [],
    });
  }

  function edit(u: User) {
    setError("");
    setForm({
      id: u.id, name: u.name, login: u.login ?? "", password: "", pin: "", badge: u.badge ?? "",
      role_id: u.role_id, active: u.active, store_ids: [...u.store_ids],
    });
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    const f = form!;
    if (f.id === null && !f.password && !f.pin) {
      setError(t("adm_need_secret"));
      return;
    }
    try {
      await api.saveUser({
        ...f,
        login: f.login.trim() || null,
        password: f.password || null,
        pin: f.pin || null,
        badge: f.badge.trim() || null,
      });
      setForm(null);
      setError("");
      reload();
      if (f.id === me.id) await refresh();
    } catch (x) {
      setError(err(x));
    }
  }

  async function unlock(u: User) {
    try {
      await api.resetUserSecret(u.id, null, null);
      setError("");
      setOk(t("adm_unlocked", { name: u.name }));
      reload();
    } catch (x) {
      setError(err(x));
    }
  }

  const set = <K extends keyof Form>(k: K, v: Form[K]) => setForm((f) => ({ ...f!, [k]: v }));
  const toggleStore = (id: number, on: boolean) =>
    setForm((f) => ({ ...f!, store_ids: on ? [...f!.store_ids, id] : f!.store_ids.filter((s) => s !== id) }));
  const storeName = (id: number) => stores.find((s) => s.id === id)?.name ?? `#${id}`;
  const editing = form?.id != null;

  return (
    <>
      <div className="toolbar">
        <button className="primary" onClick={create}>{t("new")}</button>
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}

      {form && (
        <form className="card form" onSubmit={submit}>
          <label>
            {t("name")}
            <input required value={form.name} onChange={(e) => set("name", e.target.value)} autoFocus />
          </label>
          <label>
            {t("adm_login")}
            <input value={form.login} autoComplete="off" onChange={(e) => set("login", e.target.value)} />
          </label>
          <label>
            {t("adm_password")}
            <input
              type="password"
              autoComplete="new-password"
              value={form.password}
              placeholder={editing ? t("adm_unchanged_hint") : ""}
              onChange={(e) => set("password", e.target.value)}
            />
          </label>
          <label>
            {t("adm_pin")}
            <input
              type="password"
              inputMode="numeric"
              autoComplete="new-password"
              pattern="[0-9]{4,6}"
              maxLength={6}
              value={form.pin}
              placeholder={editing ? t("adm_unchanged_hint") : t("adm_pin_hint")}
              onChange={(e) => set("pin", e.target.value.replace(/\D/g, ""))}
            />
          </label>
          <label>
            {t("adm_badge")}
            <input value={form.badge} onChange={(e) => set("badge", e.target.value)} />
          </label>
          <label>
            {t("adm_role")}
            <select value={form.role_id} onChange={(e) => set("role_id", Number(e.target.value))}>
              {roles.map((r) => (
                <option key={r.id} value={r.id}>{roleName(r)}</option>
              ))}
            </select>
          </label>
          <fieldset>
            <legend>{t("adm_stores")}</legend>
            {activeStores.map((s) => (
              <label key={s.id} className="check">
                <input
                  type="checkbox"
                  checked={form.store_ids.includes(s.id!)}
                  onChange={(e) => toggleStore(s.id!, e.target.checked)}
                />
                {s.name}
              </label>
            ))}
          </fieldset>
          <label className="check">
            <input type="checkbox" checked={form.active} onChange={(e) => set("active", e.target.checked)} />
            {t("adm_active")}
          </label>
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
            <button type="button" className="ghost" onClick={() => setForm(null)}>{t("cancel")}</button>
          </div>
        </form>
      )}

      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : (
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("adm_login")}</th>
                <th>{t("adm_role")}</th>
                <th>{t("adm_stores")}</th>
                <th>{t("adm_secrets")}</th>
                <th>{t("adm_status")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {list.map((u) => (
                <tr key={u.id}>
                  <td>{u.name}</td>
                  <td className="muted">{u.login}</td>
                  <td>{roleName({ code: u.role_code, name: u.role_name })}</td>
                  <td>{u.store_ids.map(storeName).join(", ")}</td>
                  <td className="nowrap">
                    {u.has_password && <span className="badge off">{t("adm_has_password")}</span>}
                    {u.has_pin && <span className="badge off">{t("adm_has_pin")}</span>}
                    {!u.has_password && !u.has_pin && <span className="muted">{t("adm_no_secret")}</span>}
                  </td>
                  <td className="nowrap">
                    {u.locked ? (
                      <span className="badge danger">{t("adm_locked")}</span>
                    ) : u.active ? (
                      <span className="badge ok">{t("adm_active")}</span>
                    ) : (
                      <span className="badge off">{t("adm_inactive")}</span>
                    )}
                  </td>
                  <td className="actions">
                    <button className="ghost" onClick={() => (setOk(""), edit(u))}>{t("edit")}</button>
                    <button className="ghost" onClick={() => (setOk(""), setError(""), setResetting(u))}>{t("adm_reset")}</button>
                    {u.locked && <button onClick={() => unlock(u)}>{t("adm_unlock")}</button>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {resetting && (
        <ResetDialog
          user={resetting}
          onClose={() => setResetting(null)}
          onDone={() => {
            setOk(t("adm_reset_done", { name: resetting.name }));
            setResetting(null);
            reload();
          }}
        />
      )}
    </>
  );
}

// The admin gives a new password and/or PIN to a user who forgot it; the account is unlocked too.
function ResetDialog({ user, onClose, onDone }: { user: User; onClose: () => void; onDone: () => void }) {
  const { t, err } = useT();
  const [password, setPassword] = useState("");
  const [pin, setPin] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!password && !pin) return setError(t("adm_reset_nothing"));
    if (password && password.length < 6) return setError(t("me_password_short"));
    if (pin && !/^\d{4,6}$/.test(pin)) return setError(t("me_pin_short"));
    setBusy(true);
    try {
      await api.resetUserSecret(user.id, password || null, pin || null);
      onDone();
    } catch (x) {
      setError(err(x));
    }
    setBusy(false);
  }

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="reset-title">
      <form className="card modal modal-form" onSubmit={submit}>
        <h2 id="reset-title">{t("adm_reset_title", { name: user.name })}</h2>
        <p className="muted">{t("adm_reset_hint")}</p>
        {user.login ? (
          <label>
            {t("me_new_password")}
            <input type="password" autoComplete="new-password" autoFocus value={password}
              onChange={(e) => (setPassword(e.target.value), setError(""))} />
          </label>
        ) : (
          <p className="msg warn">{t("adm_reset_no_login")}</p>
        )}
        <label>
          {t("me_new_pin")}
          <input type="password" inputMode="numeric" maxLength={6} autoComplete="off" autoFocus={!user.login} value={pin}
            onChange={(e) => (setPin(e.target.value.replace(/\D/g, "")), setError(""))} />
        </label>
        {error && <p className="msg error" role="alert">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy}>{t("adm_reset")}</button>
        </div>
      </form>
    </div>
  );
}
