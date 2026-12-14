import { FormEvent, useEffect, useState } from "react";
import { Brand, catalogApi, Category } from "../../api/catalog";
import { useAuth } from "../../auth";
import { inLang, useCatT } from "./common";

type CategoryForm = { id: number | null; name: string; name_ar: string | null; parent_id: number | null; active: boolean };

export default function Categories() {
  const { t, catErr, lang } = useCatT();
  const { allowed } = useAuth();
  const editable = allowed("product.edit");
  const [categories, setCategories] = useState<Category[]>([]);
  const [brands, setBrands] = useState<Brand[]>([]);
  const [form, setForm] = useState<CategoryForm | null>(null);
  const [brandName, setBrandName] = useState("");
  const [brandAr, setBrandAr] = useState("");
  const [renaming, setRenaming] = useState<Brand | null>(null);
  const [error, setError] = useState("");

  const reload = () => {
    catalogApi.listCategories().then(setCategories).catch((x) => setError(catErr(x)));
    catalogApi.listBrands().then(setBrands).catch((x) => setError(catErr(x)));
  };
  useEffect(reload, []);

  async function run(action: () => Promise<unknown>) {
    try {
      await action();
      setError("");
      reload();
      return true;
    } catch (x) {
      setError(catErr(x));
      return false;
    }
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (await run(() => catalogApi.saveCategory(form!))) setForm(null);
  }

  async function addBrand(e: FormEvent) {
    e.preventDefault();
    if (brandName.trim() && (await run(() => catalogApi.saveBrand(null, brandName, brandAr.trim() || null)))) {
      setBrandName("");
      setBrandAr("");
    }
  }

  function renameBrand(b: Brand) {
    setRenaming(b);
  }

  // A category cannot move under itself or one of its children.
  const below = (c: Category, root: number): boolean =>
    c.id === root || (c.parent_id !== null && below(categories.find((x) => x.id === c.parent_id)!, root));

  return (
    <>
      {error && <p className="msg error">{error}</p>}
      {renaming && (
        <BrandDialog
          brand={renaming}
          onSave={async (name, nameAr) => {
            await catalogApi.saveBrand(renaming.id, name, nameAr);
            setBrands(await catalogApi.listBrands());
          }}
          onClose={() => setRenaming(null)}
        />
      )}
      <div className="two-cols">
        <div className="page">
          <div className="toolbar">
            <h3 style={{ margin: 0 }}>{t("cat_categories")}</h3>
            {editable && (
              <button
                className="primary"
                onClick={() => setForm({ id: null, name: "", name_ar: null, parent_id: null, active: true })}
              >
                {t("cat_new_category")}
              </button>
            )}
          </div>
          {form && (
            <form className="card form" onSubmit={submit}>
              <label>
                {t("name")}
                <input required autoFocus value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} />
              </label>
              <label>
                {t("name_ar")}
                <input dir="rtl" value={form.name_ar ?? ""} onChange={(e) => setForm({ ...form, name_ar: e.target.value })} />
              </label>
              <label>
                {t("cat_parent")}
                <select
                  value={form.parent_id ?? ""}
                  onChange={(e) => setForm({ ...form, parent_id: e.target.value ? Number(e.target.value) : null })}
                >
                  <option value="">{t("cat_none")}</option>
                  {categories
                    .filter((c) => form.id === null || !below(c, form.id))
                    .map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.path}
                      </option>
                    ))}
                </select>
              </label>
              <label className="check">
                <input type="checkbox" checked={form.active} onChange={(e) => setForm({ ...form, active: e.target.checked })} />
                {t("cat_active")}
              </label>
              <div className="form-actions">
                <button type="submit" className="primary">{t("save")}</button>
                <button type="button" className="ghost" onClick={() => setForm(null)}>{t("cancel")}</button>
              </div>
            </form>
          )}
          {categories.length === 0 ? (
            <p className="empty">{t("nothing_yet")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("name")}</th>
                    <th>{t("name_ar")}</th>
                    <th className="num">{t("cat_count")}</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {categories.map((c) => (
                    <tr key={c.id} className={c.active ? "" : "off"}>
                      <td>
                        <span className="indent" style={{ width: c.depth * 20 }} />
                        {c.name}
                        {!c.active && <span className="badge off">{t("cat_inactive")}</span>}
                      </td>
                      <td dir="rtl">{c.name_ar}</td>
                      <td className="num">{c.templates}</td>
                      <td className="actions">
                        {editable && (
                          <button className="ghost" onClick={() => setForm({ ...c })}>
                            {t("edit")}
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <div className="page">
          <h3 style={{ margin: 0 }}>{t("cat_brands")}</h3>
          {editable && (
            <form className="toolbar" onSubmit={addBrand}>
              <input placeholder={t("cat_new_brand")} aria-label={t("cat_new_brand")} value={brandName}
                onChange={(e) => setBrandName(e.target.value)} />
              <input dir="rtl" placeholder={t("cat_brand_ar")} aria-label={t("cat_brand_ar")} value={brandAr}
                onChange={(e) => setBrandAr(e.target.value)} />
              <button type="submit">{t("save")}</button>
            </form>
          )}
          {brands.length === 0 ? (
            <p className="empty">{t("nothing_yet")}</p>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>{t("name")}</th>
                    <th>{t(lang === "ar" ? "cat_brand_latin" : "cat_brand_ar")}</th>
                    <th className="num">{t("cat_count")}</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {brands.map((b) => (
                    <tr key={b.id}>
                      <td>{inLang(lang, b.name, b.name_ar)}</td>
                      <td className="muted" dir={lang === "ar" ? "ltr" : "rtl"}>{lang === "ar" ? (b.name_ar ? b.name : "") : b.name_ar}</td>
                      <td className="num">{b.templates}</td>
                      <td className="actions">
                        {editable && (
                          <button className="ghost" onClick={() => renameBrand(b)}>
                            {t("edit")}
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </div>
    </>
  );
}

// A brand's name and its Arabic name (shown in the Arabic screens).
function BrandDialog({ brand, onSave, onClose }: {
  brand: Brand;
  onSave: (name: string, nameAr: string | null) => Promise<unknown>;
  onClose: () => void;
}) {
  const { t, catErr } = useCatT();
  const [name, setName] = useState(brand.name);
  const [nameAr, setNameAr] = useState(brand.name_ar ?? "");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    setBusy(true);
    try {
      await onSave(name.trim(), nameAr.trim() || null);
      onClose();
    } catch (x) {
      setError(catErr(x));
      setBusy(false);
    }
  }

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="brand-dialog-title" onClick={onClose}>
      <form className="card modal modal-form" onSubmit={submit} onClick={(e) => e.stopPropagation()}>
        <h2 id="brand-dialog-title">{t("cat_brand_edit")}</h2>
        <label>
          {t("name")}
          <input autoFocus required value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label>
          {t("cat_brand_ar")}
          <input dir="rtl" value={nameAr} onChange={(e) => setNameAr(e.target.value)} />
        </label>
        {error && <p className="msg error">{error}</p>}
        <div className="modal-actions">
          <button type="button" className="ghost" onClick={onClose}>{t("cancel")}</button>
          <button type="submit" className="primary" disabled={busy || !name.trim()}>{t("save")}</button>
        </div>
      </form>
    </div>
  );
}
