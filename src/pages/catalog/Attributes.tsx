import { useEffect, useState } from "react";
import { Attribute, catalogApi } from "../../api/catalog";
import { useAuth } from "../../auth";
import { useCatT } from "./common";

export default function Attributes() {
  const { t, catErr } = useCatT();
  const { allowed } = useAuth();
  const editable = allowed("product.edit");
  const [list, setList] = useState<Attribute[]>([]);
  const [error, setError] = useState("");
  const [ok, setOk] = useState("");

  const reload = () => catalogApi.listAttributes().then(setList).catch((x) => setError(catErr(x)));
  useEffect(() => {
    reload();
  }, []);

  const update = (i: number, a: Attribute) => setList(list.map((x, j) => (j === i ? a : x)));

  async function save(a: Attribute) {
    setOk("");
    try {
      await catalogApi.saveAttribute(a);
      setError("");
      setOk(t("adm_saved"));
      reload();
    } catch (x) {
      setError(catErr(x));
    }
  }

  return (
    <>
      <div className="toolbar">
        <span className="help">{t("cat_attr_example")}</span>
        {editable && (
          <button
            className="primary"
            onClick={() => setList([...list, { id: null, name: "", name_ar: null, values: [{ id: null, name: "", name_ar: null }] }])}
          >
            {t("cat_new_attribute")}
          </button>
        )}
      </div>
      {error && <p className="msg error">{error}</p>}
      {ok && <p className="msg ok">{ok}</p>}
      {list.length === 0 && <p className="empty">{t("nothing_yet")}</p>}
      <div className="attr-cards">
        {list.map((a, i) => (
          <fieldset key={a.id ?? `new${i}`} className="card" disabled={!editable}>
            <div className="value-line values">
              <input placeholder={t("name")} value={a.name} onChange={(e) => update(i, { ...a, name: e.target.value })} />
              <input
                dir="rtl"
                placeholder={t("name_ar")}
                value={a.name_ar ?? ""}
                onChange={(e) => update(i, { ...a, name_ar: e.target.value })}
              />
            </div>
            <strong className="muted">{t("cat_values")}</strong>
            <div className="values">
              {a.values.map((v, k) => {
                const setValue = (p: Partial<typeof v>) =>
                  update(i, { ...a, values: a.values.map((x, j) => (j === k ? { ...x, ...p } : x)) });
                return (
                  <div key={v.id ?? `n${k}`} className="value-line">
                    <input value={v.name} placeholder={t("name")} onChange={(e) => setValue({ name: e.target.value })} />
                    <input
                      dir="rtl"
                      value={v.name_ar ?? ""}
                      placeholder={t("name_ar")}
                      onChange={(e) => setValue({ name_ar: e.target.value })}
                    />
                    {v.used ? (
                      <span className="hint">{t("cat_used_n", { n: v.used })}</span>
                    ) : (
                      editable && (
                        <button
                          type="button"
                          className="ghost"
                          onClick={() => update(i, { ...a, values: a.values.filter((_, j) => j !== k) })}
                        >
                          {t("cat_remove")}
                        </button>
                      )
                    )}
                  </div>
                );
              })}
            </div>
            {editable && (
              <div className="toolbar">
                <button
                  type="button"
                  className="ghost"
                  onClick={() => update(i, { ...a, values: [...a.values, { id: null, name: "", name_ar: null }] })}
                >
                  {t("cat_add_value")}
                </button>
                <button type="button" className="primary" onClick={() => save(a)}>
                  {t("save")}
                </button>
              </div>
            )}
          </fieldset>
        ))}
      </div>
    </>
  );
}
