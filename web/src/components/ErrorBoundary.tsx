import { Component, type ErrorInfo, type ReactNode } from "react";

type Props = { children: ReactNode };
type State = { failed: boolean };

/**
 * Last-resort boundary for render errors. It never reports anything remotely:
 * the stack stays in the local browser console, if the user opens it.
 */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { failed: false };

  static getDerivedStateFromError(): State {
    return { failed: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    // Local debugging only. No telemetry, no network request.
    console.error("[CloudWare] render error", error, info.componentStack);
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <main className="grid min-h-screen place-items-center bg-ink px-6 text-mist">
        <div className="w-full max-w-md rounded-2xl border border-line bg-panel p-6 text-center">
          <p className="text-[10px] font-bold uppercase tracking-[0.2em] text-rose">
            Erreur locale
          </p>
          <h1 className="mt-3 text-xl font-bold">Cette page n'a pas pu s'afficher.</h1>
          <p className="mt-2 text-sm leading-relaxed text-muted">
            Aucune donnée n'a été envoyée. Rechargez la page pour reprendre ; si le
            problème persiste, vérifiez la console du navigateur.
          </p>
          <button
            type="button"
            className="mt-5 rounded-lg bg-neon px-4 py-2 text-sm font-bold text-ink"
            onClick={() => window.location.reload()}
          >
            Recharger
          </button>
        </div>
      </main>
    );
  }
}
