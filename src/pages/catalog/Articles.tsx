import { useEffect, useState } from "react";
import { Brand, catalogApi, Category, Season, TemplateRow } from "../../api/catalog";
import { useAuth } from "../../auth";
import { useBusiness } from "../../business";
import { money } from "../../i18n";
import Icon from "../../components/Icon";
import ArticleForm from "./ArticleForm";
import ArticleSheet from "./ArticleSheet";
import Collections from "./Collections";
import { qty } from "../stock/common";
import { inLang, twoNames, useCatT } from "./common";

export default function Articles() {
  const { t, catErr, lang } = useCatT();
  const { allowed, can } = useAuth();
  // Seasons switched off (Administration › Activité): no collections tab, no season filter.
  const seasonsOn = useBusiness().on("seasons");
  const [query, setQuery] = useState("");
  const [categoryId, setCategoryId] = useState<number | null>(null);
  const [brandId, setBrandId] = useState<number | null>(null);
  // 0: the articles without a collection.
  const [seasonId, setSeasonId] = useState<number | null>(null);
  const [seasons, setSeasons] = useState<Season[]>([]);
  const [sub, setSub] = useState<"articles" | "collections">("articles");
  const [archived, setArchived] = useState(false);
  const [view, setView] = useState<"list" | "kanban">(() => (localStorage.getItem("articles_view") === "kanban" ? "kanban" : "list"));
  const pickView = (v: "list" | "kanban") => {
    localStorage.setItem("articles_view", v);
    setView(v);
  };
  const [list, setList] = useState<TemplateRow[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [brands, setBrands] = useState<Brand[]>([]);
  const [editing, setEditing] = useState<number | "new" | null>(null);
  // An existing article opens on its sheet; "Modifier" opens the form, which goes back to the sheet.
  const [viewing, setViewing] = useState<number | null>(null);
  const [error, setError] = useState("");

  const reload = () =>
    catalogApi
      .search({ query, category_id: categoryId, brand_id: brandId, archived, season_id: seasonId })
      .then(setList)
      .catch((x) => setError(catErr(x)));
  const reloadOptions = () => {
    catalogApi.listCategories().then(setCategories).catch(() => {});
    catalogApi.listBrands().then(setBrands).catch(() => {});
    catalogApi.listSeasons().then(setSeasons).catch(() => {});
  };
  useEffect(() => {
    if (sub === "articles") reload();
  }, [query, categoryId, brandId, archived, seasonId, sub]);
  useEffect(reloadOptions, []);

  async function toggle(row: TemplateRow) {
    if (row.active && !window.confirm(t("cat_confirm_archive", { name: row.name }))) return;
    try {
      await catalogApi.archiveTemplate(row.id, !row.active);
      reload();
    } catch (x) {
      setError(catErr(x));
    }
  }

  async function demo() {
    try {
      await catalogApi.seedDemo();
      setError("");
      reloadOptions();
      reload();
    } catch (x) {
      setError(catErr(x));
    }
  }

  if (editing !== null)
    return (
      <ArticleForm
        key={editing}
        id={editing === "new" ? null : editing}
        onOpen={(id) => setEditing(id)}
        categories={categories}
        brands={brands}
        onClose={() => {
          setEditing(null);
          reloadOptions();
          reload();
        }}
      />
    );
  if (viewing !== null)
    return <ArticleSheet key={viewing} id={viewing} onEdit={() => { setEditing(viewing); }} onClose={() => setViewing(null)} />;

  const subTabs = (
    <div className="segmented sub-tabs" role="tablist">
      {(["articles", "collections"] as const).map((k) => (
        <button key={k} role="tab" aria-selected={sub === k} className={sub === k ? "active" : ""}
          onClick={() => { setSub(k); if (k === "articles") reloadOptions(); }}>
          {t(k === "articles" ? "cat_sub_articles" : "cat_sub_collections")}
        </button>
      ))}
    </div>
  );
  if (sub === "collections" && seasonsOn)
    return (
      <>
        {subTabs}
        <Collections
          onOpen={(id, isArchived) => {
            setSeasonId(id);
            setArchived(isArchived);
            setSub("articles");
            reloadOptions();
          }}
        />
      </>
    );
  const seasonName = (r: TemplateRow) => inLang(lang, r.season, r.season_ar);

  // The server sorts by the French name; in Arabic the list follows the names shown.
  const shown = lang === "ar" ? [...list].sort((a, b) => twoNames(lang, a).main.localeCompare(twoNames(lang, b).main, "ar")) : list;
  const price = (r: TemplateRow) =>
    r.min_price === null ? "" : r.min_price === r.max_sale_price ? money(r.min_price) : `${money(r.min_price)} – ${money(r.max_sale_price!)}`;

  return (
    <>
      {seasonsOn && subTabs}
      <div className="toolbar">
        {allowed("product.edit") && (
          <button className="primary" onClick={() => setEditing("new")}>
            {t("cat_new_article")}
          </button>
        )}
        <input placeholder={t("search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        <select
          aria-label={t("cat_category")}
          value={categoryId ?? ""}
          onChange={(e) => setCategoryId(e.target.value ? Number(e.target.value) : null)}
        >
          <option value="">{t("cat_all_categories")}</option>
          {categories.map((c) => (
            <option key={c.id} value={c.id}>
              {inLang(lang, c.path, c.path_ar)}
            </option>
          ))}
        </select>
        <select
          aria-label={t("cat_brand")}
          value={brandId ?? ""}
          onChange={(e) => setBrandId(e.target.value ? Number(e.target.value) : null)}
        >
          <option value="">{t("cat_all_brands")}</option>
          {brands.map((b) => (
            <option key={b.id} value={b.id}>
              {inLang(lang, b.name, b.name_ar)}
            </option>
          ))}
        </select>
        {seasonsOn && (seasons.length > 0 || seasonId !== null) && (
          <select
            aria-label={t("cat_season")}
            value={seasonId ?? ""}
            onChange={(e) => setSeasonId(e.target.value === "" ? null : Number(e.target.value))}
          >
            <option value="">{t("cat_all_seasons")}</option>
            {seasons.map((s) => (
              <option key={s.id} value={s.id}>
                {inLang(lang, s.name, s.name_ar)}
                {s.active ? "" : ` (${t("col_archived")})`}
              </option>
            ))}
            <option value="0">{t("cat_no_season")}</option>
          </select>
        )}
        <label className="check">
          <input type="checkbox" checked={archived} onChange={(e) => setArchived(e.target.checked)} />
          {t("cat_show_archived")}
        </label>
        <span className="spacer" />
        <div className="segmented view-switch">
          <button className={view === "list" ? "active" : ""} title={t("cat_view_list")} aria-label={t("cat_view_list")} onClick={() => pickView("list")}>
            <Icon name="list" size={18} />
          </button>
          <button className={view === "kanban" ? "active" : ""} title={t("cat_view_kanban")} aria-label={t("cat_view_kanban")} onClick={() => pickView("kanban")}>
            <Icon name="grid" size={18} />
          </button>
        </div>
        {list.length === 0 && !query && !archived && can("admin.settings") && (
          <button onClick={demo}>{t("demo_data")}</button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}

      {list.length === 0 ? (
        <p className="empty">{t("nothing_yet")}</p>
      ) : view === "kanban" ? (
        <div className="kanban">
          {shown.map((r) => (
            <button key={r.id} className={"kanban-card" + (r.active ? "" : " off")} onClick={() => setViewing(r.id)}>
              <span className="kanban-avatar">{twoNames(lang, r).main.trim().charAt(0).toUpperCase()}</span>
              <span className="kanban-body">
                <strong>{twoNames(lang, r).main}</strong>
                {twoNames(lang, r).other && <span className="muted" dir={twoNames(lang, r).otherDir}>{twoNames(lang, r).other}</span>}
                <span className="muted small">{[inLang(lang, r.category, r.category_ar), inLang(lang, r.brand, r.brand_ar), seasonName(r)].filter(Boolean).join(" · ")}</span>
                <span className="kanban-tags">
                  {r.variants > 1 && <span className="badge off">{t("cat_variants_n", { n: r.variants })}</span>}
                  {r.by_weight && <span className="badge ok">{t("cat_by_weight_badge")}</span>}
                  {r.service && <span className="badge ok">{t("cat_service_badge")}</span>}
                  {r.below_cost > 0 && <span className="badge warn">{t("cat_below_cost")}</span>}
                </span>
              </span>
              <span className="kanban-foot">
                <strong>{price(r)}</strong>
                {r.service ? null : r.stock_qty === null ? (
                  <span className="badge off">{t("stk_blind_on")}</span>
                ) : (
                  <span className={"badge " + (r.stock_qty <= 0 ? "danger" : "ok")}>
                    {qty(r.stock_qty)} {r.uom === "unit" ? "" : t(r.uom === "kg" ? "cat_uom_kg" : "cat_uom_l")}
                  </span>
                )}
              </span>
            </button>
          ))}
        </div>
      ) : (
        <div className="table-wrap">
          <table className="table articles">
            <thead>
              <tr>
                <th>{t("name")}</th>
                <th>{t("cat_category")}</th>
                <th>{t("cat_brand")}</th>
                <th>{t("barcode")}</th>
                <th className="num">{t("cat_price")}</th>
                <th className="num">{t("tva")}</th>
                <th className="num">{t("stock")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {shown.map((r) => (
                <tr key={r.id} className={"clickable" + (r.active ? "" : " off")} onClick={() => setViewing(r.id)}>
                  <td>
                    {twoNames(lang, r).main}
                    {r.variants > 1 && <span className="badge off">{t("cat_variants_n", { n: r.variants })}</span>}
                    {r.by_weight && <span className="badge ok">{t("cat_by_weight_badge")}</span>}
                    {r.service && <span className="badge ok">{t("cat_service_badge")}</span>}
                    {r.max_price !== null && <span className="badge off">{t("cat_capped")}</span>}
                    {r.below_cost > 0 && <span className="badge warn">{t("cat_below_cost")}</span>}
                    {twoNames(lang, r).other && (
                      <div className="muted small" dir={twoNames(lang, r).otherDir}>
                        {twoNames(lang, r).other}
                      </div>
                    )}
                  </td>
                  <td className="muted">
                    {inLang(lang, r.category, r.category_ar)}
                    {r.season && <div className="small season-tag">{seasonName(r)}</div>}
                  </td>
                  <td className="muted">{inLang(lang, r.brand, r.brand_ar)}</td>
                  <td className="muted">{r.barcode}</td>
                  <td className="num">{price(r)}</td>
                  <td className="num">{r.tva_rate} %</td>
                  <td className="num">
                    {r.service ? <span className="muted">—</span> : r.stock_qty === null ? t("stk_blind_on") : <>{qty(r.stock_qty)} {r.uom === "unit" ? "" : t(r.uom === "kg" ? "cat_uom_kg" : "cat_uom_l")}</>}
                  </td>
                  <td className="actions" onClick={(e) => e.stopPropagation()}>
                    {allowed("product.edit") && (
                      <button className="ghost" onClick={() => toggle(r)}>
                        {t(r.active ? "cat_archive" : "cat_restore")}
                      </button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
