import { createContext, useContext } from "react";
import type { Store } from "./types";

export interface WorkspaceValue {
  store: Store;
  stores: Store[];
  selectStore: (id: string) => void;
  refreshStores: () => Promise<void>;
}

export const WorkspaceContext = createContext<WorkspaceValue | null>(null);

export function useWorkspace(): WorkspaceValue {
  const context = useContext(WorkspaceContext);
  if (!context) throw new Error("useWorkspace must be used inside the dashboard layout");
  return context;
}
