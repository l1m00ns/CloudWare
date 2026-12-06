import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { api, ApiError, setCsrfToken } from "./api";
import type { Session, Store } from "./types";

interface SetupPayload {
  name: string;
  email: string;
  password: string;
  store_name: string;
}

interface AuthApi {
  session: Session | null;
  setupNeeded: boolean;
  loading: boolean;
  version: string | null;
  login: (email: string, password: string) => Promise<void>;
  setup: (payload: SetupPayload) => Promise<void>;
  logout: () => Promise<void>;
  refresh: () => Promise<void>;
  setStores: (stores: Store[]) => void;
}

const AuthContext = createContext<AuthApi | null>(null);

interface StatusResponse {
  needs_setup: boolean;
  version: string;
}

export function AuthProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session | null>(null);
  const [setupNeeded, setSetupNeeded] = useState(false);
  const [loading, setLoading] = useState(true);
  const [version, setVersion] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const status = await api<StatusResponse>("/v1/setup/status");
      setVersion(status.version);
      setSetupNeeded(status.needs_setup);
      if (status.needs_setup) {
        setSession(null);
        setCsrfToken(null);
        return;
      }
      try {
        const me = await api<Session>("/v1/auth/me");
        setCsrfToken(me.csrf_token);
        setSession(me);
      } catch (error) {
        if (error instanceof ApiError && error.status === 401) {
          setSession(null);
          setCsrfToken(null);
        } else {
          throw error;
        }
      }
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh().catch(() => setLoading(false));
  }, [refresh]);

  const login = useCallback(async (email: string, password: string) => {
    const me = await api<Session>("/v1/auth/login", {
      method: "POST",
      json: { email, password },
    });
    setCsrfToken(me.csrf_token);
    setSession(me);
    setSetupNeeded(false);
  }, []);

  const setup = useCallback(async (payload: SetupPayload) => {
    const me = await api<Session>("/v1/setup", {
      method: "POST",
      json: payload,
    });
    setCsrfToken(me.csrf_token);
    setSession(me);
    setSetupNeeded(false);
  }, []);

  const logout = useCallback(async () => {
    try {
      await api("/v1/auth/logout", { method: "POST" });
    } finally {
      setCsrfToken(null);
      setSession(null);
    }
  }, []);

  const setStores = useCallback((stores: Store[]) => {
    setSession((current) => (current ? { ...current, stores } : current));
  }, []);

  const value = useMemo<AuthApi>(
    () => ({
      session,
      setupNeeded,
      loading,
      version,
      login,
      setup,
      logout,
      refresh,
      setStores,
    }),
    [session, setupNeeded, loading, version, login, setup, logout, refresh, setStores],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthApi {
  const context = useContext(AuthContext);
  if (!context) throw new Error("useAuth must be used inside AuthProvider");
  return context;
}
