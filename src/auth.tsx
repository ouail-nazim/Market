import { createContext, useContext } from "react";
import { Me, PermissionValue } from "./api";

export interface Auth {
  me: Me;
  // "yes" only: an action that needs approval still shows, and asks the PIN when used.
  can: (action: string) => boolean;
  allowed: (action: string) => boolean; // "yes" or "approval"
  value: (action: string) => PermissionValue;
  refresh: () => Promise<void>;
  logout: () => Promise<void>;
}

export const AuthContext = createContext<Auth | null>(null);

export function useAuth(): Auth {
  const auth = useContext(AuthContext);
  if (!auth) throw new Error("useAuth outside AuthContext");
  return auth;
}

export function makeAuth(me: Me, refresh: () => Promise<void>, logout: () => Promise<void>): Auth {
  const value = (action: string): PermissionValue => me.permissions[action] ?? "no";
  return {
    me,
    value,
    can: (a) => value(a) === "yes",
    allowed: (a) => value(a) !== "no",
    refresh,
    logout,
  };
}
