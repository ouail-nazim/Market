import { FormEvent, useEffect, useState } from "react";
import { catalogApi, Scan, ScaleSettings as Settings } from "../../api/catalog";
import { useAuth } from "../../auth";
import { money } from "../../i18n";
import { useCatT } from "./common";

export default function ScaleSettings() {
  const { t, catErr } = useCatT();
  const { can, allowed } = useAuth();
  const editable = can("admin.settings");
  const [settings, setSettings] = useState<Settings | null>(null);
  const [code, setCode] = useState("");
  const [scan, setScan] = useState<Scan | null | undefined>(undefined);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");

  useEffect(() => {
    catalogApi.settings().then(setSettings).catch((x) => setError(catErr(x)));
  }, []);

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      await catalogApi.saveSettings(settings!);
      setError("");
      setOk(t("cat_settings_saved"));
    } catch (x) {
      setOk("");
      setError(catErr(x));
    }
  }

  async function test(e: FormEvent) {
    e.preventDefault();
    try {
      setScan(await catalogApi.scan(code));
    } catch (x) {
      setError(catErr(x));
    }
  }

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {settings && (
        <form className="card form" onSubmit={submit}>
          <h3>{t("cat_scale_title")}</h3>
          <p className="help wide">{t("cat_scale_help")}</p>
          <label>
            {t("cat_prefix_weight")}
            <input
              inputMode="numeric"
              maxLength={2}
              disabled={!editable}
              value={settings.scale_prefix_weight}
              onChange={(e) => setSettings({ ...settings, scale_prefix_weight: e.target.value })}
            />
          </label>
          <label>
            {t("cat_prefix_price")}
            <input
              inputMode="numeric"
              maxLength={2}
              disabled={!editable}
              value={settings.scale_prefix_price}
              onChange={(e) => setSettings({ ...settings, scale_prefix_price: e.target.value })}
            />
          </label>
          <label>
            {t("cat_price_unit")}
            <select
              disabled={!editable}
              value={settings.scale_price_unit}
              onChange={(e) => setSettings({ ...settings, scale_price_unit: e.target.value as Settings["scale_price_unit"] })}
            >
              <option value="centimes">{t("cat_unit_centimes")}</option>
              <option value="dinars">{t("cat_unit_dinars")}</option>
            </select>
          </label>
          {editable && (
            <div className="form-actions">
              <button type="submit" className="primary">{t("save")}</button>
            </div>
          )}
        </form>
      )}
      {["pos.sell", "stock.view"].some(allowed) && (
        <form className="card page" onSubmit={test}>
          <h3 style={{ margin: 0 }}>{t("cat_scan_test")}</h3>
          <div className="toolbar">
            <input value={code} onChange={(e) => setCode(e.target.value)} placeholder={t("barcode")} />
            <button type="submit">{t("cat_scan_btn")}</button>
          </div>
          {scan === null && <p className="msg error">{t("cat_scan_none")}</p>}
          {scan && (
            <p className="msg ok">
              {t("cat_scan_result", { name: scan.name, qty: scan.qty })}
              {scan.label_total !== null && <> · {t("cat_scan_total", { total: money(scan.label_total) })}</>}
            </p>
          )}
        </form>
      )}
    </>
  );
}
