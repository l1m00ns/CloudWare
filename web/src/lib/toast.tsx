import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { CheckCircle2, Info, TriangleAlert, X } from "lucide-react";
import { cn } from "./utils";

type Tone = "success" | "error" | "info";

interface Toast {
  id: number;
  title: string;
  description?: string;
  tone: Tone;
}

interface ToastApi {
  push: (title: string, options?: { description?: string; tone?: Tone }) => void;
  success: (title: string, description?: string) => void;
  error: (title: string, description?: string) => void;
}

const ToastContext = createContext<ToastApi | null>(null);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);
  const counter = useRef(0);

  const remove = useCallback((id: number) => {
    setToasts((current) => current.filter((toast) => toast.id !== id));
  }, []);

  const push = useCallback(
    (title: string, options?: { description?: string; tone?: Tone }) => {
      const id = ++counter.current;
      setToasts((current) => [
        ...current.slice(-3),
        { id, title, description: options?.description, tone: options?.tone ?? "info" },
      ]);
      window.setTimeout(() => remove(id), 5200);
    },
    [remove],
  );

  const value = useMemo<ToastApi>(
    () => ({
      push,
      success: (title, description) => push(title, { description, tone: "success" }),
      error: (title, description) => push(title, { description, tone: "error" }),
    }),
    [push],
  );

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="pointer-events-none fixed bottom-5 right-5 z-[90] flex w-[min(92vw,380px)] flex-col gap-2.5">
        {toasts.map((toast) => (
          <div
            key={toast.id}
            className={cn(
              "pointer-events-auto flex animate-pop items-start gap-3 rounded-xl border bg-panel-2/95 p-4 shadow-2xl backdrop-blur-xl",
              toast.tone === "success" && "border-lime/25",
              toast.tone === "error" && "border-rose/30",
              toast.tone === "info" && "border-line",
            )}
          >
            <div
              className={cn(
                "mt-0.5 shrink-0",
                toast.tone === "success" && "text-lime",
                toast.tone === "error" && "text-rose",
                toast.tone === "info" && "text-neon",
              )}
            >
              {toast.tone === "success" ? (
                <CheckCircle2 size={18} />
              ) : toast.tone === "error" ? (
                <TriangleAlert size={18} />
              ) : (
                <Info size={18} />
              )}
            </div>
            <div className="min-w-0 flex-1">
              <p className="text-sm font-semibold text-mist">{toast.title}</p>
              {toast.description && (
                <p className="mt-1 text-xs leading-relaxed text-muted">{toast.description}</p>
              )}
            </div>
            <button
              onClick={() => remove(toast.id)}
              className="shrink-0 rounded p-1 text-faint transition hover:bg-panel-3 hover:text-mist"
              aria-label="Fermer"
            >
              <X size={14} />
            </button>
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}

export function useToast(): ToastApi {
  const context = useContext(ToastContext);
  if (!context) throw new Error("useToast must be used inside ToastProvider");
  return context;
}
