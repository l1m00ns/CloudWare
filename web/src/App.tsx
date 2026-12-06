import { lazy, Suspense, type ReactNode } from "react";
import { Navigate, Route, Routes, useLocation } from "react-router-dom";
import { useAuth } from "./lib/auth";
import { DashboardLayout, DashboardLoading } from "./components/Layout";
import { Home } from "./pages/Home";
import { Login } from "./pages/Login";
import { Setup } from "./pages/Setup";
import { NotFound } from "./pages/NotFound";
import { Storefront } from "./pages/Storefront";
import { OrderPage } from "./pages/OrderPage";

// The dashboard is split by route so the public storefront and landing page
// stay small. Each page is only downloaded when it is actually opened.
const Overview = lazy(() => import("./pages/Overview").then((m) => ({ default: m.Overview })));
const LaunchCenter = lazy(() =>
  import("./pages/LaunchCenter").then((m) => ({ default: m.LaunchCenter })),
);
const Orders = lazy(() => import("./pages/Orders").then((m) => ({ default: m.Orders })));
const Products = lazy(() => import("./pages/Products").then((m) => ({ default: m.Products })));
const Licensing = lazy(() => import("./pages/Licensing").then((m) => ({ default: m.Licensing })));
const Customers = lazy(() => import("./pages/Customers").then((m) => ({ default: m.Customers })));
const Growth = lazy(() => import("./pages/Growth").then((m) => ({ default: m.Growth })));
const Developers = lazy(() => import("./pages/Developers").then((m) => ({ default: m.Developers })));
const Settings = lazy(() => import("./pages/Settings").then((m) => ({ default: m.Settings })));
const Payments = lazy(() => import("./pages/Payments").then((m) => ({ default: m.Payments })));
const Email = lazy(() => import("./pages/Email").then((m) => ({ default: m.Email })));
const Domain = lazy(() => import("./pages/Domain").then((m) => ({ default: m.Domain })));
const Security = lazy(() => import("./pages/Security").then((m) => ({ default: m.Security })));
const Support = lazy(() => import("./pages/Support").then((m) => ({ default: m.Support })));
const ThemeStudio = lazy(() =>
  import("./pages/ThemeStudio").then((m) => ({ default: m.ThemeStudio })),
);
const ImportPage = lazy(() => import("./pages/Import").then((m) => ({ default: m.Import })));
const PatchNotes = lazy(() =>
  import("./pages/PatchNotes").then((m) => ({ default: m.PatchNotes })),
);

function RequireAuth({ children }: { children: ReactNode }) {
  const { session, loading, setupNeeded } = useAuth();
  const location = useLocation();

  if (loading) return <DashboardLoading />;
  if (setupNeeded) return <Navigate to="/setup" replace />;
  if (!session) {
    return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  }
  return <>{children}</>;
}

export function App() {
  return (
    <Suspense fallback={<DashboardLoading />}>
      <Routes>
      <Route path="/" element={<Home />} />
      <Route path="/login" element={<Login />} />
      <Route path="/setup" element={<Setup />} />

      <Route path="/s/:slug" element={<Storefront />} />
      <Route path="/s/:slug/order/:token" element={<OrderPage />} />
      <Route path="/embed/:slug" element={<Storefront embedded />} />

      <Route
        path="/app"
        element={
          <RequireAuth>
            <DashboardLayout />
          </RequireAuth>
        }
      >
        <Route index element={<Overview />} />
        <Route path="launch" element={<LaunchCenter />} />
        <Route path="orders" element={<Orders />} />
        <Route path="customers" element={<Customers />} />
        <Route path="growth" element={<Growth />} />
        <Route path="products" element={<Products />} />
        <Route path="theme" element={<ThemeStudio />} />
        <Route path="import" element={<ImportPage />} />
        <Route path="patchnotes" element={<PatchNotes />} />
        <Route path="licensing" element={<Licensing />} />
        <Route path="developers" element={<Developers />} />
        <Route path="support" element={<Support />} />
        <Route path="payments" element={<Payments />} />
        <Route path="email" element={<Email />} />
        <Route path="domain" element={<Domain />} />
        <Route path="security" element={<Security />} />
        <Route path="settings" element={<Settings />} />
      </Route>

        <Route path="*" element={<NotFound />} />
      </Routes>
    </Suspense>
  );
}
