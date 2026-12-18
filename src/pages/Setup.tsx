import BrandLogo from "../components/BrandLogo";
import { useBranding } from "../theme";
import { FormEvent, useState } from "react";
import { api, session } from "../api";
import { BUSINESS_TYPES, BusinessType, businessApi } from "../api/business";
import { Key, useT } from "../i18n";
import { nameFirstRegister } from "./admin/Stores";

export default function Setup({ onDone }: { onDone: () => void }) {
  const { t, err } = useT();
  const { branding } = useBranding();
  const [f, setF] = useState({
    company_name: "",
    store_name: "",
    admin_name: "",
    login: "",
    password: "",
    confirm: "",
    pin: "",
  });
  const [kind, setKind] = useState<BusinessType>("general");
  const [demo, setDemo] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const set = (k: keyof typeof f) => (e: { target: { value: string } }) => setF({ ...f, [k]: e.target.value });

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (f.password !== f.confirm) return setError(t("passwords_differ"));
    setBusy(true);
    try {
      const { confirm: _, ...setup } = f;
      const { token } = await api.setup(setup, false, t("dev_server_name"));
      session.set(token);
      // The trade chosen: its feature switches, starter categories, and its example shop when asked.
      await businessApi.firstRun(kind, demo, token).catch(() => {});
      await nameFirstRegister(null, t("adm_first_register")).catch(() => {});
      onDone();
    } catch (x) {
      setError(err(x));
    }
    setBusy(false);
  }

  return (
    <div className="auth-screen">
      <form className="card auth-card" onSubmit={submit}>
        <div className="auth-brand"><BrandLogo />{branding.name}</div>
        <h1>{t("setup_title")}</h1>
        <p className="muted">{t("setup_intro")}</p>
        <label>
          {t("company_name")}
          <input required autoFocus value={f.company_name} onChange={set("company_name")} />
        </label>
        <label>
          {t("store_name")}
          <input required value={f.store_name} onChange={set("store_name")} />
        </label>
        <label>
          {t("biz_type")}
          <select value={kind} onChange={(e) => setKind(e.target.value as BusinessType)}>
            {["general" as const, ...BUSINESS_TYPES.filter((k) => k !== "general")].map((k) => (
              <option key={k} value={k}>{t(`biz_type_${k}` as Key)}</option>
            ))}
          </select>
          <small className="muted">{t("biz_type_hint")}</small>
        </label>
        <label>
          {t("admin_name")}
          <input required value={f.admin_name} onChange={set("admin_name")} />
        </label>
        <label>
          {t("login_field")}
          <input required autoComplete="username" value={f.login} onChange={set("login")} />
        </label>
        <label>
          {t("password")}
          <input required type="password" autoComplete="new-password" minLength={6} value={f.password} onChange={set("password")} />
        </label>
        <label>
          {t("password_confirm")}
          <input required type="password" autoComplete="new-password" value={f.confirm} onChange={set("confirm")} />
        </label>
        <label>
          {t("pin")}
          <input
            required
            type="password"
            inputMode="numeric"
            pattern="[0-9]{4,6}"
            autoComplete="off"
            value={f.pin}
            onChange={set("pin")}
          />
        </label>
        <label className="auth-check">
          <input type="checkbox" checked={demo} onChange={(e) => setDemo(e.target.checked)} />
          <span>
            {t("setup_demo_type")}
            <small className="muted">{t("setup_demo_type_hint")}</small>
          </span>
        </label>
        {error && <p className="msg error">{error}</p>}
        <button type="submit" className="primary" disabled={busy}>
          {busy && demo ? t("setup_demo_busy") : t("setup_submit")}
        </button>
      </form>
    </div>
  );
}
