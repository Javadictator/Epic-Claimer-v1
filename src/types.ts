export type LoginStatus = "unknown" | "online" | "expired";
export type ClaimStatus =
  | "idle"
  | "checking"
  | "unclaimed"
  | "already_claimed"
  | "claimed"
  | "action_required"
  | "error";

export interface OwnedGameThumb {
  title: string;
  imageUrl?: string;
}

export interface Account {
  id: string;
  label: string;
  proxy?: string;
  loginStatus: LoginStatus;
  claimStatus: ClaimStatus;
  lastChecked?: string;
  ownedGames?: OwnedGameThumb[];
}

export interface AppSettings {
  delayMinSec: number;
  delayMaxSec: number;
  scheduleNotifyEnabled: boolean;
  estimateNextSchedule: string;
  scheduleNotifiedFor: string;
  startInTray: boolean;
  hideLogPanel: boolean;
  runInBackground: boolean;
  startOnBoot: boolean;
  lastCatalogKey: string;
  winX?: number | null;
  winY?: number | null;
  winWidth?: number | null;
  winHeight?: number | null;
}

export interface FreeGameItem {
  title: string;
  url: string;
  imageUrl: string;
  status: "free" | "upcoming";
  startDate: string;
  endDate: string;
}

export interface LogEntry {
  id: string;
  time: string;
  level: "info" | "success" | "warn" | "error";
  message: string;
}

export interface UpdateInfo {
  hasUpdate: boolean;
  currentVersion: string;
  latestVersion: string;
  downloadUrl: string;
  releaseUrl: string;
  releaseNotes: string;
}
