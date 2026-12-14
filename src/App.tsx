import { ComponentType, useCallback, useEffect, useMemo, useRef, useState } from "react";
import "@fontsource-variable/inter";
import "@fontsource-variable/noto-sans-arabic";
import "./App.css";
import { api, Me, session, setApprovalHandler, setSessionEndHandler } from "./api";
import { Auth, AuthContext, makeAuth } from "./auth";
import ApprovalDialog from "./components/ApprovalDialog";
import BrandLogo from "./components/BrandLogo";
import Icon, { IconName } from "./components/Icon";
import { SectionSlot } from "./components/Sections";
import UserMenu from "./components/UserMenu";
import { Key, Lang, LangContext, translate } from "./i18n";
import Admin from "./pages/admin/Admin";
import Customers from "./pages/Customers";
import Purchases from "./pages/purchases/Purchases";
import Reports from "./pages/reports/Reports";
import Sav from "./pages/sav/Sav";
import Reservations from "./pages/reservations/Reservations";
import Login from "./pages/Login";
import Pos from "./pages/Pos";
import Products from "./pages/Products";
import Setup from "./pages/Setup";
import Count from "./pages/stock/Count";
import Stock from "./pages/stock/Stock";
import { applyBranding, Branding, BrandingContext, cacheBranding, cachedBranding } from "./theme";

// Colours and name of the shop from the last visit, before the first paint.
const firstBranding = cachedBranding();
applyBranding(firstBranding);

const PAGES: { key: Key; icon: IconName; view: ComponentType; visible: (a: Auth) => boolean }[] = [
  { key: "pos", icon: "pos", view: Pos, visible: (a) => a.allowed("pos.sell") },
  { key: "products", icon: "products", view: Products, visible: (a) => a.allowed("stock.view") },
  { key: "stock", icon: "stock", view: Stock, visible: (a) => a.allowed("stock.view") },
  { key: "count", icon: "barcode", view: Count, visible: (a) => a.allowed("stock.count") },
  {
    key: "customers",
    icon: "customers",
    view: Customers,
    visible: (a) => ["pos.sell", "customer.create", "customer.edit"].some(a.allowed),
  },
  { key: "purchases", icon: "truck", view: Purchases, visible: (a) => a.allowed("purchase.view") },
  { key: "sav", icon: "wrench", view: Sav, visible: (a) => a.allowed("sav.view") || a.allowed("sav.edit") },
  {
    key: "reservations",
    icon: "cart",
    view: Reservations,
    visible: (a) => a.allowed("reservation.view") || a.allowed("reservation.edit"),
  },
  { key: "reports", icon: "chart", view: Reports, visible: (a) => a.allowed("report.sales") || a.allowed("report.own_register") },
  {
    key: "admin",
    icon: "admin",
    view: Admin,
    visible: (a) => ["admin.users", "admin.roles", "admin.settings", "admin.audit"].some(a.can),
  },
];

type Phase = "loading" | "offline" | "setup" | "login" | "app";
type Theme = "light" | "dark";

