import { FormEvent, InputHTMLAttributes, useEffect, useState } from "react";
import { api, Company as CompanyData } from "../../api";
import { useAuth } from "../../auth";
import { Key, useT } from "../../i18n";

type Field = Exclude<keyof CompanyData, "name">;

const FIELDS: { key: Field; label: Key; props?: InputHTMLAttributes<HTMLInputElement> }[] = [
  { key: "legal_form", label: "adm_legal_form" },
  { key: "capital", label: "adm_capital" },
  { key: "address", label: "adm_address" },
  { key: "phone", label: "phone", props: { type: "tel" } },
  { key: "email", label: "adm_email", props: { type: "email" } },
  { key: "rc", label: "adm_rc" },
  { key: "nif", label: "adm_nif", props: { inputMode: "numeric", maxLength: 15 } },
  { key: "nis", label: "adm_nis", props: { inputMode: "numeric", maxLength: 15 } },
  { key: "ai", label: "adm_ai", props: { inputMode: "numeric", maxLength: 11 } },
];

export default function Company() {
  const { t, err } = useT();
  const { refresh } = useAuth();
  const [form, setForm] = useState<CompanyData | null>(null);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");

  useEffect(() => {
    api.getCompany().then(setForm).catch((x) => setError(err(x)));
  }, []);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const clean = { ...form! };
    for (const f of FIELDS) clean[f.key] = clean[f.key]?.trim() || null;
    try {
      await api.saveCompany(clean);
      setError("");
      setOk(t("adm_saved"));
      refresh();
    } catch (x) {
      setOk("");
      setError(err(x));
    }
  }

  const set = (k: keyof CompanyData, v: string) => {
    setOk("");
    setForm((f) => ({ ...f!, [k]: v }));
  };

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {form && (
        <form className="card form" onSubmit={submit}>
          <p className="help">{t("adm_company_help")}</p>
          <label>
            {t("name")}
            <input required value={form.name} onChange={(e) => set("name", e.target.value)} />
          </label>
          {FIELDS.map((f) => (
            <label key={f.key}>
              {t(f.label)}
              <input {...f.props} value={form[f.key] ?? ""} onChange={(e) => set(f.key, e.target.value)} />
            </label>
          ))}
          <div className="form-actions">
            <button type="submit" className="primary">{t("save")}</button>
          </div>
        </form>
      )}
    </>
  );
}
