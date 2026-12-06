import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  AppWindow,
  Ban,
  CalendarPlus,
  Copy,
  Fingerprint,
  KeyRound,
  Laptop,
  Pause,
  Play,
  Plus,
  RefreshCcw,
  RotateCcw,
  Search,
  Settings2,
  ShieldCheck,
  Smartphone,
  Trash2,
  UploadCloud,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { date, relative } from "../lib/format";
import type {
  Application,
  AppVariable,
  AppVersion,
  Device,
  License,
  LicenseDetail,
  LicenseSession,
} from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  ConfirmModal,
  CopyButton,
  Drawer,
  EmptyState,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatusBadge,
  Textarea,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";

type Tab = "licenses" | "applications" | "sessions";

interface StoreSession {
  id: string;
  license_id: string;
  device_id: string;
  app_name: string;
  key_masked: string;
  hwid_masked: string | null;
  app_version: string | null;
  created_at: string;
  last_seen_at: string;
  expires_at: string;
}

type ConfirmAction = "ban" | "pause" | "activate" | "reset" | "rotate";

const STATUS_FILTERS = [
  ["", "Toutes"],
  ["active", "Actives"],
  ["inactive", "Inactives"],
  ["paused", "En pause"],
  ["banned", "Bannies"],
  ["expired", "Expirées"],
];

