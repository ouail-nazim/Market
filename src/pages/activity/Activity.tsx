import { FormEvent, useEffect, useState } from "react";
import { Business, BUSINESS_TYPES, BusinessType, businessApi, Feature, FEATURES, Preset } from "../../api/business";
import { catalogApi, Category } from "../../api/catalog";
import { useBusiness } from "../../business";
import { Key, useT } from "../../i18n";
import "./activity.css";

// Administration › Activité: the type of shop, its feature switches and defaults. Switching off only hides.
export default function Activity() {
  const { t, err, lang } = useT();
  const { reload } = useBusiness();
  const [form, setForm] = useState<Business | null>(null);
  const [saved, setSaved] = useState<Business | null>(null);
  const [presets, setPresets] = useState<Record<BusinessType, Preset> | null>(null);
  const [inUse, setInUse] = useState<Partial<Record<Feature, boolean>>>({});
  const [categories, setCategories] = useState<Category[]>([]);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");

  useEffect(() => {
    Promise.all([businessApi.settings(), businessApi.presets(), catalogApi.listCategories()]).then(([b, p, c]) => {
      setForm(b);
      setSaved(b);
      setPresets(p.presets);
      setInUse(p.in_use);
      setCategories(c.filter((x) => x.active));
    }, (x) => setError(err(x)));
  }, []);

  if (!form || !presets) return error ? <p className="msg error">{error}</p> : null;
  const typeName = (k: BusinessType) => t(`biz_type_${k}` as Key);
  const change = (b: Business) => {
    setOk("");
    setForm(b);
  };
  // A new type shows its proposed switches and defaults; the serial categories chosen stay.
  const pickType = (kind: BusinessType) => {
    const p = presets[kind];
    change({ kind, features: { ...p.features }, defaults: { ...p.defaults, serial_category_ids: form.defaults.serial_category_ids } });
  };
  const setDefault = <K extends keyof Business["defaults"]>(k: K, v: Business["defaults"][K]) =>
    change({ ...form, defaults: { ...form.defaults, [k]: v } });
  const toggleSerialCat = (id: number) => {
    const ids = form.defaults.serial_category_ids;
    setDefault("serial_category_ids", ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id]);
  };

  async function submit(e: FormEvent) {
    e.preventDefault();
    try {
      const b = await businessApi.save(form!);
      setForm(b);
      setSaved(b);
      setError("");
      setOk(t("adm_saved"));
      reload();
      setCategories((await catalogApi.listCategories()).filter((x) => x.active));
    } catch (x) {
      setOk("");
      setError(err(x));
    }
  }

  return (
    <form className="activity" onSubmit={submit}>
      {error && <p className="msg error" role="alert">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      <p className="help">{t("biz_help")}</p>

      <section className="card form">
        <label className="wide">
          {t("biz_type")}
          <select value={form.kind} onChange={(e) => pickType(e.target.value as BusinessType)}>
            {BUSINESS_TYPES.map((k) => <option key={k} value={k}>{typeName(k)}</option>)}
          </select>
        </label>
        {saved && form.kind !== saved.kind && (
          <p className="msg warn wide">
            {t("biz_preset_shown", { x: typeName(form.kind) })}
            {categories.length === 0 && presets[form.kind].categories > 0 && <> {t("biz_starter", { n: presets[form.kind].categories })}</>}
          </p>
        )}
      </section>

      <section className="card">
        <h3>{t("biz_features")}</h3>
        <ul className="feature-list">
          {FEATURES.map((f) => (
            <li key={f}>
              <label className="check">
                <input type="checkbox" checked={form.features[f] !== false}
                  onChange={(e) => change({ ...form, features: { ...form.features, [f]: e.target.checked } })} />
                <span>
                  <strong>{t(`biz_f_${f}` as Key)}</strong>
                  <small className="hint">{t(`biz_f_${f}_hint` as Key)}</small>
                  {form.features[f] === false && inUse[f] && <small className="badge warn">{t("biz_in_use")}</small>}
                </span>
              </label>
            </li>
          ))}
        </ul>
      </section>

      <section className="card form">
        <h3 className="wide">{t("biz_defaults")}</h3>
        <label>
          {t("biz_tva")}
          <select value={form.defaults.tva} onChange={(e) => setDefault("tva", Number(e.target.value))}>
            <option value={19}>19 %</option>
            <option value={9}>9 %</option>
            <option value={0}>{t("cat_tva_0")}</option>
          </select>
        </label>
        <label>
          {t("biz_uom")}
          <select value={form.defaults.uom} onChange={(e) => setDefault("uom", e.target.value as Business["defaults"]["uom"])}>
            <option value="unit">{t("cat_uom_unit")}</option>
            <option value="kg">{t("cat_uom_kg")}</option>
            <option value="l">{t("cat_uom_l")}</option>
          </select>
        </label>
        <label>
          {t("biz_label")}
          <select value={form.defaults.label_format}
            onChange={(e) => setDefault("label_format", e.target.value as Business["defaults"]["label_format"])}>
            {(["small", "medium", "large"] as const).map((f) => <option key={f} value={f}>{t(`lbl_format_${f}` as Key)}</option>)}
          </select>
        </label>
        {form.features.serials !== false && (
          <label>
            {t("biz_warranty")}
            <input type="number" min={0} max={120} step={1} value={form.defaults.warranty_months}
              onChange={(e) => setDefault("warranty_months", Math.max(0, Math.min(120, Math.round(Number(e.target.value) || 0))))} />
          </label>
        )}
        <label className="wide">
          {t("biz_footer")}
          <input maxLength={200} value={form.defaults.receipt_footer} placeholder="Merci de votre visite"
            onChange={(e) => setDefault("receipt_footer", e.target.value)} />
          <span className="hint">{t("biz_footer_hint")}</span>
        </label>
        <label className="wide">
          {t("biz_footer_ar")}
          <input dir="rtl" maxLength={200} value={form.defaults.receipt_footer_ar} placeholder="شكرًا لزيارتكم"
            onChange={(e) => setDefault("receipt_footer_ar", e.target.value)} />
        </label>
        {form.features.expiry !== false && (
          <label className="check wide">
            <input type="checkbox" checked={form.defaults.track_lots} onChange={(e) => setDefault("track_lots", e.target.checked)} />
            {t("biz_track_lots")}
          </label>
        )}
        {form.features.serials !== false && categories.length > 0 && (
          <fieldset className="wide serial-cats">
            <legend>{t("biz_serial_cats")}</legend>
            {categories.map((c) => (
              <label key={c.id} className={"chip" + (form.defaults.serial_category_ids.includes(c.id) ? " on" : "")}>
                <input type="checkbox" checked={form.defaults.serial_category_ids.includes(c.id)} onChange={() => toggleSerialCat(c.id)} />
                {lang === "ar" && c.path_ar ? c.path_ar : c.path}
              </label>
            ))}
          </fieldset>
        )}
      </section>

      <div className="form-actions">
        <button type="submit" className="primary">{t("biz_save")}</button>
      </div>
    </form>
  );
}
