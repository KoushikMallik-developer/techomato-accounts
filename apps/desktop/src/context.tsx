// Application-wide context: navigation stack, open company, period and master caches.
import { createContext, ReactNode, useContext } from "react";
import type { CostCentre, Currency, CompanyInfo, Group, Ledger, NamedNode, Perm, Session, StockItem, Unit, VoucherType } from "./api";

export interface Period { from: string; to: string }

export interface AppCtx {
  push(el: ReactNode, title: string): void;
  pop(): void;
  /** Replace the whole stack (e.g. after opening a company). */
  reset(el: ReactNode, title: string): void;
  company: CompanyInfo | null;
  setCompany(c: CompanyInfo | null): void;
  /** Logged-in user and permissions for the open company. */
  session: Session | null;
  setSession(s: Session | null): void;
  can(p: Perm): boolean;
  /** After opening a company: log in if required, then load masters and show the Gateway. */
  enterCompany(info: CompanyInfo, needsLogin: boolean): Promise<void>;
  period: Period;
  setPeriod(p: Period): void;
  /** Current date used to default new vouchers (F2 changes it). */
  vDate: string;
  setVDate(d: string): void;
  groups: Group[];
  ledgers: Ledger[];
  vtypes: VoucherType[];
  /** Inventory masters cache (reloaded with `reload`). */
  inv: { items: StockItem[]; godowns: NamedNode[]; units: Unit[]; groups: NamedNode[] };
  /** Cost centres and foreign currencies (reloaded with `reload`). */
  costCentres: CostCentre[];
  currencies: Currency[];
  reload(): Promise<void>;
  confirm(message: string): Promise<boolean>;
  prompt(message: string, initial?: string): Promise<string | null>;
  notify(message: string, kind?: "ok" | "error"): void;
}

export const Ctx = createContext<AppCtx>(null as unknown as AppCtx);
export const useApp = () => useContext(Ctx);

/** Whether the screen this component lives in is the top (visible) one. */
export const ScreenActive = createContext(true);
export const useActive = () => useContext(ScreenActive);
