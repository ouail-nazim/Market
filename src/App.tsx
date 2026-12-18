import { ComponentType, useCallback, useEffect, useMemo, useRef, useState } from "react";
import "@fontsource-variable/inter";
import "@fontsource-variable/noto-sans-arabic";
import "./App.css";
import { api, device, Hello, Me, session, setApprovalHandler, setDeviceRefusedHandler, setSessionEndHandler } from "./api";
import { Auth, AuthContext, makeAuth } from "./auth";
import { Business, businessApi, Feature } from "./api/business";
import { ALL_ON, BusinessContext, keepBusiness } from "./business";
import ApprovalDialog from "./components/ApprovalDialog";
import BrandLogo from "./components/BrandLogo";
import Icon, { IconName } from "./components/Icon";
import { SectionSlot } from "./components/Sections";
import UserMenu from "./components/UserMenu";
import LicenceBanner from "./components/LicenceBanner";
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
import Station from "./pages/Station";
import Count from "./pages/stock/Count";
import Stock from "./pages/stock/Stock";
import { listen } from "@tauri-apps/api/event";
import { inTauri, station } from "./station";
import Pairing from "./pages/Pairing";
import { applyBranding, Branding, BrandingContext, cacheBranding, cachedBranding } from "./theme";

// Colours and name of the shop from the last visit, before the first paint.
const firstBranding = cachedBranding();
applyBranding(firstBranding);

// feature: hidden while that feature is switched off (Administration › Activité).
const PAGES: { key: Key; icon: IconName; view: ComponentType; visible: (a: Auth) => boolean; feature?: Feature }[] = [
  // An office PC or a phone without a register has no till (Admin › Postes).
  { key: "pos", icon: "pos", view: Pos, visible: (a) => a.allowed("pos.sell") && a.me.post?.has_till !== false },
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
  { key: "sav", icon: "wrench", view: Sav, visible: (a) => a.allowed("sav.view") || a.allowed("sav.edit"), feature: "sav" },
  {
    key: "reservations",
    icon: "cart",
    view: Reservations,
    visible: (a) => a.allowed("reservation.view") || a.allowed("reservation.edit"),
    feature: "reservations",
  },
  { key: "reports", icon: "chart", view: Reports, visible: (a) => a.allowed("report.sales") || a.allowed("report.own_register") },
  {
    key: "admin",
    icon: "admin",
    view: Admin,
    visible: (a) => ["admin.users", "admin.roles", "admin.settings", "admin.devices", "admin.audit"].some(a.can),
  },
];

type Phase = "loading" | "offline" | "station" | "pairing" | "setup" | "login" | "app";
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
  // Desktop app: role of this PC chosen, and the answer of the server while it waits for the admin.
  const [hasRole, setHasRole] = useState(false);
  const [pairing, setPairing] = useState<Hello | null>(null);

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
    try {
      if (inTauri) {
        const info = await station.get();
        setHasRole(!!info.config.role);
        if (!info.config.role) return setPhase("station");
        // The post id of the desktop app is the one of config.json, whatever the screens keep.
        const kind = info.config.role === "server" ? "server" : info.config.kind ?? "till";
        device.configure({ id: info.config.device_id, kind, name: kind === "server" ? translate(lang, "dev_server_name") : info.hostname });
      }
      api.branding().then(keepBranding, () => {});
      // Every post (desktop app, browser, phone) works once the admin accepted it (Admin › Postes).
      // An older server without posts answers with an error: it lets everybody in.
      const hello = await api.deviceHello().catch((e) => {
        if (e === "server_unreachable") throw e;
        return null;
      });
      if (hello && hello.status !== "approved") {
        session.clear();
        setMe(null);
        setPairing(hello);
        return setPhase("pairing");
      }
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
    if (phase !== "offline" && phase !== "pairing") return;
    const timer = setInterval(start, 3000);
    return () => clearInterval(timer);
  }, [phase, start]);

  useEffect(() => {
    setSessionEndHandler(() => {
      setMe(null);
      setPhase("login");
    });
    // Revoked or no longer accepted: back to the pairing screen at once.
    setDeviceRefusedHandler(() => {
      setMe(null);
      start();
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

  // Tray menu of the server PC: "Type de poste…".
  useEffect(() => {
    if (!inTauri) return;
    const off = listen("station-open", () => setPhase("station"));
    return () => void off.then((f) => f());
  }, []);
  const stationDone = () => {
    session.clear();
    setMe(null);
    setPhase("loading");
    start();
  };

  // Heartbeat of the post ("en ligne" in Admin › Postes); a revoked post leaves at once.
  useEffect(() => {
    if (phase !== "app") return;
    const timer = setInterval(() => {
      api.deviceHello().then(
        (h) => {
          if (h.status !== "approved") {
            session.clear();
            setMe(null);
            start();
          }
        },
        () => {},
      );
    }, 30000);
    return () => clearInterval(timer);
  }, [phase, start]);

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

  // The type of shop and its switches, read again after each sign-in and after Administration › Activité.
  const [business, setBusiness] = useState<Business>(ALL_ON);
  const loadBusiness = useCallback(() => {
    businessApi.settings().then((b) => (keepBusiness(b), setBusiness(b)), () => {});
  }, []);
  useEffect(() => {
    if (me) loadBusiness();
  }, [me?.id, loadBusiness]);
  const businessState = useMemo(() => ({ business, reload: loadBusiness }), [business, loadBusiness]);

  const pages = auth ? PAGES.filter((p) => p.visible(auth) && (!p.feature || business.features[p.feature] !== false)) : [];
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
            {inTauri && <button onClick={() => setPhase("station")}>{t("station_change")}</button>}
          </div>
        </div>
      )}
      {phase === "station" && <Station onDone={stationDone} onCancel={hasRole ? start : null} />}
      {phase === "pairing" && pairing && (
        <Pairing
          hello={pairing}
          extra={inTauri && <button onClick={() => setPhase("station")}>{t("station_change")}</button>}
        />
      )}
      {phase !== "app" && phase !== "loading" && (
        <div className="auth-tools">
          <button className="icon-btn" title={t(theme === "dark" ? "theme_light" : "theme_dark")} onClick={toggleTheme}>
            <Icon name={theme === "dark" ? "sun" : "moon"} />
          </button>
          <button onClick={toggleLang}>
            <Icon name="lang" size={18} /> {t("other_language")}
          </button>
          {inTauri && hasRole && phase !== "station" && (
            <button onClick={() => setPhase("station")}>{t("station_change")}</button>
          )}
        </div>
      )}
      {phase === "setup" && <Setup onDone={start} />}
      {phase === "login" && <Login onDone={start} />}
      {phase === "app" && auth && (
        <AuthContext.Provider value={auth}>
        <BusinessContext.Provider value={businessState}>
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
              <LicenceBanner />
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
        </BusinessContext.Provider>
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