const systemTheme = (): Theme => (window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light");

export default function App() {
  // The device's own choice wins; without one, the shop's default language.
  const [lang, setLang] = useState<Lang>(() => (localStorage.getItem("lang") as Lang) || firstBranding.language);
  const [branding, setBranding] = useState<Branding>(firstBranding);
  const [preview, setPreview] = useState<Branding | null>(null);
  const shown = preview ?? branding;
  const [phase, setPhase] = useState<Phase>("loading");
  const [me, setMe] = useState<Me | null>(null);
  // The last app opened on this computer comes back after a reload (if the user may still open it).
  const [page, setPageState] = useState<Key>(() => (localStorage.getItem("page") as Key) || "pos");
  const setPage = useCallback((k: Key) => {
    localStorage.setItem("page", k);
    setPageState(k);
  }, []);
  const [approvalFor, setApprovalFor] = useState<string | null>(null);
  const approvalResolve = useRef<(v: string | null) => void>(() => {});
  const [theme, setTheme] = useState<Theme>(() => (localStorage.getItem("theme") as Theme) || systemTheme());
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem("menu") === "rail");
  const [slot, setSlot] = useState<HTMLElement | null>(null);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  const toggleTheme = () => {
    const next = theme === "dark" ? "light" : "dark";
    localStorage.setItem("theme", next);
    setTheme(next);
  };

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
  }, [lang]);
  const toggleLang = () => {
    const next = lang === "fr" ? "ar" : "fr";
    localStorage.setItem("lang", next);
    setLang(next);
  };

  useEffect(() => applyBranding(shown), [shown]);
  const keepBranding = useCallback((b: Branding) => {
    cacheBranding(b);
    setBranding(b);
    if (!localStorage.getItem("lang")) setLang(b.language);
  }, []);
  const brandingState = useMemo(
    () => ({
      branding: shown,
      stored: branding,
      preview: setPreview,
      saved: (b: Branding) => (setPreview(null), keepBranding(b)),
    }),
    [shown, branding, keepBranding],
  );

  // The session is kept while the server is unreachable: the user goes back where they were.
  const start = useCallback(async () => {
    api.branding().then(keepBranding, () => {});
    try {
      if (session.get()) {
        try {
          setMe(await api.me());
          return setPhase("app");
        } catch (e) {
          if (e === "server_unreachable") throw e;
          session.clear();
        }
      }
      const { needs_setup } = await api.setupStatus();
      setPhase(needs_setup ? "setup" : "login");
    } catch {
      setPhase("offline");
    }
  }, [keepBranding]);

  useEffect(() => {
    if (phase !== "offline") return;
    const timer = setInterval(start, 3000);
    return () => clearInterval(timer);
  }, [phase, start]);

  useEffect(() => {
    setSessionEndHandler(() => {
      setMe(null);
      setPhase("login");
    });
    setApprovalHandler(
      (action) =>
        new Promise((resolve) => {
          approvalResolve.current = resolve;
          setApprovalFor(action);
        }),
    );
    start();
  }, [start]);

  const auth = useMemo(() => {
    if (!me) return null;
    return makeAuth(
      me,
      async () => setMe(await api.me()),
      async () => {
        await api.logout().catch(() => {});
        session.clear();
        setMe(null);
        setPhase("login");
      },
    );
  }, [me]);

  const pages = auth ? PAGES.filter((p) => p.visible(auth)) : [];
  useEffect(() => {
    if (pages.length && !pages.some((p) => p.key === page)) setPageState(pages[0].key);
  }, [pages, page]);

  const View = pages.find((p) => p.key === page)?.view;
  const t = (k: Key) => translate(lang, k);

  return (
    <LangContext.Provider value={lang}>
    <BrandingContext.Provider value={brandingState}>
      {phase === "offline" && (
        <div className="auth-screen">
          <div className="card auth-card">
            <div className="auth-brand"><BrandLogo />{shown.name}</div>
            <h1>{t("server_unreachable_title")}</h1>
            <p className="muted">{t("err_server_unreachable")}</p>
            <button className="primary" onClick={start}>
              {t("retry")}
            </button>
          </div>
        </div>
      )}
      {phase !== "app" && phase !== "loading" && (
        <div className="auth-tools">
          <button className="icon-btn" title={t(theme === "dark" ? "theme_light" : "theme_dark")} onClick={toggleTheme}>
            <Icon name={theme === "dark" ? "sun" : "moon"} />
          </button>
          <button onClick={toggleLang}>
            <Icon name="lang" size={18} /> {t("other_language")}
          </button>
        </div>
      )}
      {phase === "setup" && <Setup onDone={start} />}
      {phase === "login" && <Login onDone={start} />}
      {phase === "app" && auth && (
        <AuthContext.Provider value={auth}>
          <div className={`app${collapsed || page === "pos" ? " rail" : ""}`}>
            <aside className="drawer">
              <div className="drawer-brand">
                <BrandLogo />
                <span className="label">{shown.name}</span>
              </div>
              <nav className="drawer-nav">
                {pages.map((p) => (
                  <button key={p.key} className={page === p.key ? "active" : ""} title={t(p.key)} onClick={() => setPage(p.key)}>
                    <span className="ind"><Icon name={p.icon} /></span>
                    <span className="label">{t(p.key)}</span>
                  </button>
                ))}
              </nav>
              <div className="drawer-foot">
                <button title={t(theme === "dark" ? "theme_light" : "theme_dark")} onClick={toggleTheme}>
                  <span className="ind"><Icon name={theme === "dark" ? "sun" : "moon"} /></span>
                  <span className="label">{t(theme === "dark" ? "theme_light" : "theme_dark")}</span>
                </button>
                <button title={t("other_language")} onClick={toggleLang}>
                  <span className="ind"><Icon name="lang" /></span>
                  <span className="label">{t("other_language")}</span>
                </button>
                {page !== "pos" && (
                  <button title={t(collapsed ? "menu_expand" : "menu_collapse")}
                    onClick={() => {
                      localStorage.setItem("menu", collapsed ? "drawer" : "rail");
                      setCollapsed(!collapsed);
                    }}>
                    <span className="ind"><Icon name="menu" /></span>
                    <span className="label">{t(collapsed ? "menu_expand" : "menu_collapse")}</span>
                  </button>
                )}
              </div>
            </aside>
            <div className="main">
              <header className="topbar">
                <div className="topbar-row">
                  <h1 className="topbar-title">
                    <span className="muted">{shown.name}</span>
                    <Icon name="chevron" size={16} />
                    {t(page)}
                  </h1>
                  <span className="spacer" />
                  {auth.me.stores.length > 1 && (
                    <label className="store-select">
                      <Icon name="store" size={18} />
                      <select
                        aria-label={t("store")}
                        value={auth.me.store_id ?? ""}
                        onChange={async (e) => setMe(await api.switchStore(Number(e.target.value)))}
                      >
                        {auth.me.stores.map((s) => (
                          <option key={s.id} value={s.id}>
                            {s.name}
                          </option>
                        ))}
                      </select>
                    </label>
                  )}
                  <UserMenu />
                  <button className="icon-btn" title={t("logout")} aria-label={t("logout")} onClick={auth.logout}>
                    <Icon name="logout" />
                  </button>
                </div>
                <div className="topbar-sections" ref={setSlot} />
              </header>
              <SectionSlot.Provider value={slot}>
                <main className={`content content-${page}`}>{View && <View key={page + (auth.me.store_id ?? "")} />}</main>
              </SectionSlot.Provider>
            </div>
          </div>
        </AuthContext.Provider>
      )}
      {approvalFor && (
        <ApprovalDialog
          action={approvalFor}
          onClose={(approval) => {
            setApprovalFor(null);
            approvalResolve.current(approval);
          }}
        />
      )}
    </BrandingContext.Provider>
    </LangContext.Provider>
  );
}
