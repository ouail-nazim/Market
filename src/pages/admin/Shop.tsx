import { CSSProperties, FormEvent, useEffect, useMemo, useState } from "react";
import { api } from "../../api";
import Icon from "../../components/Icon";
import { Key, money, useT } from "../../i18n";
import { Branding, DEFAULT_COLOR, isHex, PRESETS, resizeImage, themeTokens, useBranding } from "../../theme";

// Administration › Shop and look: software name, default language, base colour, logo; previewed live before saving.
export default function Shop() {
  const { t, err } = useT();
  const { stored, preview, saved } = useBranding();
  const [form, setForm] = useState<Branding>(stored);
  const [hex, setHex] = useState(stored.color);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");
  const [busy, setBusy] = useState(false);

  // The whole screen follows the form; leaving the page without saving goes back to the saved look.
  useEffect(() => preview(form), [form, preview]);
  useEffect(() => () => preview(null), [preview]);

  const dirty = JSON.stringify(form) !== JSON.stringify(stored);
  const tokens = useMemo(() => themeTokens(form.color), [form.color]);
  const set = <K extends keyof Branding>(k: K, v: Branding[K]) => {
    setOk("");
    setError("");
    setForm((f) => ({ ...f, [k]: v }));
  };
  const pickColor = (c: string) => {
    setHex(c);
    if (isHex(c)) set("color", c.toLowerCase());
  };

  async function pickLogo(file: File | undefined) {
    if (!file) return;
    try {
      set("logo", await resizeImage(file, 160));
    } catch (x) {
      setError(err(x));
    }
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const b = await api.saveBranding({ ...form, name: form.name.trim() });
      saved(b);
      setForm(b);
      setHex(b.color);
      setOk(t("shop_saved"));
      setError("");
    } catch (x) {
      setOk("");
      setError(err(x));
    }
    setBusy(false);
  }

  function discard() {
    setForm(stored);
    setHex(stored.color);
    setError("");
    setOk("");
  }

  const custom = !PRESETS.some((p) => p.color === form.color);

  return (
    <form className="shop-settings" onSubmit={submit}>
      <div className="shop-main">
        {error && <p className="msg error" role="alert">{error}</p>}
        {ok && <p className="msg ok">{ok}</p>}

        <section className="card form">
          <h3>{t("shop_identity")}</h3>
          <label className="wide">
            {t("shop_name")}
            <input required maxLength={40} value={form.name} onChange={(e) => set("name", e.target.value)} />
            <span className="hint">{t("shop_name_hint")}</span>
          </label>
          <div className="wide field">
            <span className="field-label">{t("shop_language")}</span>
            <div className="segmented" role="radiogroup" aria-label={t("shop_language")}>
              {(["fr", "ar"] as const).map((l) => (
                <button key={l} type="button" role="radio" aria-checked={form.language === l}
                  className={form.language === l ? "active" : ""} onClick={() => set("language", l)}>
                  {t(l === "fr" ? "shop_lang_fr" : "shop_lang_ar")}
                </button>
              ))}
            </div>
            <span className="hint">{t("shop_language_hint")}</span>
          </div>
        </section>

        <section className="card form">
          <h3>{t("shop_color")}</h3>
          <p className="help">{t("shop_color_hint")}</p>
          <div className="wide swatches" role="radiogroup" aria-label={t("shop_color")}>
            {PRESETS.map((p) => (
              <button key={p.id} type="button" role="radio" aria-checked={form.color === p.color}
                className={"swatch" + (form.color === p.color ? " active" : "")} onClick={() => pickColor(p.color)}>
                <span className="swatch-dot" style={{ background: p.color }} />
                {t(`shop_preset_${p.id}` as Key)}
              </button>
            ))}
            <label className={"swatch custom" + (custom ? " active" : "")}>
              <input type="color" value={form.color} onChange={(e) => pickColor(e.target.value)} aria-label={t("shop_custom_color")} />
              <span className="swatch-dot" style={{ background: form.color }} />
              {t("shop_custom_color")}
            </label>
          </div>
          <label>
            {t("shop_custom_color")}
            <input dir="ltr" value={hex} maxLength={7} spellCheck={false} placeholder={DEFAULT_COLOR}
              className={isHex(hex) ? "" : "invalid"} onChange={(e) => pickColor(e.target.value.trim())} />
          </label>
        </section>

        <section className="card form">
          <h3>{t("shop_logo")}</h3>
          <div className="wide logo-row">
            <span className="logo-preview">
              {form.logo ? <img src={form.logo} alt="" /> : <Icon name="cart" size={28} />}
            </span>
            <label className="file-btn">
              <input type="file" accept="image/png,image/jpeg,image/webp" onChange={(e) => pickLogo(e.target.files?.[0])} />
              <Icon name="image" size={18} /> {t("shop_logo_pick")}
            </label>
            {form.logo && (
              <button type="button" className="ghost" onClick={() => set("logo", null)}>
                {t("shop_logo_remove")}
              </button>
            )}
          </div>
          <p className="help">{t("shop_logo_hint")}</p>
        </section>

        <div className="form-actions shop-actions">
          <button type="submit" className="primary" disabled={busy || !dirty}>
            {t("save")}
          </button>
          <button type="button" className="ghost" disabled={!dirty} onClick={discard}>
            {t("shop_discard")}
          </button>
          {dirty && <span className="badge warn">{t("shop_unsaved")}</span>}
        </div>
      </div>

      <aside className="card shop-preview" aria-label={t("shop_preview")}>
        <h3>{t("shop_preview")}</h3>
        <p className="help">{t("shop_preview_hint")}</p>
        <Sample mode="light" tokens={tokens.light} branding={form} />
        <Sample mode="dark" tokens={tokens.dark} branding={form} />
      </aside>
    </form>
  );
}

// A small piece of the app drawn with the tokens of one mode, whatever mode the screen is in.
function Sample({ mode, tokens, branding }: { mode: "light" | "dark"; tokens: Record<string, string>; branding: Branding }) {
  const { t } = useT();
  return (
    <div className="sample" data-mode={mode} style={tokens as CSSProperties}>
      <span className="sample-mode">{t(mode === "light" ? "shop_preview_light" : "shop_preview_dark")}</span>
      <div className="sample-bar">
        <span className={"logo" + (branding.logo ? " has-image" : "")}>
          {branding.logo ? <img src={branding.logo} alt="" /> : <Icon name="cart" size={18} />}
        </span>
        <strong>{branding.name || "—"}</strong>
      </div>
      <div className="sample-body">
        <div className="sample-row">
          <span>{t("shop_sample_article")}</span>
          <span className="badge ok">{t("shop_sample_stock")}</span>
          <span className="badge warn">{t("shop_sample_low")}</span>
        </div>
        <div className="sample-total">
          <span>{t("shop_sample_total")}</span>
          <strong>{money(13000)}</strong>
        </div>
        <div className="sample-row">
          <button type="button" className="primary" tabIndex={-1}>{t("shop_sample_pay")}</button>
          <button type="button" tabIndex={-1}>{t("shop_sample_cancel")}</button>
        </div>
      </div>
    </div>
  );
}