export function Licensing() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<Tab>("licenses");
  const [appFilter, setAppFilter] = useState("");
  const [statusFilter, setStatusFilter] = useState("");
  const [search, setSearch] = useState("");
  const [selectedLicenseId, setSelectedLicenseId] = useState<string | null>(null);
  const [createAppOpen, setCreateAppOpen] = useState(false);
  const [generateOpen, setGenerateOpen] = useState(false);
  const [secretReveal, setSecretReveal] = useState<{ title: string; secret: string } | null>(null);
  const [generatedKeys, setGeneratedKeys] = useState<string[] | null>(null);
  const [confirmAction, setConfirmAction] = useState<ConfirmAction | null>(null);
  const [extendOpen, setExtendOpen] = useState(false);
  const [extendDays, setExtendDays] = useState("30");
  const [appConfig, setAppConfig] = useState<Application | null>(null);
  const [appTab, setAppTab] = useState<"settings" | "versions" | "variables">("settings");
  const [appSettings, setAppSettings] = useState({
    name: "",
    version: "",
    status: "active",
    hwid_lock: true,
    force_hwid: true,
    min_hwid_len: "8",
    trial_enabled: false,
    trial_days: "7",
    update_url: "",
  });
  const [versionForm, setVersionForm] = useState({
    version: "",
    channel: "stable",
    download_url: "",
    notes: "",
    mandatory: false,
  });
  const [variableForm, setVariableForm] = useState({ key: "", value: "", sensitive: false });
  const [appForm, setAppForm] = useState({
    name: "",
    version: "1.0.0",
    hwid_lock: true,
    force_hwid: true,
    min_hwid_len: "8",
    trial_enabled: false,
    trial_days: "7",
    update_url: "",
  });
  const [genForm, setGenForm] = useState({
    app_id: "",
    license_type: "days",
    duration: "30",
    max_devices: "1",
    count: "1",
    plan: "default",
    features: "",
    customer_email: "",
    note: "",
  });

  const appsQuery = useQuery({
    queryKey: ["applications", store.id],
    queryFn: () => api<{ applications: Application[] }>(`/v1/stores/${store.id}/applications`),
  });

  const licensesQuery = useQuery({
    queryKey: ["licenses", store.id, appFilter, statusFilter, search],
    queryFn: () => {
      const params = new URLSearchParams({ limit: "300" });
      if (appFilter) params.set("app_id", appFilter);
      if (statusFilter) params.set("status", statusFilter);
      if (search) params.set("q", search);
      return api<{ licenses: License[]; total: number }>(
        `/v1/stores/${store.id}/licenses?${params.toString()}`,
      );
    },
  });

  const detailQuery = useQuery({
    queryKey: ["license", store.id, selectedLicenseId],
    queryFn: () => api<LicenseDetail>(`/v1/stores/${store.id}/licenses/${selectedLicenseId}`),
    enabled: Boolean(selectedLicenseId),
  });

  const sessionsQuery = useQuery({
    queryKey: ["sessions", store.id],
    queryFn: () => api<{ sessions: StoreSession[] }>(`/v1/stores/${store.id}/sessions`),
    enabled: tab === "sessions",
  });

  const versionsQuery = useQuery({
    queryKey: ["versions", store.id, appConfig?.id],
    queryFn: () =>
      api<{ versions: AppVersion[] }>(
        `/v1/stores/${store.id}/applications/${appConfig?.id}/versions`,
      ),
    enabled: Boolean(appConfig) && appTab === "versions",
  });

  const variablesQuery = useQuery({
    queryKey: ["variables", store.id, appConfig?.id],
    queryFn: () =>
      api<{ variables: AppVariable[] }>(
        `/v1/stores/${store.id}/applications/${appConfig?.id}/variables`,
      ),
    enabled: Boolean(appConfig) && appTab === "variables",
  });

  const createAppMutation = useMutation({
    mutationFn: () =>
      api<{ application: Application; secret: string }>(
        `/v1/stores/${store.id}/applications`,
        {
          method: "POST",
          json: {
            name: appForm.name,
            version: appForm.version,
            hwid_lock: appForm.hwid_lock,
            force_hwid: appForm.force_hwid,
            min_hwid_len: Number(appForm.min_hwid_len),
            trial_enabled: appForm.trial_enabled,
            trial_days: Number(appForm.trial_days),
            update_url: appForm.update_url,
          },
        },
      ),
    onSuccess: (data) => {
      setCreateAppOpen(false);
      setAppForm({
        name: "",
        version: "1.0.0",
        hwid_lock: true,
        force_hwid: true,
        min_hwid_len: "8",
        trial_enabled: false,
        trial_days: "7",
        update_url: "",
      });
      setSecretReveal({ title: `Secret de ${data.application.name}`, secret: data.secret });
      queryClient.invalidateQueries({ queryKey: ["applications", store.id] });
    },
    onError: (cause) => toast.error("Création impossible", errorMessage(cause)),
  });

  const generateMutation = useMutation({
    mutationFn: () =>
      api<{ keys: string[]; licenses: License[] }>(
        `/v1/stores/${store.id}/licenses/generate`,
        {
          method: "POST",
          json: {
            app_id: genForm.app_id,
            license_type: genForm.license_type,
            duration:
              genForm.license_type === "lifetime" ? null : Number(genForm.duration),
            max_devices: Number(genForm.max_devices),
            count: Number(genForm.count),
            plan: genForm.plan,
            features: genForm.features
              .split(",")
              .map((feature) => feature.trim())
              .filter(Boolean),
            customer_email: genForm.customer_email,
            note: genForm.note,
          },
        },
      ),
    onSuccess: (data) => {
      setGenerateOpen(false);
      setGeneratedKeys(data.keys);
      queryClient.invalidateQueries({ queryKey: ["licenses", store.id] });
      queryClient.invalidateQueries({ queryKey: ["applications", store.id] });
      queryClient.invalidateQueries({ queryKey: ["analytics", store.id] });
    },
    onError: (cause) => toast.error("Génération impossible", errorMessage(cause)),
  });

  const statusMutation = useMutation({
    mutationFn: ({ licenseId, status }: { licenseId: string; status: string }) =>
      api(`/v1/stores/${store.id}/licenses/${licenseId}/status`, {
        method: "POST",
        json: { status },
      }),
    onSuccess: () => {
      setConfirmAction(null);
      toast.success("Licence mise à jour", "Les sessions concernées ont été révoquées si nécessaire.");
      queryClient.invalidateQueries({ queryKey: ["licenses", store.id] });
      queryClient.invalidateQueries({ queryKey: ["license", store.id] });
      queryClient.invalidateQueries({ queryKey: ["applications", store.id] });
      queryClient.invalidateQueries({ queryKey: ["sessions", store.id] });
    },
    onError: (cause) => toast.error("Action impossible", errorMessage(cause)),
  });

  const extendMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/licenses/${selectedLicenseId}/extend`, {
        method: "POST",
        json: { hours: Math.round(Number(extendDays) * 24) },
      }),
    onSuccess: () => {
      toast.success("Licence prolongée");
      setExtendOpen(false);
      queryClient.invalidateQueries({ queryKey: ["license", store.id] });
      queryClient.invalidateQueries({ queryKey: ["licenses", store.id] });
    },
    onError: (cause) => toast.error("Extension impossible", errorMessage(cause)),
  });

  const resetMutation = useMutation({
    mutationFn: () =>
      api<{ devices_removed: number }>(
        `/v1/stores/${store.id}/licenses/${selectedLicenseId}/reset-hwid`,
        { method: "POST", json: {} },
      ),
    onSuccess: (result) => {
      toast.success(
        "HWID réinitialisé",
        `${result.devices_removed} appareil${result.devices_removed > 1 ? "s" : ""} retiré${result.devices_removed > 1 ? "s" : ""}.`,
      );
      setConfirmAction(null);
      queryClient.invalidateQueries({ queryKey: ["license", store.id] });
      queryClient.invalidateQueries({ queryKey: ["licenses", store.id] });
      queryClient.invalidateQueries({ queryKey: ["applications", store.id] });
    },
    onError: (cause) => toast.error("Reset impossible", errorMessage(cause)),
  });

  const updateAppMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/applications/${appConfig?.id}`, {
        method: "PATCH",
        json: {
          name: appSettings.name,
          version: appSettings.version,
          status: appSettings.status,
          hwid_lock: appSettings.hwid_lock,
          force_hwid: appSettings.force_hwid,
          min_hwid_len: Number(appSettings.min_hwid_len),
          trial_enabled: appSettings.trial_enabled,
          trial_days: Number(appSettings.trial_days),
          update_url: appSettings.update_url,
        },
      }),
    onSuccess: () => {
      toast.success("Application mise à jour");
      queryClient.invalidateQueries({ queryKey: ["applications", store.id] });
    },
    onError: (cause) => toast.error("Mise à jour impossible", errorMessage(cause)),
  });

  const rotateMutation = useMutation({
    mutationFn: () =>
      api<{ secret: string }>(
        `/v1/stores/${store.id}/applications/${appConfig?.id}/rotate-secret`,
        { method: "POST", json: {} },
      ),
    onSuccess: (data) => {
      setConfirmAction(null);
      setAppConfig(null);
      setSecretReveal({ title: "Nouveau secret d'application", secret: data.secret });
    },
    onError: (cause) => toast.error("Rotation impossible", errorMessage(cause)),
  });

  const createVersionMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/applications/${appConfig?.id}/versions`, {
        method: "POST",
        json: versionForm,
      }),
    onSuccess: () => {
      toast.success("Version publiée");
      setVersionForm({ version: "", channel: "stable", download_url: "", notes: "", mandatory: false });
      queryClient.invalidateQueries({ queryKey: ["versions", store.id, appConfig?.id] });
    },
    onError: (cause) => toast.error("Publication impossible", errorMessage(cause)),
  });

  const deleteVersionMutation = useMutation({
    mutationFn: (versionId: string) =>
      api(`/v1/stores/${store.id}/applications/${appConfig?.id}/versions/${versionId}`, {
        method: "DELETE",
      }),
    onSuccess: () => {
      toast.success("Version supprimée");
      queryClient.invalidateQueries({ queryKey: ["versions", store.id, appConfig?.id] });
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const variableMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/applications/${appConfig?.id}/variables`, {
        method: "POST",
        json: variableForm,
      }),
    onSuccess: () => {
      toast.success("Variable enregistrée");
      setVariableForm({ key: "", value: "", sensitive: false });
      queryClient.invalidateQueries({ queryKey: ["variables", store.id, appConfig?.id] });
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const deleteVariableMutation = useMutation({
    mutationFn: (key: string) =>
      api(`/v1/stores/${store.id}/applications/${appConfig?.id}/variables/${encodeURIComponent(key)}`, {
        method: "DELETE",
      }),
    onSuccess: () => {
      toast.success("Variable supprimée");
      queryClient.invalidateQueries({ queryKey: ["variables", store.id, appConfig?.id] });
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const revokeSessionMutation = useMutation({
    mutationFn: (sessionId: string) =>
      api(`/v1/stores/${store.id}/sessions/${sessionId}/revoke`, { method: "POST", json: {} }),
    onSuccess: () => {
      toast.success("Session révoquée", "Le prochain heartbeat du client sera refusé.");
      queryClient.invalidateQueries({ queryKey: ["sessions", store.id] });
      queryClient.invalidateQueries({ queryKey: ["applications", store.id] });
    },
    onError: (cause) => toast.error("Révocation impossible", errorMessage(cause)),
  });

  const apps = appsQuery.data?.applications ?? [];
  const licenses = licensesQuery.data?.licenses ?? [];
  const sessions = sessionsQuery.data?.sessions ?? [];
  const detail = detailQuery.data;
  const license = detail?.license;

  const stats = {
    total: apps.reduce((sum, app) => sum + app.license_count, 0),
    active: apps.reduce((sum, app) => sum + app.active_licenses, 0),
    devices: apps.reduce((sum, app) => sum + app.device_count, 0),
    live: apps.reduce((sum, app) => sum + app.live_sessions, 0),
  };

  function openAppConfig(app: Application) {
    setAppConfig(app);
    setAppTab("settings");
    setAppSettings({
      name: app.name,
      version: app.version,
      status: app.status,
      hwid_lock: app.hwid_lock,
      force_hwid: app.force_hwid,
      min_hwid_len: String(app.min_hwid_len),
      trial_enabled: app.trial_enabled,
      trial_days: String(app.trial_days),
      update_url: app.update_url ?? "",
    });
    setVersionForm((current) => ({ ...current, version: app.version }));
  }

  const confirmDescription =
    confirmAction === "ban"
      ? "La licence sera bannie, toutes ses sessions révoquées instantanément et le prochain heartbeat du client échouera. Le client perd l'accès."
      : confirmAction === "pause"
        ? "La licence sera suspendue et ses sessions actives révoquées. Vous pourrez la réactiver plus tard."
        : confirmAction === "activate"
          ? "La licence sera réactivée. Si elle est expirée, prolongez-la d'abord."
          : confirmAction === "rotate"
            ? "L'ancien secret d'application cessera immédiatement de fonctionner. Tous vos clients devront être mis à jour."
            : "Les appareils associés seront retirés. La licence pourra être réactivée sur un nouvel appareil, dans la limite de ses places.";

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Licensing"
        title="Licences logicielles"
        description="Applications, certificats Ed25519, HWID, heartbeat, essais et mises à jour OTA."
        actions={
          <>
            <Button variant="secondary" onClick={() => setCreateAppOpen(true)}>
              <AppWindow size={15} /> Application
            </Button>
            <Button
              onClick={() => {
                if (apps.length === 0) {
                  setCreateAppOpen(true);
                  return;
                }
                setGenForm((current) => ({ ...current, app_id: current.app_id || apps[0].id }));
                setGenerateOpen(true);
              }}
            >
              <Plus size={15} /> Générer des licences
            </Button>
          </>
        }
      />

      <div className="mb-5 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {[
          ["Licences", stats.total, KeyRound, "text-neon"],
          ["Actives", stats.active, ShieldCheck, "text-lime"],
          ["Appareils liés", stats.devices, Fingerprint, "text-violet"],
          ["Sessions live", stats.live, Activity, "text-amber"],
        ].map(([label, value, Icon, color]) => {
          const IconComponent = Icon as typeof KeyRound;
          return (
            <div key={String(label)} className="card flex items-center gap-4 p-4">
              <div className={cn("flex h-9 w-9 items-center justify-center rounded-lg border border-line bg-panel-2", color as string)}>
                <IconComponent size={16} />
              </div>
              <div>
                <p className="text-[10px] font-semibold uppercase tracking-wider text-faint">{String(label)}</p>
                <p className="text-lg font-bold text-mist">{value as number}</p>
              </div>
            </div>
          );
        })}
      </div>

      <div className="mb-5 flex w-fit gap-1 rounded-xl border border-line bg-panel/60 p-1">
        {[
          ["licenses", "Licences"],
          ["applications", `Applications · ${apps.length}`],
          ["sessions", `Sessions live · ${sessions.length || stats.live}`],
        ].map(([value, label]) => (
          <button
            key={value}
            onClick={() => setTab(value as Tab)}
            className={cn(
              "rounded-lg px-3.5 py-1.5 text-xs font-medium transition",
              tab === value ? "bg-neon/10 text-neon" : "text-muted hover:text-mist",
            )}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "licenses" && (
        <>
          <div className="mb-4 flex flex-col gap-2 sm:flex-row sm:items-center">
            <div className="relative flex-1">
              <Search size={14} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
              <Input
                className="pl-9"
                placeholder="Rechercher une clé, un e-mail, une note…"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            </div>
            <Select
              value={appFilter}
              onChange={(event) => setAppFilter(event.target.value)}
              className="sm:w-52"
            >
              <option value="">Toutes les applications</option>
              {apps.map((app) => (
                <option key={app.id} value={app.id}>
                  {app.name}
                </option>
              ))}
            </Select>
            <div className="flex gap-1 overflow-x-auto rounded-xl border border-line bg-panel/60 p-1 no-scrollbar">
              {STATUS_FILTERS.map(([value, label]) => (
                <button
                  key={value}
                  onClick={() => setStatusFilter(value)}
                  className={cn(
                    "shrink-0 rounded-lg px-2.5 py-1.5 text-[11px] font-medium transition",
                    statusFilter === value ? "bg-neon/10 text-neon" : "text-muted hover:text-mist",
                  )}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="card overflow-hidden p-0">
            {licensesQuery.isLoading ? (
              <div className="space-y-2 p-5">
                {[0, 1, 2, 3].map((key) => (
                  <div key={key} className="skeleton h-12 w-full" />
                ))}
              </div>
            ) : licensesQuery.isError ? (
              <p className="p-6 text-sm text-rose">{errorMessage(licensesQuery.error)}</p>
            ) : licenses.length === 0 ? (
              <div className="p-5">
                <EmptyState
                  title={apps.length === 0 ? "Créez une application" : "Aucune licence"}
                  description={
                    apps.length === 0
                      ? "Une application définit votre logiciel, son secret, ses règles HWID et ses licences."
                      : "Générez vos premières clés, ou vendez des licences via un produit."
                  }
                  action={
                    <Button
                      size="sm"
                      onClick={() => {
                        if (apps.length === 0) {
                          setCreateAppOpen(true);
                        } else {
                          setGenForm((current) => ({ ...current, app_id: apps[0].id }));
                          setGenerateOpen(true);
                        }
                      }}
                    >
                      <Plus size={14} /> {apps.length === 0 ? "Créer une application" : "Générer"}
                    </Button>
                  }
                  icon={<KeyRound size={20} />}
                />
              </div>
            ) : (
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Clé</th>
                      <th>Application</th>
                      <th>Statut</th>
                      <th>Appareils</th>
                      <th>Expiration</th>
                      <th>Client</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {licenses.map((entry) => (
                      <tr
                        key={entry.id}
                        className="cursor-pointer"
                        onClick={() => setSelectedLicenseId(entry.id)}
                      >
                        <td>
                          <p className="font-mono text-[11px] font-semibold tracking-wide text-mist">
                            {entry.key_masked}
                          </p>
                          <p className="mt-0.5 text-[9px] uppercase tracking-wider text-faint">
                            {entry.license_type} · {entry.plan}
                          </p>
                        </td>
                        <td className="text-xs text-muted">{entry.app_name}</td>
                        <td>
                          <StatusBadge status={entry.status} />
                        </td>
                        <td className="text-xs text-muted">{entry.max_devices} max</td>
                        <td className="text-[11px] text-faint">
                          {entry.expires_at ? date(entry.expires_at) : "À vie"}
                        </td>
                        <td className="max-w-32 truncate text-[11px] text-muted">
                          {entry.customer_email || "—"}
                        </td>
                        <td className="w-8 text-right text-faint">›</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
          {licensesQuery.data && (
            <p className="mt-3 text-[11px] text-faint">
              {licenses.length} clé{licenses.length > 1 ? "s" : ""} affichée
              {licenses.length > 1 ? "s" : ""}
              {licensesQuery.data.total > licenses.length
                ? ` · ${licensesQuery.data.total} au total`
                : ""}
            </p>
          )}
        </>
      )}

      {tab === "applications" && (
        <div className="grid gap-4 lg:grid-cols-2">
          {appsQuery.isLoading ? (
            <div className="skeleton h-48 w-full" />
          ) : apps.length === 0 ? (
            <div className="lg:col-span-2">
              <EmptyState
                title="Aucune application"
                description="Créez une application pour obtenir un secret, générer des certificats signés et contrôler les appareils."
                action={
                  <Button size="sm" onClick={() => setCreateAppOpen(true)}>
                    <Plus size={14} /> Créer une application
                  </Button>
                }
                icon={<AppWindow size={20} />}
              />
            </div>
          ) : (
            apps.map((app) => (
              <article key={app.id} className="card p-5">
                <div className="flex items-start justify-between gap-3">
                  <div className="flex min-w-0 items-center gap-3">
                    <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-line bg-gradient-to-br from-panel-2 to-ink text-violet">
                      <AppWindow size={19} />
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <h2 className="truncate text-sm font-bold text-mist">{app.name}</h2>
                        <StatusBadge status={app.status} />
                      </div>
                      <p className="mt-0.5 font-mono text-[10px] text-faint">
                        {app.slug} · v{app.version}
                      </p>
                    </div>
                  </div>
                  <Button size="sm" variant="secondary" onClick={() => openAppConfig(app)}>
                    <Settings2 size={13} /> Configurer
                  </Button>
                </div>

                <div className="mt-4 grid grid-cols-4 divide-x divide-line-soft rounded-xl border border-line bg-panel-2/40 py-3 text-center">
                  {[
                    ["Licences", app.license_count],
                    ["Actives", app.active_licenses],
                    ["Devices", app.device_count],
                    ["Live", app.live_sessions],
                  ].map(([label, value]) => (
                    <div key={label}>
                      <p className="text-sm font-bold text-mist">{value}</p>
                      <p className="mt-0.5 text-[9px] uppercase tracking-wider text-faint">{label}</p>
                    </div>
                  ))}
                </div>

                <div className="mt-3 flex flex-wrap gap-1.5">
                  <span className="badge border-line bg-panel-2 text-muted">
                    {app.hwid_lock ? "HWID lock" : "HWID libre"}
                  </span>
                  <span className="badge border-line bg-panel-2 text-muted">
                    {app.force_hwid ? "HWID requis" : "HWID optionnel"}
                  </span>
                  {app.trial_enabled && (
                    <span className="badge border-lime/25 bg-lime/10 text-lime">
                      Essai {app.trial_days} j
                    </span>
                  )}
                  {app.banned_licenses > 0 && (
                    <span className="badge border-rose/25 bg-rose/10 text-rose">
                      {app.banned_licenses} bannie{app.banned_licenses > 1 ? "s" : ""}
                    </span>
                  )}
                </div>

                <div className="mt-4 flex items-center justify-between border-t border-line-soft pt-3">
                  <p className="text-[10px] text-faint">
                    Secret <span className="font-mono">{app.secret_masked}</span>
                  </p>
                  <button
                    className="flex items-center gap-1 text-[10px] font-semibold text-neon hover:text-cyan-200"
                    onClick={() => {
                      openAppConfig(app);
                      setAppTab("settings");
                    }}
                  >
                    <RefreshCcw size={11} /> Gérer les accès
                  </button>
                </div>
              </article>
            ))
          )}
        </div>
      )}

      {tab === "sessions" && (
        <div className="card overflow-hidden p-0">
          <div className="border-b border-line-soft p-5">
            <h2 className="text-sm font-bold text-mist">Sessions actives</h2>
            <p className="mt-1 text-xs text-muted">
              Chaque heartbeat valide la session. Révoquer coupe l'accès au prochain appel.
            </p>
          </div>
          {sessionsQuery.isLoading ? (
            <div className="skeleton m-5 h-24" />
          ) : sessions.length === 0 ? (
            <div className="p-5">
              <EmptyState
                title="Aucune session active"
                description="Les sessions apparaissent dès qu'un client active une licence et envoie son heartbeat."
                icon={<Activity size={20} />}
              />
            </div>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Application</th>
                    <th>Licence</th>
                    <th>Appareil</th>
                    <th>Version</th>
                    <th>Dernier signal</th>
                    <th>Expire</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {sessions.map((session) => (
                    <tr key={session.id}>
                      <td className="text-xs font-medium text-mist">{session.app_name}</td>
                      <td className="font-mono text-[11px] text-muted">{session.key_masked}</td>
                      <td className="font-mono text-[10px] text-faint">
                        {session.hwid_masked || "—"}
                      </td>
                      <td className="text-xs text-muted">{session.app_version || "—"}</td>
                      <td className="text-[11px] text-faint">{relative(session.last_seen_at)}</td>
                      <td className="text-[11px] text-faint">{date(session.expires_at)}</td>
                      <td className="text-right">
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => revokeSessionMutation.mutate(session.id)}
                        >
                          Révoquer
                        </Button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {/* License detail */}
      <Drawer
        open={Boolean(selectedLicenseId)}
        onClose={() => setSelectedLicenseId(null)}
        title={license ? `Licence ${license.key_masked}` : "Licence"}
        subtitle={license ? `${license.app_name} · ${license.customer_email || "sans client"}` : undefined}
        wide
        footer={
          license ? (
            <div className="flex w-full flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap gap-2">
                {license.status === "active" && (
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => setConfirmAction("pause")}
                  >
                    <Pause size={13} /> Suspendre
                  </Button>
                )}
                {["inactive", "paused", "banned", "revoked", "expired"].includes(
                  license.status,
                ) && (
                  <Button size="sm" onClick={() => setConfirmAction("activate")}>
                    <Play size={13} /> Activer
                  </Button>
                )}
                {!["banned", "revoked"].includes(license.status) && (
                  <Button size="sm" variant="danger" onClick={() => setConfirmAction("ban")}>
                    <Ban size={13} /> Bannir
                  </Button>
                )}
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => {
                    setExtendDays("30");
                    setExtendOpen(true);
                  }}
                  disabled={license.duration_hours === null}
                >
                  <CalendarPlus size={13} /> Prolonger
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setConfirmAction("reset")}
                  disabled={(detail?.devices.length ?? 0) === 0}
                >
                  <RotateCcw size={13} /> Reset HWID
                </Button>
              </div>
              <Button variant="ghost" size="sm" onClick={() => setSelectedLicenseId(null)}>
                Fermer
              </Button>
            </div>
          ) : undefined
        }
      >
        {detailQuery.isLoading ? (
          <div className="space-y-3">
            <div className="skeleton h-24 w-full" />
            <div className="skeleton h-32 w-full" />
          </div>
        ) : detailQuery.isError ? (
          <p className="text-sm text-rose">{errorMessage(detailQuery.error)}</p>
        ) : license && detail ? (
          <div className="space-y-6">
            <div className="rounded-xl border border-neon/20 bg-gradient-to-br from-neon/10 via-panel-2 to-violet/10 p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-[9px] font-bold uppercase tracking-[0.18em] text-neon">
                    Clé complète
                  </p>
                  <p className="mt-1.5 break-all font-mono text-sm font-semibold tracking-wider text-mist">
                    {license.key}
                  </p>
                </div>
                {license.key && <CopyButton value={license.key} compact />}
              </div>
              <div className="mt-3 flex flex-wrap gap-2">
                <StatusBadge status={license.status} />
                <span className="badge border-line bg-ink/30 text-muted">{license.plan}</span>
                <span className="badge border-line bg-ink/30 text-muted">
                  {license.max_devices} appareil{license.max_devices > 1 ? "s" : ""}
                </span>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3">
              {[
                ["Créée le", date(license.created_at, true)],
                ["Activée le", license.activated_at ? date(license.activated_at, true) : "Jamais"],
                ["Expire le", license.expires_at ? date(license.expires_at, true) : "À vie"],
                ["Dernière MAJ", date(license.updated_at, true)],
              ].map(([label, value]) => (
                <div key={label} className="rounded-xl border border-line bg-panel-2/40 p-3">
                  <p className="text-[9px] uppercase tracking-wider text-faint">{label}</p>
                  <p className="mt-1 text-[11px] font-semibold text-mist">{value}</p>
                </div>
              ))}
            </div>

            {license.features.length > 0 && (
              <div>
                <h3 className="mb-2 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                  Fonctionnalités
                </h3>
                <div className="flex flex-wrap gap-1.5">
                  {license.features.map((feature) => (
                    <span key={feature} className="badge border-violet/25 bg-violet/10 text-violet">
                      {feature}
                    </span>
                  ))}
                </div>
              </div>
            )}

            <div>
              <h3 className="mb-2 flex items-center gap-2 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                <Laptop size={12} /> Appareils · {detail.devices.length}
              </h3>
              {detail.devices.length === 0 ? (
                <p className="rounded-xl border border-dashed border-line p-4 text-xs text-faint">
                  Aucun appareil activé. Le client liera son HWID au premier lancement.
                </p>
              ) : (
                <div className="space-y-2">
                  {detail.devices.map((device: Device) => (
                    <div
                      key={device.id}
                      className="flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/40 p-3"
                    >
                      <div className="flex items-center gap-2.5">
                        <Smartphone size={14} className="text-violet" />
                        <div>
                          <p className="font-mono text-[11px] text-mist">{device.hwid_masked}</p>
                          <p className="text-[9px] text-faint">
                            vu {relative(device.last_seen)}
                          </p>
                        </div>
                      </div>
                      <StatusBadge status="active" />
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div>
              <h3 className="mb-2 flex items-center gap-2 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                <Activity size={12} /> Sessions
              </h3>
              {detail.sessions.length === 0 ? (
                <p className="rounded-xl border border-dashed border-line p-4 text-xs text-faint">
                  Aucune session.
                </p>
              ) : (
                <div className="space-y-1.5">
                  {detail.sessions.map((session: LicenseSession) => (
                    <div
                      key={session.id}
                      className="flex items-center justify-between rounded-lg border border-line bg-panel-2/30 px-3 py-2"
                    >
                      <p className="font-mono text-[10px] text-muted">
                        v{session.app_version || "?"} · {date(session.last_seen_at)}
                      </p>
                      <StatusBadge status={session.revoked_at ? "revoked" : "active"} />
                    </div>
                  ))}
                </div>
              )}
            </div>

            {detail.hwid_resets.length > 0 && (
              <div>
                <h3 className="mb-2 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                  Historique HWID
                </h3>
                <div className="space-y-1.5">
                  {detail.hwid_resets.map((reset) => (
                    <div key={reset.id} className="flex justify-between text-[10px] text-faint">
                      <span>{date(reset.created_at)} · {reset.actor}</span>
                      <span>{reset.status}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {license.note && (
              <div>
                <h3 className="mb-2 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                  Note
                </h3>
                <p className="rounded-xl border border-line bg-panel-2/30 p-3 text-xs text-muted">
                  {license.note}
                </p>
              </div>
            )}
          </div>
        ) : null}
      </Drawer>

      {/* Create app */}
      <Modal
        open={createAppOpen}
        onClose={() => setCreateAppOpen(false)}
        title="Nouvelle application"
        description="Vous recevrez un secret affiché une seule fois. Le SDK l'envoie dans X-App-Secret."
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setCreateAppOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => createAppMutation.mutate()}
              loading={createAppMutation.isPending}
              disabled={appForm.name.trim().length < 2}
            >
              <Plus size={14} /> Créer
            </Button>
          </>
        }
      >
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Nom" className="sm:col-span-2">
            <Input
              autoFocus
              value={appForm.name}
              onChange={(event) => setAppForm((current) => ({ ...current, name: event.target.value }))}
              placeholder="Nova Desktop"
            />
          </Field>
          <Field label="Version">
            <Input
              value={appForm.version}
              onChange={(event) => setAppForm((current) => ({ ...current, version: event.target.value }))}
            />
          </Field>
          <Field label="URL de mise à jour">
            <Input
              value={appForm.update_url}
              onChange={(event) =>
                setAppForm((current) => ({ ...current, update_url: event.target.value }))
              }
              placeholder="https://…"
            />
          </Field>
          <div className="space-y-3 rounded-xl border border-line bg-panel-2/40 p-3 sm:col-span-2">
            <label className="flex items-center gap-2 text-xs text-muted">
              <input
                type="checkbox"
                checked={appForm.hwid_lock}
                onChange={(event) =>
                  setAppForm((current) => ({ ...current, hwid_lock: event.target.checked }))
                }
                className="accent-cyan-400"
              />
              Verrouiller la licence à un HWID
            </label>
            <label className="flex items-center gap-2 text-xs text-muted">
              <input
                type="checkbox"
                checked={appForm.force_hwid}
                onChange={(event) =>
                  setAppForm((current) => ({ ...current, force_hwid: event.target.checked }))
                }
                className="accent-cyan-400"
              />
              Refuser les activations sans HWID
            </label>
            <div className="flex items-center gap-2">
              <span className="text-xs text-muted">Longueur HWID min.</span>
              <Input
                type="number"
                min="1"
                max="128"
                value={appForm.min_hwid_len}
                onChange={(event) =>
                  setAppForm((current) => ({ ...current, min_hwid_len: event.target.value }))
                }
                className="w-24"
              />
            </div>
          </div>
          <div className="space-y-3 rounded-xl border border-line bg-panel-2/40 p-3 sm:col-span-2">
            <label className="flex items-center gap-2 text-xs text-muted">
              <input
                type="checkbox"
                checked={appForm.trial_enabled}
                onChange={(event) =>
                  setAppForm((current) => ({ ...current, trial_enabled: event.target.checked }))
                }
                className="accent-cyan-400"
              />
              Autoriser les essais gratuits
            </label>
            {appForm.trial_enabled && (
              <Field label="Durée de l'essai (jours)">
                <Input
                  type="number"
                  min="1"
                  max="90"
                  value={appForm.trial_days}
                  onChange={(event) =>
                    setAppForm((current) => ({ ...current, trial_days: event.target.value }))
                  }
                />
              </Field>
            )}
          </div>
        </div>
      </Modal>

      {/* Generate licenses */}
      <Modal
        open={generateOpen}
        onClose={() => setGenerateOpen(false)}
        title="Générer des licences"
        description="Les clés sont affichées une seule fois en clair. Elles restent récupérables dans le détail de chaque licence."
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setGenerateOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => generateMutation.mutate()}
              loading={generateMutation.isPending}
              disabled={!genForm.app_id || (genForm.license_type !== "lifetime" && !genForm.duration)}
            >
              <KeyRound size={14} /> Générer {genForm.count || 1}
            </Button>
          </>
        }
      >
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Application" className="sm:col-span-2">
            <Select
              value={genForm.app_id}
              onChange={(event) => setGenForm((current) => ({ ...current, app_id: event.target.value }))}
            >
              {apps.map((app) => (
                <option key={app.id} value={app.id}>
                  {app.name}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Type">
            <Select
              value={genForm.license_type}
              onChange={(event) =>
                setGenForm((current) => ({ ...current, license_type: event.target.value }))
              }
            >
              <option value="days">Jours</option>
              <option value="weeks">Semaines</option>
              <option value="months">Mois</option>
              <option value="lifetime">À vie</option>
            </Select>
          </Field>
          <Field label="Durée">
            <Input
              type="number"
              min="1"
              disabled={genForm.license_type === "lifetime"}
              value={genForm.license_type === "lifetime" ? "∞" : genForm.duration}
              onChange={(event) =>
                setGenForm((current) => ({ ...current, duration: event.target.value }))
              }
            />
          </Field>
          <Field label="Appareils max.">
            <Input
              type="number"
              min="1"
              max="100"
              value={genForm.max_devices}
              onChange={(event) =>
                setGenForm((current) => ({ ...current, max_devices: event.target.value }))
              }
            />
          </Field>
          <Field label="Quantité" hint="100 clés maximum par lot.">
            <Input
              type="number"
              min="1"
              max="100"
              value={genForm.count}
              onChange={(event) => setGenForm((current) => ({ ...current, count: event.target.value }))}
            />
          </Field>
          <Field label="Plan">
            <Input
              value={genForm.plan}
              onChange={(event) => setGenForm((current) => ({ ...current, plan: event.target.value }))}
              placeholder="pro"
            />
          </Field>
          <Field label="E-mail client (optionnel)">
            <Input
              type="email"
              value={genForm.customer_email}
              onChange={(event) =>
                setGenForm((current) => ({ ...current, customer_email: event.target.value }))
              }
              placeholder="client@exemple.com"
            />
          </Field>
          <Field label="Fonctionnalités" className="sm:col-span-2" hint="Séparées par des virgules.">
            <Input
              value={genForm.features}
              onChange={(event) => setGenForm((current) => ({ ...current, features: event.target.value }))}
              placeholder="pro, export, api"
            />
          </Field>
          <Field label="Note interne" className="sm:col-span-2">
            <Textarea
              value={genForm.note}
              onChange={(event) => setGenForm((current) => ({ ...current, note: event.target.value }))}
              className="min-h-16"
              placeholder="Lot revendeur, remplacement, …"
            />
          </Field>
        </div>
      </Modal>

      {/* Secret modal */}
      <Modal
        open={Boolean(secretReveal)}
        onClose={() => setSecretReveal(null)}
        title={secretReveal?.title ?? "Secret"}
        description="Copiez-le maintenant et stockez-le dans votre gestionnaire de secrets."
        size="md"
        footer={<Button onClick={() => setSecretReveal(null)}>J'ai enregistré le secret</Button>}
      >
        <div className="rounded-xl border border-amber/25 bg-amber/5 p-4">
          <p className="text-[10px] font-bold uppercase tracking-wider text-amber">
            Affiché une seule fois
          </p>
          <div className="mt-2 flex items-center gap-2">
            <code className="min-w-0 flex-1 break-all font-mono text-xs text-mist">
              {secretReveal?.secret}
            </code>
            {secretReveal && <CopyButton value={secretReveal.secret} compact />}
          </div>
        </div>
        <p className="mt-3 text-xs leading-relaxed text-muted">
          Le secret permet à votre application de s'authentifier sur l'API client. Toute
          fuite impose une rotation immédiate, qui invalide l'ancien secret.
        </p>
      </Modal>

      {/* Generated keys */}
      <Modal
        open={Boolean(generatedKeys)}
        onClose={() => setGeneratedKeys(null)}
        title={`${generatedKeys?.length ?? 0} licence${(generatedKeys?.length ?? 0) > 1 ? "s" : ""} générée${(generatedKeys?.length ?? 0) > 1 ? "s" : ""}`}
        description="Conservez ces clés maintenant. Elles restent visibles dans chaque fiche licence."
        size="md"
        footer={<Button onClick={() => setGeneratedKeys(null)}>Terminé</Button>}
      >
        <div className="max-h-64 overflow-auto rounded-xl border border-line bg-ink/60 p-4">
          <pre className="font-mono text-[11px] leading-relaxed text-cyan-100">
            {generatedKeys?.join("\n")}
          </pre>
        </div>
        <div className="mt-3 flex justify-end">
          <CopyButton value={(generatedKeys ?? []).join("\n")} label="Copier tout" />
        </div>
      </Modal>

      {/* Extend */}
      <Modal
        open={extendOpen}
        onClose={() => setExtendOpen(false)}
        title="Prolonger la licence"
        description={license ? `${license.key_masked} · ${license.app_name}` : undefined}
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setExtendOpen(false)}>
              Annuler
            </Button>
            <Button onClick={() => extendMutation.mutate()} loading={extendMutation.isPending}>
              Prolonger
            </Button>
          </>
        }
      >
        <Field label="Ajouter (jours)">
          <Input
            type="number"
            min="1"
            value={extendDays}
            onChange={(event) => setExtendDays(event.target.value)}
          />
        </Field>
        <p className="mt-3 text-[11px] leading-relaxed text-muted">
          L'expiration actuelle est conservée puis décalée. Une licence expirée repasse
          automatiquement active.
        </p>
      </Modal>

      {/* App config */}
      <Drawer
        open={Boolean(appConfig)}
        onClose={() => setAppConfig(null)}
        title={appConfig ? appConfig.name : "Application"}
        subtitle={appConfig ? `v${appConfig.version} · ${appConfig.slug}` : undefined}
        wide
        footer={
          <Button variant="ghost" onClick={() => setAppConfig(null)}>
            Fermer
          </Button>
        }
      >
        {appConfig && (
          <div className="space-y-5">
            <div className="flex gap-1 rounded-xl border border-line bg-panel-2/50 p-1">
              {[
                ["settings", "Paramètres"],
                ["versions", "OTA"],
                ["variables", "Variables"],
              ].map(([value, label]) => (
                <button
                  key={value}
                  onClick={() => setAppTab(value as typeof appTab)}
                  className={cn(
                    "flex-1 rounded-lg px-3 py-1.5 text-xs font-medium transition",
                    appTab === value ? "bg-neon/10 text-neon" : "text-muted hover:text-mist",
                  )}
                >
                  {label}
                </button>
              ))}
            </div>

            {appTab === "settings" && (
              <div className="space-y-4">
                <div className="grid gap-4 sm:grid-cols-2">
                  <Field label="Nom">
                    <Input
                      value={appSettings.name}
                      onChange={(event) =>
                        setAppSettings((current) => ({ ...current, name: event.target.value }))
                      }
                    />
                  </Field>
                  <Field label="Version">
                    <Input
                      value={appSettings.version}
                      onChange={(event) =>
                        setAppSettings((current) => ({ ...current, version: event.target.value }))
                      }
                    />
                  </Field>
                  <Field label="Statut">
                    <Select
                      value={appSettings.status}
                      onChange={(event) =>
                        setAppSettings((current) => ({ ...current, status: event.target.value }))
                      }
                    >
                      <option value="active">Active</option>
                      <option value="paused">En pause</option>
                    </Select>
                  </Field>
                  <Field label="URL de mise à jour">
                    <Input
                      value={appSettings.update_url}
                      onChange={(event) =>
                        setAppSettings((current) => ({ ...current, update_url: event.target.value }))
                      }
                      placeholder="https://…"
                    />
                  </Field>
                </div>

                <div className="space-y-3 rounded-xl border border-line bg-panel-2/40 p-4">
                  <label className="flex items-center gap-2 text-xs text-muted">
                    <input
                      type="checkbox"
                      checked={appSettings.hwid_lock}
                      onChange={(event) =>
                        setAppSettings((current) => ({ ...current, hwid_lock: event.target.checked }))
                      }
                      className="accent-cyan-400"
                    />
                    Verrouillage HWID
                  </label>
                  <label className="flex items-center gap-2 text-xs text-muted">
                    <input
                      type="checkbox"
                      checked={appSettings.force_hwid}
                      onChange={(event) =>
                        setAppSettings((current) => ({ ...current, force_hwid: event.target.checked }))
                      }
                      className="accent-cyan-400"
                    />
                    HWID obligatoire
                  </label>
                  <div className="flex items-center gap-2">
                    <span className="text-xs text-muted">Longueur min.</span>
                    <Input
                      type="number"
                      min="1"
                      max="128"
                      value={appSettings.min_hwid_len}
                      onChange={(event) =>
                        setAppSettings((current) => ({
                          ...current,
                          min_hwid_len: event.target.value,
                        }))
                      }
                      className="w-24"
                    />
                  </div>
                  <label className="flex items-center gap-2 text-xs text-muted">
                    <input
                      type="checkbox"
                      checked={appSettings.trial_enabled}
                      onChange={(event) =>
                        setAppSettings((current) => ({
                          ...current,
                          trial_enabled: event.target.checked,
                        }))
                      }
                      className="accent-cyan-400"
                    />
                    Essais gratuits
                  </label>
                  {appSettings.trial_enabled && (
                    <div className="flex items-center gap-2">
                      <span className="text-xs text-muted">Durée (jours)</span>
                      <Input
                        type="number"
                        min="1"
                        max="90"
                        value={appSettings.trial_days}
                        onChange={(event) =>
                          setAppSettings((current) => ({ ...current, trial_days: event.target.value }))
                        }
                        className="w-24"
                      />
                    </div>
                  )}
                </div>

                <Button
                  onClick={() => updateAppMutation.mutate()}
                  loading={updateAppMutation.isPending}
                >
                  Enregistrer les paramètres
                </Button>

                <div className="rounded-xl border border-rose/20 bg-rose/5 p-4">
                  <p className="text-xs font-semibold text-rose">Rotation du secret</p>
                  <p className="mt-1 text-[11px] leading-relaxed text-muted">
                    Génère un nouveau secret et invalide immédiatement l'ancien. À utiliser en cas de fuite.
                  </p>
                  <Button
                    size="sm"
                    variant="danger"
                    className="mt-3"
                    onClick={() => setConfirmAction("rotate")}
                  >
                    <RefreshCcw size={13} /> Faire tourner le secret
                  </Button>
                </div>
              </div>
            )}

            {appTab === "versions" && (
              <div className="space-y-5">
                <div className="rounded-xl border border-line bg-panel-2/40 p-4">
                  <p className="mb-3 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                    Publier une version
                  </p>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field label="Version">
                      <Input
                        value={versionForm.version}
                        onChange={(event) =>
                          setVersionForm((current) => ({ ...current, version: event.target.value }))
                        }
                        placeholder="1.2.0"
                      />
                    </Field>
                    <Field label="Canal">
                      <Input
                        value={versionForm.channel}
                        onChange={(event) =>
                          setVersionForm((current) => ({ ...current, channel: event.target.value }))
                        }
                      />
                    </Field>
                    <Field label="URL de téléchargement" className="sm:col-span-2">
                      <Input
                        value={versionForm.download_url}
                        onChange={(event) =>
                          setVersionForm((current) => ({
                            ...current,
                            download_url: event.target.value,
                          }))
                        }
                        placeholder="https://…"
                      />
                    </Field>
                    <Field label="Notes" className="sm:col-span-2">
                      <Textarea
                        value={versionForm.notes}
                        onChange={(event) =>
                          setVersionForm((current) => ({ ...current, notes: event.target.value }))
                        }
                        className="min-h-16"
                      />
                    </Field>
                    <label className="flex items-center gap-2 text-xs text-muted sm:col-span-2">
                      <input
                        type="checkbox"
                        checked={versionForm.mandatory}
                        onChange={(event) =>
                          setVersionForm((current) => ({
                            ...current,
                            mandatory: event.target.checked,
                          }))
                        }
                        className="accent-cyan-400"
                      />
                      Mise à jour obligatoire
                    </label>
                  </div>
                  <Button
                    size="sm"
                    className="mt-3"
                    onClick={() => createVersionMutation.mutate()}
                    loading={createVersionMutation.isPending}
                    disabled={!versionForm.version || !versionForm.download_url}
                  >
                    <UploadCloud size={13} /> Publier
                  </Button>
                </div>

                {versionsQuery.isLoading ? (
                  <div className="skeleton h-20 w-full" />
                ) : versionsQuery.data?.versions.length ? (
                  <div className="space-y-2">
                    {versionsQuery.data.versions.map((version) => (
                      <div
                        key={version.id}
                        className="flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/40 p-3"
                      >
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <p className="font-mono text-xs font-semibold text-mist">
                              v{version.version}
                            </p>
                            <span className="badge border-line bg-ink/30 text-faint">
                              {version.channel}
                            </span>
                            {version.mandatory && (
                              <span className="badge border-amber/25 bg-amber/10 text-amber">
                                obligatoire
                              </span>
                            )}
                          </div>
                          <p className="mt-1 truncate text-[10px] text-faint">
                            {version.download_url}
                          </p>
                        </div>
                        <button
                          className="rounded p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                          onClick={() => deleteVersionMutation.mutate(version.id)}
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="rounded-xl border border-dashed border-line p-4 text-xs text-faint">
                    Aucune version publiée.
                  </p>
                )}
              </div>
            )}

            {appTab === "variables" && (
              <div className="space-y-5">
                <div className="rounded-xl border border-line bg-panel-2/40 p-4">
                  <p className="mb-3 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
                    Ajouter / mettre à jour
                  </p>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field label="Clé">
                      <Input
                        value={variableForm.key}
                        onChange={(event) =>
                          setVariableForm((current) => ({ ...current, key: event.target.value }))
                        }
                        placeholder="API_ENDPOINT"
                        className="font-mono"
                      />
                    </Field>
                    <Field label="Valeur">
                      <Input
                        value={variableForm.value}
                        onChange={(event) =>
                          setVariableForm((current) => ({ ...current, value: event.target.value }))
                        }
                      />
                    </Field>
                    <label className="flex items-center gap-2 text-xs text-muted sm:col-span-2">
                      <input
                        type="checkbox"
                        checked={variableForm.sensitive}
                        onChange={(event) =>
                          setVariableForm((current) => ({
                            ...current,
                            sensitive: event.target.checked,
                          }))
                        }
                        className="accent-cyan-400"
                      />
                      Valeur sensible (chiffrée, masquée dans la console)
                    </label>
                  </div>
                  <Button
                    size="sm"
                    className="mt-3"
                    onClick={() => variableMutation.mutate()}
                    loading={variableMutation.isPending}
                    disabled={!variableForm.key.trim()}
                  >
                    <Plus size={13} /> Enregistrer
                  </Button>
                </div>

                {variablesQuery.isLoading ? (
                  <div className="skeleton h-20 w-full" />
                ) : variablesQuery.data?.variables.length ? (
                  <div className="space-y-2">
                    {variablesQuery.data.variables.map((variable) => (
                      <div
                        key={variable.id}
                        className="flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/40 p-3"
                      >
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <p className="font-mono text-[11px] font-semibold text-mist">
                              {variable.key}
                            </p>
                            {variable.sensitive && (
                              <span className="badge border-violet/25 bg-violet/10 text-violet">
                                sensible
                              </span>
                            )}
                          </div>
                          <p className="mt-1 truncate font-mono text-[10px] text-faint">
                            {variable.value}
                          </p>
                        </div>
                        <button
                          className="rounded p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                          onClick={() => deleteVariableMutation.mutate(variable.key)}
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    ))}
                  </div>
                ) : (
                  <p className="rounded-xl border border-dashed border-line p-4 text-xs text-faint">
                    Aucune variable. Le SDK les récupère automatiquement après activation.
                  </p>
                )}
              </div>
            )}
          </div>
        )}
      </Drawer>

      <ConfirmModal
        open={Boolean(confirmAction)}
        onClose={() => setConfirmAction(null)}
        onConfirm={() => {
          if (!license) return;
          if (confirmAction === "reset") {
            resetMutation.mutate();
          } else if (confirmAction === "rotate") {
            rotateMutation.mutate();
          } else if (confirmAction === "ban") {
            statusMutation.mutate({ licenseId: license.id, status: "banned" });
          } else if (confirmAction === "pause") {
            statusMutation.mutate({ licenseId: license.id, status: "paused" });
          } else if (confirmAction === "activate") {
            statusMutation.mutate({ licenseId: license.id, status: "active" });
          }
        }}
        title={
          confirmAction === "ban"
            ? "Bannir cette licence ?"
            : confirmAction === "pause"
              ? "Suspendre cette licence ?"
              : confirmAction === "activate"
                ? "Réactiver cette licence ?"
                : confirmAction === "rotate"
                  ? "Faire tourner le secret ?"
                  : "Réinitialiser le HWID ?"
        }
        description={confirmDescription}
        confirmLabel={
          confirmAction === "ban"
            ? "Bannir"
            : confirmAction === "pause"
              ? "Suspendre"
              : confirmAction === "activate"
                ? "Activer"
                : confirmAction === "rotate"
                  ? "Faire tourner"
                  : "Réinitialiser"
        }
        tone={confirmAction === "activate" ? "primary" : "danger"}
        loading={
          statusMutation.isPending ||
          resetMutation.isPending ||
          rotateMutation.isPending
        }
      />
    </div>
  );
}

export const LicensingIcons = { Copy };
