import { FormEvent, useEffect, useState } from "react";
import { customersApi, LoyaltySettings } from "../../api/customers";
import { useAuth } from "../../auth";
import { money, toCentimes, useT } from "../../i18n";

const da = (c: number) => String(c / 100).replace(".", ",");

// Loyalty points and credit reminders.
export default function Settings() {
  const { t, err } = useT();
  const { allowed } = useAuth();
  const [s, setS] = useState<LoyaltySettings | null>(null);
  const [perPoint, setPerPoint] = useState("");
  const [value, setValue] = useState("");
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const edit = allowed("admin.settings");

  useEffect(() => {
    customersApi.loyaltySettings().then((x) => {
      setS(x);
      setPerPoint(da(x.cents_per_point));
      setValue(da(x.points_value));
    }, (x) => setError(err(x)));
  }, []);

  if (!s) return error ? <p className="msg error">{error}</p> : null;
  const cents = toCentimes(perPoint);
  const worth = toCentimes(value);
  // Example shown to the owner: what a 1 000 DA basket gives back.
  const points = cents > 0 ? Math.floor(100_000 / cents) : 0;

  async function save(e: FormEvent) {
    e.preventDefault();
    try {
      const next = { ...s!, cents_per_point: cents, points_value: worth };
      await customersApi.saveLoyaltySettings(next);
      setS(next);
      setError("");
      setOk(t("cli_saved"));
    } catch (x) {
      setOk("");
      setError(err(x));
    }
  }

  return (
    <form className="cli-view" onSubmit={save}>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      <fieldset className="card form cli-form" disabled={!edit}>
        <h3>{t("cli_loyalty")}</h3>
        <label className="cli-check cli-wide">
          <input type="checkbox" checked={s.enabled} onChange={(e) => setS({ ...s, enabled: e.target.checked })} />
          {t("cli_loyalty_enabled")}
        </label>
        <label>
          {t("cli_da_per_point")}
          <input inputMode="decimal" value={perPoint} onChange={(e) => setPerPoint(e.target.value)} />
        </label>
        <label>
          {t("cli_point_value")}
          <input inputMode="decimal" value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
        <label>
          {t("cli_min_redeem")}
          <input type="number" min={0} value={s.min_redeem} onChange={(e) => setS({ ...s, min_redeem: Math.max(0, Math.round(Number(e.target.value) || 0)) })} />
        </label>
        <p className="msg ok cli-wide">
          {t("cli_loyalty_example", { points, value: money(points * worth), rate: worth && cents ? ((worth / cents) * 100).toLocaleString("fr-FR", { maximumFractionDigits: 2 }) : "0" })}
        </p>
        <p className="hint cli-wide">{t("cli_loyalty_refund_hint")}</p>
        <h3>{t("cli_credit_terms")}</h3>
        <label>
          {t("cli_reminder_days")}
          <input type="number" min={1} max={3650} value={s.reminder_days} onChange={(e) => setS({ ...s, reminder_days: Math.max(1, Math.round(Number(e.target.value) || 1)) })} />
        </label>
        <p className="hint cli-wide">{t("cli_reminder_hint")}</p>
        {edit && (
          <div className="form-actions">
            <button className="primary" type="submit" disabled={cents <= 0 || worth <= 0}>
              {t("save")}
            </button>
          </div>
        )}
      </fieldset>
    </form>
  );
}
