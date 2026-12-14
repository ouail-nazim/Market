import BrandLogo from "../components/BrandLogo";
import { useBranding } from "../theme";
import { FormEvent, useEffect, useState } from "react";
import { api, LoginUser, session } from "../api";
import PinPad from "../components/PinPad";
import { Key, useT } from "../i18n";

export default function Login({ onDone }: { onDone: () => void }) {
  const { t, err } = useT();
  const { branding } = useBranding();
  const [users, setUsers] = useState<LoginUser[] | null>(null);
  const [picked, setPicked] = useState<LoginUser | null>(null);
  const [pin, setPin] = useState("");
  const [withPassword, setWithPassword] = useState(false);
  const [login, setLogin] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.loginUsers().then((u) => {
      setUsers(u);
      if (u.length === 0) setWithPassword(true);
    });
  }, []);

  // Escape goes back to the list of users, like the Back button.
  useEffect(() => {
    if (!picked) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && (setPicked(null), setPin(""), setError(""));
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [picked]);

  const roleLabel = (u: LoginUser) => (u.role_code ? t(`role_${u.role_code}` as Key) : u.role_name);

  async function finish(p: Promise<{ token: string }>) {
    setBusy(true);
    try {
      session.set((await p).token);
      onDone();
    } catch (x) {
      setError(err(x));
      setPin("");
    }
    setBusy(false);
  }

  function submitPassword(e: FormEvent) {
    e.preventDefault();
    finish(api.loginPassword(login, password));
  }

  return (
    <div className="auth-screen">
      <div className="card auth-card">
        <div className="auth-brand"><BrandLogo />{branding.name}</div>
        <h1>{t("login_title")}</h1>

        {withPassword ? (
          <form className="auth-form" onSubmit={submitPassword}>
            {users?.length === 0 && <p className="muted">{t("no_pin_users")}</p>}
            <label>
              {t("login_field")}
              <input required autoFocus autoComplete="username" value={login} onChange={(e) => setLogin(e.target.value)} />
            </label>
            <label>
              {t("password")}
              <input
                required
                type="password"
                autoComplete="current-password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />
            </label>
            {error && <p className="msg error">{error}</p>}
            <button type="submit" className="primary" disabled={busy}>
              {t("sign_in")}
            </button>
            {!!users?.length && (
              <button type="button" className="ghost" onClick={() => (setWithPassword(false), setError(""))}>
                {t("use_pin")}
              </button>
            )}
          </form>
        ) : picked ? (
          <div className="auth-form">
            <p className="picked">
              <strong>{picked.name}</strong> <span className="muted">{roleLabel(picked)}</span>
            </p>
            <PinPad
              value={pin}
              onChange={(v) => (setPin(v), setError(""))}
              onSubmit={(typed) => finish(api.loginPin(picked.id, typed))}
              disabled={busy}
            />
            {error && <p className="msg error">{error}</p>}
            <button type="button" className="ghost" onClick={() => (setPicked(null), setPin(""), setError(""))}>
              {t("back")}
            </button>
          </div>
        ) : (
          <div className="auth-form">
            <p className="muted">{t("pick_user")}</p>
            <div className="user-tiles">
              {users?.map((u) => (
                <button key={u.id} className="user-tile" onClick={() => setPicked(u)}>
                  <span className="avatar">{u.name.trim().charAt(0).toUpperCase()}</span>
                  <strong>{u.name}</strong>
                  <span className="muted">{roleLabel(u)}</span>
                </button>
              ))}
            </div>
            <button type="button" className="ghost" onClick={() => setWithPassword(true)}>
              {t("use_password")}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
