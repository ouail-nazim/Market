import { FormEvent, ReactNode, useState } from "react";
import { api, device } from "../api";
import BrandLogo from "../components/BrandLogo";
import { useT } from "../i18n";
import { useBranding } from "../theme";

// "Poste non enregistré": the code to give the manager, and the name of this post. The app asks the server
// again every few seconds and goes to the login screen once the post is accepted (Admin › Postes).
export default function Pairing({
  hello,
  extra,
}: {
  hello: { status: "pending" | "approved" | "revoked"; pairing_code: string | null; name?: string };
  extra?: ReactNode;
}) {
  const { t, err } = useT();
  const { branding } = useBranding();
  const [name, setName] = useState(hello.name ?? device.name() ?? "");
  const [msg, setMsg] = useState("");
  const revoked = hello.status === "revoked";

  async function save(e: FormEvent) {
    e.preventDefault();
    try {
      device.configure({ name: name.trim() }, true);
      await api.deviceHello(name.trim());
      setMsg("saved");
    } catch (x) {
      setMsg(err(x));
    }
  }

  return (
    <div className="auth-screen">
      <div className="card auth-card pairing">
        <div className="auth-brand"><BrandLogo />{branding.name}</div>
        <h1>{t(revoked ? "dev_revoked_title" : "dev_unregistered_title")}</h1>
        {revoked ? (
          <p className="msg error">{t("dev_revoked_intro")}</p>
        ) : (
          <>
            <p className="muted">{t("dev_unregistered_intro")}</p>
            {hello.pairing_code && (
              <div className="pairing-code">
                <span className="muted">{t("dev_code")}</span>
                <strong dir="ltr">{hello.pairing_code.replace(/^(\d{3})(\d{3})$/, "$1 $2")}</strong>
              </div>
            )}
            <form className="form" onSubmit={save}>
              <label>
                {t("dev_name")}
                <input value={name} placeholder={t("dev_name_hint")} maxLength={60} onChange={(e) => setName(e.target.value)} />
              </label>
              <button type="submit" disabled={!name.trim()}>{t("dev_send_name")}</button>
            </form>
            {msg && <p className="msg">{msg === "saved" ? t("dev_name_saved") : msg}</p>}
            <p className="msg warn">{t("dev_waiting")}</p>
          </>
        )}
        {extra}
      </div>
    </div>
  );
}
