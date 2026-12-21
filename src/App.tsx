import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowUpCircle,
  BellRing,
  CalendarClock,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Copy,
  Download,
  ExternalLink,
  Gift,
  Github,
  Globe,
  Info,
  Library,
  LogIn,
  LogOut,
  Mail,
  RefreshCw,
  SearchCheck,
  SlidersHorizontal,
  Square,
  Terminal,
  Trash2,
  Upload,
  User,
  UserPlus,
  X,
  Zap,
} from "lucide-react";
import type { Account, AppSettings, FreeGameItem, LogEntry, UpdateInfo } from "./types";
import logoImg from "./assets/logo.png";
import { playClickSound, playSuccessSound, playWarnSound } from "./utils/sfx";

const GITHUB_URL = "https://github.com/Javadictator/Epic-Claimer-v1";
const FACEBOOK_URL = "https://www.facebook.com/profile.php?id=61569349890314";
const DEV_EMAIL = "willyasyraf@protonmail.com";

const DEFAULT_SETTINGS: AppSettings = {
  delayMinSec: 3,
  delayMaxSec: 8,
  scheduleNotifyEnabled: false,
  estimateNextSchedule: "",
  scheduleNotifiedFor: "",
  startInTray: true,
  hideLogPanel: false,
  runInBackground: true,
  startOnBoot: false,
  lastCatalogKey: "",
};

const LOGIN_LABELS: Record<Account["loginStatus"], string> = {
  unknown: "Belum Masuk",
  online: "Aktif",
  expired: "Sesi Kedaluwarsa",
};

const CLAIM_LABELS: Record<Account["claimStatus"], string> = {
  idle: "Siap",
  checking: "Memeriksa...",
  unclaimed: "Belum Diklaim",
  already_claimed: "Sudah Diklaim",
  claimed: "Sudah Diklaim",
  action_required: "Perlu Verifikasi",
  error: "Gagal",
};

function formatScheduleDisplay(isoOrLocal: string): string {
  if (!isoOrLocal) return "Tidak dijadwalkan";
  const d = new Date(isoOrLocal);
  if (Number.isNaN(d.getTime())) return isoOrLocal;
  return d.toLocaleString("id-ID", {
    weekday: "short",
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function toLocalInputString(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(
    d.getHours()
  )}:${pad(d.getMinutes())}`;
}

function getCountdownParts(targetStr: string) {
  if (!targetStr) return null;
  const target = new Date(targetStr).getTime();
  if (Number.isNaN(target)) return null;
  const diff = Math.max(0, target - Date.now());
  const days = Math.floor(diff / (1000 * 60 * 60 * 24));
  const hours = Math.floor((diff / (1000 * 60 * 60)) % 24);
  const mins = Math.floor((diff / (1000 * 60)) % 60);
  const secs = Math.floor((diff / 1000) % 60);
  const pad = (n: number) => String(n).padStart(2, "0");
  return {
    days: pad(days),
    hours: pad(hours),
    mins: pad(mins),
    secs: pad(secs),
  };
}

function parseProxyUrl(raw?: string) {
  if (!raw) return { protocol: "http", host: "", port: "", user: "", pass: "" };
  try {
    const u = new URL(raw);
    return {
      protocol: u.protocol.replace(":", "") || "http",
      host: u.hostname || "",
      port: u.port || "",
      user: decodeURIComponent(u.username || ""),
      pass: decodeURIComponent(u.password || ""),
    };
  } catch {
    return { protocol: "http", host: raw, port: "", user: "", pass: "" };
  }
}

function buildProxyUrl(
  protocol: string,
  host: string,
  port: string,
  user: string,
  pass: string
): string | undefined {
  const cleanHost = host.trim();
  if (!cleanHost) return undefined;
  const cleanPort = port.trim() ? `:${port.trim()}` : "";
  const auth = user.trim()
    ? `${encodeURIComponent(user.trim())}${pass ? `:${encodeURIComponent(pass)}` : ""}@`
    : "";
  return `${protocol}://${auth}${cleanHost}${cleanPort}`;
}

export default function App() {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [gameUrl, setGameUrl] = useState("");
  const [freeGames, setFreeGames] = useState<FreeGameItem[]>([]);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [logFilter, setLogFilter] = useState<"all" | "error">("all");
  const [logHeight, setLogHeight] = useState<number>(112);
  const draggingLogRef = useRef(false);
  const dragStartYRef = useRef(0);
  const dragStartHRef = useRef(112);
  const [isRunning, setIsRunning] = useState(false);
  const [isFetchingGames, setIsFetchingGames] = useState(false);
  const stopRequestedRef = useRef(false);
  const freeGamesRef = useRef<FreeGameItem[]>([]);
  const gameUrlRef = useRef("");
  const [scheduleAlert, setScheduleAlert] = useState(false);
  const [, setTick] = useState(0);

  // Modal Proxy / Tambah Akun
  const [addProxyModalOpen, setAddProxyModalOpen] = useState(false);
  const [editingAccount, setEditingAccount] = useState<Account | null>(null);
  const [proxyProto, setProxyProto] = useState("http");
  const [proxyHost, setProxyHost] = useState("");
  const [proxyPort, setProxyPort] = useState("");
  const [proxyUser, setProxyUser] = useState("");
  const [proxyPass, setProxyPass] = useState("");

  // Modal Pengaturan & Tentang
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateModalOpen, setUpdateModalOpen] = useState(false);
  const [updatingApp, setUpdatingApp] = useState(false);
  const [updateError, setUpdateError] = useState("");

  const pushLog = (level: LogEntry["level"], message: string) => {
    const time = new Date().toLocaleTimeString("id-ID", { hour12: false });
    setLogs((prev) => [
      { id: crypto.randomUUID(), time, level, message },
      ...prev.slice(0, 199),
    ]);
  };

  useEffect(() => {
    const timer = window.setTimeout(() => {
      invoke<UpdateInfo>("check_app_update")
        .then((info) => {
          if (info && info.hasUpdate) {
            setUpdateInfo(info);
            pushLog("success", `Pembaruan baru tersedia: v${info.latestVersion}`);
          }
        })
        .catch(() => {});
    }, 2500);
    return () => window.clearTimeout(timer);
  }, []);

  async function handleApplyUpdate() {
    if (!updateInfo) return;
    playClickSound();
    setUpdateError("");
    if (!updateInfo.downloadUrl) {
      await invoke("open_external_url", { url: updateInfo.releaseUrl }).catch(() => {});
      return;
    }
    setUpdatingApp(true);
    try {
      pushLog("info", `Mengunduh pembaruan v${updateInfo.latestVersion}...`);
      await invoke("apply_app_update", { downloadUrl: updateInfo.downloadUrl });
    } catch (err) {
      setUpdatingApp(false);
      setUpdateError(String(err));
      playWarnSound();
    }
  }

  useEffect(() => {
    freeGamesRef.current = freeGames;
  }, [freeGames]);

  useEffect(() => {
    gameUrlRef.current = gameUrl;
  }, [gameUrl]);

  useEffect(() => {
    const timer = setInterval(() => {
      if (settings.estimateNextSchedule) setTick((t) => t + 1);
    }, 1000);
    return () => clearInterval(timer);
  }, [settings.estimateNextSchedule]);

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      if (!draggingLogRef.current) return;
      const delta = dragStartYRef.current - e.clientY;
      const nextH = Math.max(64, Math.min(260, dragStartHRef.current + delta));
      setLogHeight(nextH);
    };
    const onUp = () => {
      draggingLogRef.current = false;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, []);

  // Penyesuaian ukuran jendela yang aman terhadap batas monitor & taskbar
  useEffect(() => {
    const targetW = accounts.length > 2 ? 680 : 540;
    const rows = accounts.length > 2 ? Math.ceil(accounts.length / 2) : accounts.length;
    const extraH = Math.min(180, Math.max(0, (rows - 2) * 86));
    const targetH = 650 + extraH;
    const timer = setTimeout(() => {
      invoke("adjust_window_size", { width: targetW, height: targetH }).catch(() => {});
    }, 120);
    return () => clearTimeout(timer);
  }, [accounts.length]);

  useEffect(() => {
    let mounted = true;
    const unlistenLog = listen<{ level: LogEntry["level"]; message: string }>(
      "claimer-log",
      (event) => {
        pushLog(event.payload.level, event.payload.message);
        if (event.payload.level === "success") playSuccessSound();
        if (event.payload.level === "warn" || event.payload.level === "error") playWarnSound();
      }
    );

    const unlistenStatus = listen<{
      accountId: string;
      label?: string;
      loginStatus?: Account["loginStatus"];
      claimStatus?: Account["claimStatus"];
      ownedGames?: Account["ownedGames"];
    }>("account-status", (event) => {
      setAccounts((prev) =>
        prev.map((acc) => {
          if (acc.id !== event.payload.accountId) return acc;
          const activeFree = freeGamesRef.current.filter((g) => g.status === "free");
          const incomingOwned = event.payload.ownedGames
            ? event.payload.ownedGames.map((og) => {
                const matchFg = freeGamesRef.current.find(
                  (fg) =>
                    og.title.toLowerCase().includes(fg.title.toLowerCase()) ||
                    fg.title.toLowerCase().includes(og.title.toLowerCase())
                );
                return {
                  ...og,
                  imageUrl: og.imageUrl || matchFg?.imageUrl,
                };
              })
            : acc.ownedGames;

          let nextClaim = event.payload.claimStatus ?? acc.claimStatus;
          if (incomingOwned && incomingOwned.length > 0 && activeFree.length > 0) {
            const ownedLower = incomingOwned.map((g) => g.title.toLowerCase());
            const matched = activeFree.some((fg) =>
              ownedLower.some(
                (ot) =>
                  ot.includes(fg.title.toLowerCase()) ||
                  fg.title.toLowerCase().includes(ot)
              )
            );
            if (matched) {
              nextClaim = "already_claimed";
            }
          }
          return {
            ...acc,
            label: event.payload.label ?? acc.label,
            loginStatus: event.payload.loginStatus ?? acc.loginStatus,
            claimStatus: nextClaim,
            ownedGames: incomingOwned,
            lastChecked: new Date().toLocaleTimeString("id-ID", { hour12: false }),
          };
        })
      );
    });

    const unlistenReminder = listen("schedule-reminder", () => {
      setScheduleAlert(true);
      playWarnSound();
      pushLog("warn", "Jadwal klaim game gratis berikutnya telah tiba.");
    });

    invoke<AppSettings>("get_settings")
      .then((s) => {
        if (mounted) setSettings({ ...DEFAULT_SETTINGS, ...s });
      })
      .catch(() => {});

    invoke<Account[]>("get_accounts")
      .then(async (loaded) => {
        if (!mounted) return;
        setAccounts(loaded);
        if (loaded.length > 0) {
          pushLog("info", `Memeriksa sesi tersimpan untuk ${loaded.length} akun...`);
          // Antrean paralel terbatas (2 akun sekaligus) agar UI tetap ringan untuk 36+ akun
          const queue = [...loaded];
          const worker = async () => {
            while (queue.length > 0 && mounted) {
              const acc = queue.shift();
              if (!acc) break;
              await new Promise<void>((resolve) => {
                let unlisten: (() => void) | null = null;
                const to = setTimeout(() => {
                  if (unlisten) unlisten();
                  resolve();
                }, 15000);
                listen<{ accountId: string }>("verify-finished", (ev) => {
                  if (ev.payload.accountId === acc.id) {
                    clearTimeout(to);
                    if (unlisten) unlisten();
                    resolve();
                  }
                }).then((fn) => {
                  unlisten = fn;
                  invoke("verify_account_session", { accountId: acc.id }).catch(() => {
                    clearTimeout(to);
                    if (unlisten) unlisten();
                    resolve();
                  });
                });
              });
            }
          };
          await Promise.all([worker(), worker()]);
          if (mounted) pushLog("info", "Pemeriksaan sesi awal selesai.");
        }
      })
      .catch((e) => pushLog("error", `Gagal memuat daftar akun: ${String(e)}`));

    return () => {
      mounted = false;
      unlistenLog.then((f) => f());
      unlistenStatus.then((f) => f());
      unlistenReminder.then((f) => f());
    };
  }, []);

  const onlineCount = useMemo(
    () => accounts.filter((a) => a.loginStatus === "online").length,
    [accounts]
  );

  const filteredLogs = useMemo(
    () => (logFilter === "error" ? logs.filter((l) => l.level === "error") : logs),
    [logs, logFilter]
  );

  const countdown = getCountdownParts(settings.estimateNextSchedule);

  const handleFetchFreeGames = async () => {
    playClickSound();
    setIsFetchingGames(true);
    pushLog("info", "Memeriksa jadwal game gratis Epic Games Store...");
    try {
      const items = await invoke<FreeGameItem[]>("fetch_weekly_free_games");
      setFreeGames(items);
      const freeItems = items.filter((i) => i.status === "free");
      const catalogKey = freeItems
        .map((i) => i.url)
        .sort()
        .join("|");

      if (freeItems.length > 0) {
        setGameUrl(freeItems.map((i) => i.url).join("\n"));
      }

      // Reset status akun menjadi idle jika katalog berbeda dari sebelumnya
      const catalogChanged = catalogKey !== "" && catalogKey !== settings.lastCatalogKey;
      if (catalogChanged) {
        const resetList = await invoke<Account[]>("reset_accounts_claim_status").catch(() => null);
        if (resetList) {
          setAccounts(resetList);
        } else {
          setAccounts((prev) => prev.map((a) => ({ ...a, claimStatus: "idle" })));
        }
        pushLog("info", "Katalog baru terdeteksi — status klaim seluruh akun direset ke Siap.");
      }

      // Perkaya thumbnail game yang dimiliki menggunakan katalog terbaru
      setAccounts((prev) =>
        prev.map((acc) => {
          if (!acc.ownedGames || acc.ownedGames.length === 0) return acc;
          const enriched = acc.ownedGames.map((og) => {
            if (og.imageUrl) return og;
            const match = items.find(
              (fg) =>
                og.title.toLowerCase().includes(fg.title.toLowerCase()) ||
                fg.title.toLowerCase().includes(og.title.toLowerCase())
            );
            return match ? { ...og, imageUrl: match.imageUrl } : og;
          });
          return { ...acc, ownedGames: enriched };
        })
      );

      // Update lastCatalogKey (jadwal alarm tetap opsional sesuai pengaturan pengguna)
      const nextDate =
        freeItems[0]?.endDate && freeItems[0].endDate !== "-"
          ? freeItems[0].endDate
          : items.find((i) => i.startDate && i.startDate !== "-")?.startDate;
      const suggestedLocal =
        settings.scheduleNotifyEnabled && nextDate ? toLocalInputString(nextDate) : settings.estimateNextSchedule;

      const nextSettings: AppSettings = {
        ...settings,
        lastCatalogKey: catalogKey,
        estimateNextSchedule: suggestedLocal,
        scheduleNotifiedFor: suggestedLocal !== settings.estimateNextSchedule ? "" : settings.scheduleNotifiedFor,
      };
      setSettings(nextSettings);
      await invoke("save_settings", { settings: nextSettings }).catch(() => {});

      playSuccessSound();
      pushLog("success", `${items.length} jadwal game berhasil dimuat.`);
    } catch (e) {
      playWarnSound();
      pushLog("error", `Gagal memuat jadwal: ${String(e)}`);
    } finally {
      setIsFetchingGames(false);
    }
  };

  const openProxyModal = (acc: Account | null) => {
    playClickSound();
    setEditingAccount(acc);
    const parsed = parseProxyUrl(acc?.proxy);
    setProxyProto(parsed.protocol);
    setProxyHost(parsed.host);
    setProxyPort(parsed.port);
    setProxyUser(parsed.user);
    setProxyPass(parsed.pass);
    setAddProxyModalOpen(true);
  };

  const handleConfirmAddAndLogin = async () => {
    playClickSound();
    const assembledProxy = buildProxyUrl(
      proxyProto,
      proxyHost,
      proxyPort,
      proxyUser,
      proxyPass
    );
    const newAcc: Account = editingAccount
      ? { ...editingAccount, proxy: assembledProxy }
      : {
          id: `acc_${Date.now()}`,
          label: "Menunggu Masuk...",
          proxy: assembledProxy,
          loginStatus: "unknown",
          claimStatus: "idle",
        };

    try {
      const updated = await invoke<Account[]>("save_account", { account: newAcc });
      setAccounts(updated);
      setAddProxyModalOpen(false);
      if (!editingAccount) {
        await invoke("open_account_login_window", { accountId: newAcc.id });
      } else {
        pushLog("info", `Pengaturan proxy untuk "${newAcc.label}" diperbarui.`);
      }
    } catch (e) {
      pushLog("error", `Gagal memproses akun: ${String(e)}`);
    }
  };

  const handleLogoutAccount = async (acc: Account) => {
    playClickSound();
    try {
      const updated = await invoke<Account[]>("logout_account", { accountId: acc.id });
      setAccounts(updated);
      pushLog("warn", `[${acc.label}] Berhasil keluar dari sesi.`);
    } catch (e) {
      pushLog("error", `Gagal keluar sesi: ${String(e)}`);
    }
  };

  const handleDeleteAccount = async (acc: Account) => {
    playClickSound();
    try {
      const updated = await invoke<Account[]>("delete_account", { accountId: acc.id });
      setAccounts(updated);
      pushLog("warn", `[${acc.label}] Akun dihapus dari daftar.`);
    } catch (e) {
      pushLog("error", `Gagal menghapus akun: ${String(e)}`);
    }
  };

  const handleOpenLogin = async (acc: Account) => {
    playClickSound();
    pushLog("info", "Membuka jendela masuk Epic Games...");
    try {
      await invoke("open_account_login_window", { accountId: acc.id });
    } catch (e) {
      pushLog("error", `Gagal membuka jendela masuk: ${String(e)}`);
    }
  };

  const handleSyncPurchases = async (acc: Account) => {
    playClickSound();
    pushLog("info", `[${acc.label}] Memeriksa riwayat kepemilikan game...`);
    try {
      await invoke("sync_account_purchases", { accountId: acc.id });
    } catch (e) {
      pushLog("error", `[${acc.label}] Gagal sinkronisasi kepemilikan: ${String(e)}`);
    }
  };

  const runAccountAndWait = (
    acc: Account,
    url: string,
    options?: { forceVisible?: boolean; checkOnly?: boolean }
  ) =>
    new Promise<void>((resolve) => {
      let unlisten: (() => void) | null = null;
      const timeout = setTimeout(() => {
        if (unlisten) unlisten();
        resolve();
      }, 50000);

      listen<{ accountId: string }>("claim-finished", (ev) => {
        if (ev.payload.accountId === acc.id) {
          clearTimeout(timeout);
          if (unlisten) unlisten();
          resolve();
        }
      }).then((fn) => {
        unlisten = fn;
        invoke("check_and_claim_account", {
          accountId: acc.id,
          gameUrl: url,
          forceVisible: options?.forceVisible ?? false,
          checkOnly: options?.checkOnly ?? false,
        }).catch((e) => {
          pushLog("error", `[${acc.label}] Kesalahan: ${String(e)}`);
          clearTimeout(timeout);
          if (unlisten) unlisten();
          resolve();
        });
      });
    });

  const handleCheckStatusSingle = async (acc: Account) => {
    playClickSound();
    const firstUrl = gameUrl
      .split(/\n|,/)
      .map((u) => u.trim())
      .find(Boolean);
    if (!firstUrl) {
      pushLog("warn", "Tekan Perbarui Jadwal atau masukkan tautan game terlebih dahulu.");
      return;
    }
    const needManual = acc.claimStatus === "action_required";
    await runAccountAndWait(acc, firstUrl, { forceVisible: needManual, checkOnly: true });
  };

  const handleClaimSingle = async (acc: Account) => {
    playClickSound();
    const firstUrl = gameUrl
      .split(/\n|,/)
      .map((u) => u.trim())
      .find(Boolean);
    if (!firstUrl) {
      pushLog("warn", "Tekan Perbarui Jadwal atau masukkan tautan game terlebih dahulu.");
      return;
    }
    await runAccountAndWait(acc, firstUrl, { forceVisible: false, checkOnly: false });
  };

  const handleRunAll = async () => {
    playClickSound();
    const upcomingUrls = new Set(
      freeGames.filter((g) => g.status === "upcoming").map((g) => g.url)
    );
    const urls = gameUrl
      .split(/\n|,/)
      .map((u) => u.trim())
      .filter((u) => Boolean(u) && !upcomingUrls.has(u));

    if (urls.length === 0 || accounts.length === 0) {
      pushLog("warn", "Tautan game gratis atau daftar akun belum tersedia.");
      return;
    }
    stopRequestedRef.current = false;
    setScheduleAlert(false);
    setIsRunning(true);

    let processedCount = 0;
    pushLog("info", `Memulai antrean klaim (${accounts.length} akun)...`);

    for (const acc of accounts) {
      if (stopRequestedRef.current) break;
      if (acc.loginStatus !== "online") {
        pushLog("warn", `[${acc.label}] Dilewati (belum masuk atau sesi kedaluwarsa).`);
        continue;
      }
      if (acc.claimStatus === "action_required") {
        pushLog("warn", `[${acc.label}] Dilewati (perlu verifikasi manual/PIN).`);
        continue;
      }
      if (acc.claimStatus === "already_claimed" || acc.claimStatus === "claimed") {
        continue;
      }
      processedCount++;
      for (const url of urls) {
        if (stopRequestedRef.current) break;
        await runAccountAndWait(acc, url, { forceVisible: false, checkOnly: false });
        if (stopRequestedRef.current) break;
        const delay =
          Math.floor(
            Math.random() * (settings.delayMaxSec - settings.delayMinSec + 1)
          ) + settings.delayMinSec;
        await new Promise((r) => setTimeout(r, delay * 1000));
      }
    }

    setIsRunning(false);
    if (stopRequestedRef.current) {
      pushLog("warn", "Antrean dihentikan.");
    } else if (processedCount === 0) {
      pushLog("info", "Tidak ada akun yang perlu diproses. Tekan Perbarui Jadwal bila katalog baru tersedia.");
    } else {
      playSuccessSound();
      pushLog("success", `Seluruh antrean selesai (${processedCount} akun diproses).`);
    }
  };

  const handleToggleFreeGame = (url: string) => {
    playClickSound();
    const current = gameUrl
      .split(/\n|,/)
      .map((u) => u.trim())
      .filter(Boolean);
    if (current.includes(url)) {
      if (current.length > 1) {
        setGameUrl(current.filter((u) => u !== url).join("\n"));
      }
    } else {
      const freeCount = freeGames.filter((g) => g.status === "free").length;
      if (freeCount > 1) {
        setGameUrl([...current, url].join("\n"));
      } else {
        setGameUrl(url);
      }
    }
  };

  const handleImportProfileBackup = async () => {
    playClickSound();
    try {
      const msg = await invoke<string>("import_account_backup");
      const updated = await invoke<Account[]>("get_accounts");
      setAccounts(updated);
      invoke<AppSettings>("get_settings")
        .then((s) => setSettings({ ...DEFAULT_SETTINGS, ...s }))
        .catch(() => {});
      pushLog("success", msg);
    } catch (e) {
      const errStr = String(e);
      if (!errStr.includes("Dibatalkan")) {
        pushLog("error", `Gagal mengimpor profil: ${errStr}`);
      }
    }
  };

  const handleExportProfileBackup = async () => {
    playClickSound();
    try {
      const msg = await invoke<string>("export_account_backup");
      pushLog("success", msg);
    } catch (e) {
      const errStr = String(e);
      if (!errStr.includes("Dibatalkan")) {
        pushLog("error", `Gagal mengekspor profil: ${errStr}`);
      }
    }
  };

  const handleSaveSettings = async () => {
    playClickSound();
    const minVal = Math.max(3, Math.min(60, Number(settings.delayMinSec) || 3));
    const maxVal = Math.max(minVal, Math.min(60, Number(settings.delayMaxSec) || minVal));
    const normalized: AppSettings = {
      ...settings,
      delayMinSec: minVal,
      delayMaxSec: maxVal,
      estimateNextSchedule: settings.scheduleNotifyEnabled ? settings.estimateNextSchedule : "",
    };
    setSettings(normalized);
    try {
      await invoke("save_settings", { settings: normalized });
      setSettingsOpen(false);
      pushLog("info", "Pengaturan berhasil disimpan.");
    } catch (e) {
      pushLog("error", `Gagal menyimpan pengaturan: ${String(e)}`);
    }
  };

  const toggleHideLog = async () => {
    playClickSound();
    const next = { ...settings, hideLogPanel: !settings.hideLogPanel };
    setSettings(next);
    await invoke("save_ui_settings", { settings: next }).catch(() => {});
  };

  return (
    <div
      className="app-shell"
      onContextMenu={(e) => {
        const target = e.target as HTMLElement;
        if (!target.closest("textarea.game-url-input")) {
          e.preventDefault();
        }
      }}
    >
      <header className="app-header">
        <div className="brand">
          <img src={logoImg} alt="Logo" className="brand-logo" />
          <div className="brand-meta">
            <span className="status-pill" title="Jumlah akun dengan sesi aktif">
              <span className="brand-dot" />
              {onlineCount}/{accounts.length} akun aktif
            </span>
            <span className="version-badge">v1.1.1</span>
          </div>
        </div>
        <div className="header-actions">
          {updateInfo?.hasUpdate && (
            <button
              className="update-btn"
              onClick={() => {
                playClickSound();
                setUpdateError("");
                setUpdateModalOpen(true);
              }}
              title={`Pembaruan v${updateInfo.latestVersion} tersedia — klik untuk perbarui otomatis`}
            >
              <ArrowUpCircle size={14} />
              <span>v{updateInfo.latestVersion}</span>
            </button>
          )}
          <button
            className="icon-btn"
            onClick={() => openProxyModal(null)}
            title="Tambah akun Epic Games baru (bisa disertai proxy opsional)"
          >
            <UserPlus size={16} />
          </button>
          <button
            className="icon-btn"
            onClick={() => {
              playClickSound();
              setAboutOpen(true);
            }}
            title="Tentang aplikasi, pengembang & tautan GitHub"
          >
            <Info size={16} />
          </button>
          <button
            className="icon-btn"
            onClick={() => {
              playClickSound();
              setSettingsOpen(true);
            }}
            title="Buka pengaturan jeda, alarm jadwal, dan pencadangan profil"
          >
            <SlidersHorizontal size={16} />
          </button>
        </div>
      </header>

      {scheduleAlert && (
        <div className="alert-banner">
          <div className="alert-left">
            <BellRing size={15} />
            <span>Waktunya mengklaim game gratis terbaru!</span>
          </div>
          <button
            className="mini-btn"
            onClick={() => {
              playClickSound();
              setScheduleAlert(false);
            }}
            title="Tutup peringatan jadwal"
          >
            Tutup
          </button>
        </div>
      )}

      <section
        className={`schedule-hero ${settings.estimateNextSchedule ? "active" : ""}`}
        title="Atur tanggal dan aktifkan Ingatkan perangkat di Pengaturan untuk menyalakan alarm Windows 11"
      >
        <div className="schedule-hero-left">
          <div className="schedule-badge">
            <CalendarClock size={13} /> Estimate Next Schedule
          </div>
          <div className="schedule-date">
            {formatScheduleDisplay(settings.estimateNextSchedule)}
          </div>
        </div>
        {countdown ? (
          <div className="countdown-grid">
            <div className="cd-box">
              <strong>{countdown.days}</strong>
              <span>Hari</span>
            </div>
            <div className="cd-box">
              <strong>{countdown.hours}</strong>
              <span>Jam</span>
            </div>
            <div className="cd-box">
              <strong>{countdown.mins}</strong>
              <span>Mnt</span>
            </div>
            <div className="cd-box">
              <strong>{countdown.secs}</strong>
              <span>Dtk</span>
            </div>
          </div>
        ) : (
          <button
            className="ghost-btn"
            onClick={() => {
              playClickSound();
              setSettingsOpen(true);
            }}
            title="Atur pengingat alarm jadwal klaim game gratis"
          >
            Atur Alarm
          </button>
        )}
      </section>

      <section className="card link-card">
        <div className="card-top">
          <label>Tautan Game</label>
          <button
            className="ghost-btn"
            onClick={handleFetchFreeGames}
            disabled={isFetchingGames}
            title="Ambil daftar game gratis terbaru dari Epic Games Store dan reset status bila katalog berubah"
          >
            <RefreshCw size={13} className={isFetchingGames ? "spin" : ""} />{" "}
            {isFetchingGames ? "Memuat..." : "Perbarui Jadwal"}
          </button>
        </div>
        <textarea
          className="game-url-input"
          rows={2}
          placeholder="Tempel tautan game Epic Games Store atau tekan Perbarui Jadwal"
          title="Masukkan satu atau beberapa tautan game per baris. Game berstatus Gratis Sekarang akan otomatis terisi."
          value={gameUrl}
          onChange={(e) => setGameUrl(e.target.value)}
        />
        {freeGames.length > 0 && (
          <div className="game-strip">
            {freeGames.map((g) => (
              <button
                key={g.url}
                className={`game-card-mini ${gameUrl.includes(g.url) ? "selected" : ""}`}
                onClick={() => g.status === "free" && handleToggleFreeGame(g.url)}
                title={
                  g.status === "free"
                    ? `Klik untuk memilih atau membatalkan pilihan ${g.title}`
                    : `${g.title} belum dibuka untuk diklaim`
                }
              >
                {g.imageUrl && <img src={g.imageUrl} alt={g.title} loading="lazy" />}
                <div className="game-card-info">
                  <span className={`pill ${g.status}`}>
                    {g.status === "free" ? "Gratis Sekarang" : "Segera Hadir"}
                  </span>
                  <div className="game-title">{g.title}</div>
                  <div className="game-date">
                    {g.status === "free"
                      ? `Hingga ${formatScheduleDisplay(g.endDate)}`
                      : `Mulai ${formatScheduleDisplay(g.startDate)}`}
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}
        <div className="run-row">
          <button
            className={`primary-btn ${isRunning ? "stop-mode" : ""}`}
            title={
              isRunning
                ? "Hentikan antrean klaim yang sedang berjalan"
                : "Jalankan pemeriksaan status dan klaim otomatis untuk semua akun aktif"
            }
            onClick={() => {
              if (isRunning) {
                playClickSound();
                stopRequestedRef.current = true;
              } else {
                handleRunAll();
              }
            }}
          >
            {isRunning ? <Square size={14} /> : <Zap size={14} />}
            {isRunning ? "Hentikan" : "Claim"}
          </button>
        </div>
      </section>

      <section className="account-list">
        {accounts.length === 0 ? (
          <div className="empty-state">
            Belum ada akun terdaftar. Tekan tombol + di kanan atas untuk masuk.
          </div>
        ) : (
          <div className={accounts.length > 2 ? "account-grid" : "account-stack"}>
            {accounts.map((acc) => {
            const isClaimDone =
              acc.claimStatus === "already_claimed" || acc.claimStatus === "claimed";
            const isUnclaimed = acc.claimStatus === "unclaimed";
            return (
              <div key={acc.id} className="card account-card">
                <div className="acc-top-row">
                  <div className="acc-left">
                    <span
                      className={`status-dot ${acc.loginStatus}`}
                      title={`Status sesi: ${LOGIN_LABELS[acc.loginStatus]}`}
                    />
                    <div className="acc-text">
                      <div className="acc-name" title={acc.label}>
                        {acc.label}
                      </div>
                      <div className="acc-meta">
                        <span>{LOGIN_LABELS[acc.loginStatus]}</span> ·{" "}
                        <strong className={`claim-${acc.claimStatus}`}>
                          {CLAIM_LABELS[acc.claimStatus]}
                        </strong>
                      </div>
                    </div>
                  </div>
                  <div className="acc-actions">
                    {acc.loginStatus !== "online" && (
                      <button
                        className="icon-btn"
                        onClick={() => handleOpenLogin(acc)}
                        title="Masuk ke akun Epic Games"
                      >
                        <LogIn size={14} />
                      </button>
                    )}

                    {/* Tombol Periksa Status (tampil jika belum terkonfirmasi unclaimed/done) */}
                    {acc.loginStatus === "online" && !isClaimDone && !isUnclaimed && (
                      <button
                        className="icon-btn check-btn"
                        onClick={() => handleCheckStatusSingle(acc)}
                        title="Periksa status kepemilikan game untuk akun ini"
                      >
                        <SearchCheck size={14} />
                      </button>
                    )}

                    {/* Tombol Klaim (menggantikan Periksa Status setelah terkonfirmasi Belum Diklaim) */}
                    {acc.loginStatus === "online" && isUnclaimed && (
                      <button
                        className="icon-btn claim-now-btn"
                        onClick={() => handleClaimSingle(acc)}
                        title="Klaim game gratis ini sekarang untuk akun ini"
                      >
                        <Zap size={14} />
                      </button>
                    )}

                    {acc.loginStatus === "online" && (
                      <button
                        className="icon-btn"
                        onClick={() => handleSyncPurchases(acc)}
                        title="Periksa riwayat kepemilikan game dari transaksi Epic Games"
                      >
                        <Library size={14} />
                      </button>
                    )}
                    <button
                      className="icon-btn"
                      onClick={() => openProxyModal(acc)}
                      title="Atur proxy khusus untuk akun ini"
                    >
                      <Globe size={14} />
                    </button>
                    {acc.loginStatus !== "unknown" ? (
                      <button
                        className="icon-btn"
                        onClick={() => handleLogoutAccount(acc)}
                        title="Keluar dari sesi akun (memunculkan tombol Hapus Akun)"
                      >
                        <LogOut size={14} />
                      </button>
                    ) : (
                      <button
                        className="icon-btn danger-icon"
                        onClick={() => handleDeleteAccount(acc)}
                        title="Hapus akun beserta cache profilnya secara permanen"
                      >
                        <Trash2 size={14} />
                      </button>
                    )}
                  </div>
                </div>

                {acc.ownedGames && acc.ownedGames.length > 0 && (
                  <div className="owned-strip" title="Game yang dimiliki pada riwayat transaksi akun ini">
                    {acc.ownedGames.slice(0, 12).map((og) => (
                      <div key={og.title} className="owned-chip" title={og.title}>
                        {og.imageUrl ? (
                          <img src={og.imageUrl} alt={og.title} loading="lazy" />
                        ) : (
                          <Gift size={11} />
                        )}
                        <span>{og.title}</span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            );
            })}
          </div>
        )}
      </section>

      <section className="log-drawer">
        {!settings.hideLogPanel && (
          <div
            className="log-resizer"
            title="Seret ke atas atau ke bawah untuk mengubah tinggi panel log"
            onMouseDown={(e) => {
              draggingLogRef.current = true;
              dragStartYRef.current = e.clientY;
              dragStartHRef.current = logHeight;
            }}
          />
        )}
        <div
          className="log-header"
          onClick={toggleHideLog}
          title="Klik untuk menampilkan atau menyembunyikan catatan aktivitas"
        >
          <span className="log-title">
            <Terminal size={14} /> Log Aktivitas ({logs.length})
          </span>
          <div className="log-controls" onClick={(e) => e.stopPropagation()}>
            {!settings.hideLogPanel && (
              <>
                <button
                  className="mini-btn"
                  onClick={() => {
                    playClickSound();
                    setLogFilter((f) => (f === "all" ? "error" : "all"));
                  }}
                  title="Saring tampilan log (Semua atau Error saja)"
                >
                  {logFilter === "all" ? "Semua" : "Error"}
                </button>
                <button
                  className="mini-btn"
                  onClick={() => {
                    playClickSound();
                    navigator.clipboard.writeText(
                      filteredLogs.map((l) => `[${l.time}] ${l.message}`).join("\n")
                    );
                  }}
                  title="Salin seluruh log ke papan klip"
                >
                  <Copy size={12} />
                </button>
                <button
                  className="mini-btn"
                  onClick={() => {
                    playClickSound();
                    setLogs([]);
                  }}
                  title="Bersihkan seluruh log dari tampilan"
                >
                  <Trash2 size={12} />
                </button>
              </>
            )}
            <button
              className="mini-btn"
              onClick={toggleHideLog}
              title={settings.hideLogPanel ? "Tampilkan panel log" : "Sembunyikan panel log"}
            >
              {settings.hideLogPanel ? <ChevronUp size={14} /> : <ChevronDown size={14} />}
            </button>
          </div>
        </div>
        {!settings.hideLogPanel && (
          <div className="log-body" style={{ height: `${logHeight}px` }}>
            {filteredLogs.length === 0 ? (
              <div className="log-empty">
                {logFilter === "error" ? "Tidak ada log error." : "Belum ada aktivitas."}
              </div>
            ) : (
              filteredLogs.map((l) => (
                <div key={l.id} className={`log-line ${l.level}`}>
                  <span className="log-time">{l.time}</span>
                  <span>{l.message}</span>
                </div>
              ))
            )}
          </div>
        )}
      </section>

      {/* Modal Tambah Akun / Pengaturan Proxy */}
      {addProxyModalOpen && (
        <div className="modal-backdrop" onClick={() => setAddProxyModalOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h2>{editingAccount ? `Proxy · ${editingAccount.label}` : "Tambah Akun"}</h2>
              <button
                className="icon-btn"
                onClick={() => {
                  playClickSound();
                  setAddProxyModalOpen(false);
                }}
                title="Tutup modal"
              >
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <div className="grid-proxy">
                <div>
                  <label>Protokol</label>
                  <select
                    value={proxyProto}
                    onChange={(e) => setProxyProto(e.target.value)}
                    title="Pilih protokol proxy (HTTP atau SOCKS5)"
                  >
                    <option value="http">HTTP</option>
                    <option value="socks5">SOCKS5</option>
                  </select>
                </div>
                <div>
                  <label>Host / Alamat IP (Opsional)</label>
                  <input
                    value={proxyHost}
                    onChange={(e) => setProxyHost(e.target.value)}
                    placeholder="127.0.0.1"
                  />
                </div>
                <div>
                  <label>Port</label>
                  <input
                    value={proxyPort}
                    onChange={(e) => setProxyPort(e.target.value)}
                    placeholder="8080"
                  />
                </div>
              </div>
              <div className="grid-2">
                <div>
                  <label>Username (Opsional)</label>
                  <input
                    value={proxyUser}
                    onChange={(e) => setProxyUser(e.target.value)}
                    placeholder="user"
                  />
                </div>
                <div>
                  <label>Kata Sandi (Opsional)</label>
                  <input
                    type="password"
                    value={proxyPass}
                    onChange={(e) => setProxyPass(e.target.value)}
                    placeholder="••••••"
                  />
                </div>
              </div>
            </div>
            <div className="modal-footer">
              <button className="primary-btn" onClick={handleConfirmAddAndLogin}>
                <CheckCircle2 size={14} />{" "}
                {editingAccount ? "Simpan Proxy" : "Masuk ke Epic Games"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Modal Pengaturan */}
      {settingsOpen && (
        <div className="modal-backdrop" onClick={() => setSettingsOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h2>Pengaturan</h2>
              <button
                className="icon-btn"
                onClick={() => {
                  playClickSound();
                  setSettingsOpen(false);
                }}
                title="Tutup pengaturan"
              >
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <div className="grid-2">
                <div>
                  <label title="Terkunci paling rendah 3 detik agar tidak terlalu cepat">
                    Jeda Minimal (min. 3 dtk)
                  </label>
                  <input
                    type="number"
                    min={3}
                    max={60}
                    value={settings.delayMinSec}
                    onChange={(e) => {
                      const v = Math.max(3, Math.min(60, Number(e.target.value) || 3));
                      setSettings({
                        ...settings,
                        delayMinSec: v,
                        delayMaxSec: Math.max(v, settings.delayMaxSec),
                      });
                    }}
                    title="Waktu tunggu paling singkat sebelum memproses akun berikutnya (terkunci minimal 3 detik)"
                  />
                </div>
                <div>
                  <label title="Terkunci paling tinggi 60 detik untuk jeda acak">
                    Jeda Maksimal (maks. 60 dtk)
                  </label>
                  <input
                    type="number"
                    min={3}
                    max={60}
                    value={settings.delayMaxSec}
                    onChange={(e) => {
                      const v = Math.max(
                        settings.delayMinSec,
                        Math.min(60, Number(e.target.value) || 60)
                      );
                      setSettings({ ...settings, delayMaxSec: v });
                    }}
                    title="Batas atas jeda acak antar-akun agar terlihat alami (terkunci maksimal 60 detik)"
                  />
                </div>
              </div>
              <label>Estimate Next Schedule (Opsional)</label>
              <input
                type="datetime-local"
                value={settings.estimateNextSchedule}
                disabled={!settings.scheduleNotifyEnabled}
                onChange={(e) =>
                  setSettings({
                    ...settings,
                    estimateNextSchedule: e.target.value,
                    scheduleNotifiedFor: "",
                  })
                }
                title="Aktifkan Ingatkan perangkat di bawah untuk mengatur alarm sistem Windows 11"
              />
              <label
                className="checkbox-row"
                title="Jalankan proses pemeriksaan dan klaim secara tersembunyi di balik layar"
              >
                <input
                  type="checkbox"
                  checked={settings.runInBackground}
                  onChange={(e) =>
                    setSettings({ ...settings, runInBackground: e.target.checked })
                  }
                />
                Background Process
              </label>
              <label
                className="checkbox-row"
                title="Daftarkan alarm resmi ke Windows Task Scheduler dengan suara alarm bawaan Windows 11 (dihapus otomatis saat dinonaktifkan)"
              >
                <input
                  type="checkbox"
                  checked={settings.scheduleNotifyEnabled}
                  onChange={(e) =>
                    setSettings({
                      ...settings,
                      scheduleNotifyEnabled: e.target.checked,
                      estimateNextSchedule: e.target.checked ? settings.estimateNextSchedule : "",
                    })
                  }
                />
                Ingatkan perangkat
              </label>
              <label
                className="checkbox-row"
                title="Sembunyikan jendela ke baki sistem (System Tray) saat tombol tutup ditekan"
              >
                <input
                  type="checkbox"
                  checked={settings.startInTray}
                  onChange={(e) =>
                    setSettings({ ...settings, startInTray: e.target.checked })
                  }
                />
                Sembunyikan ke System Tray saat ditutup
              </label>
              <label
                className="checkbox-row"
                title="Jalankan aplikasi secara otomatis saat Windows menyala"
              >
                <input
                  type="checkbox"
                  checked={settings.startOnBoot}
                  onChange={(e) =>
                    setSettings({ ...settings, startOnBoot: e.target.checked })
                  }
                />
                Start on Boot (Jalankan saat Windows menyala)
              </label>
              <div className="backup-row">
                <button
                  type="button"
                  className="ghost-btn"
                  onClick={handleImportProfileBackup}
                  title="Impor satu file cadangan profil akun (.epbak)"
                >
                  <Upload size={13} /> Impor Profil (.epbak)
                </button>
                <button
                  type="button"
                  className="ghost-btn"
                  onClick={handleExportProfileBackup}
                  title="Buat file cadangan ringan profil akun dan pengaturan (.epbak)"
                >
                  <Download size={13} /> Ekspor (.epbak)
                </button>
              </div>
            </div>
            <div className="modal-footer">
              <button className="primary-btn" onClick={handleSaveSettings}>
                Simpan Pengaturan
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Modal Tentang Aplikasi (About) */}
      {updateModalOpen && updateInfo && (
        <div className="modal-backdrop" onClick={() => !updatingApp && setUpdateModalOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <strong style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <ArrowUpCircle size={16} color="#4ade80" /> Pembaruan Tersedia
              </strong>
              {!updatingApp && (
                <button
                  className="icon-btn"
                  onClick={() => {
                    playClickSound();
                    setUpdateModalOpen(false);
                  }}
                >
                  <X size={15} />
                </button>
              )}
            </div>
            <div className="modal-body" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              <div style={{ fontSize: 12.5 }}>
                Versi baru <strong>v{updateInfo.latestVersion}</strong> tersedia (saat ini{" "}
                <strong>v{updateInfo.currentVersion}</strong>). Pembaruan langsung mengganti berkas
                aplikasi tanpa menghapus folder <code>data/</code> maupun sesi akun Anda.
              </div>
              {updateInfo.releaseNotes && (
                <div className="update-notes-box">{updateInfo.releaseNotes}</div>
              )}
              {updateError && (
                <div style={{ color: "#f87171", fontSize: 11.5 }}>{updateError}</div>
              )}
            </div>
            <div className="modal-footer">
              <button
                className="ghost-btn"
                disabled={updatingApp}
                onClick={() => {
                  playClickSound();
                  invoke("open_external_url", { url: updateInfo.releaseUrl }).catch(() => {});
                }}
              >
                Buka GitHub
              </button>
              <button
                className="primary-btn"
                disabled={updatingApp}
                onClick={() => void handleApplyUpdate()}
              >
                {updatingApp ? "Mengunduh & Memasang..." : "Perbarui Sekarang"}
              </button>
            </div>
          </div>
        </div>
      )}

      {aboutOpen && (
        <div className="modal-backdrop" onClick={() => setAboutOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h2>Tentang Aplikasi</h2>
            </div>
            <div className="modal-body about-body">
              <div className="about-hero">
                <img src={logoImg} alt="Logo Epic Claimer" className="about-logo" />
                <div>
                  <div className="about-title">Epic Claimer v1.1.1</div>
                  <div className="about-sub">Windows Edition · Terusan Network</div>
                </div>
              </div>
              <div className="about-row">
                <User size={14} />
                <span>
                  Pengembang: <strong>Willy Asyraf</strong>
                </span>
              </div>
              <div className="about-row">
                <Mail size={14} />
                <a
                  href={`mailto:${DEV_EMAIL}`}
                  onClick={(e) => {
                    e.preventDefault();
                    playClickSound();
                    invoke("open_external_url", { url: `mailto:${DEV_EMAIL}` }).catch(() => {});
                  }}
                  title="Kirim surel ke pengembang"
                >
                  {DEV_EMAIL}
                </a>
              </div>
              <div className="about-row">
                <ExternalLink size={14} />
                <a
                  href={FACEBOOK_URL}
                  onClick={(e) => {
                    e.preventDefault();
                    playClickSound();
                    invoke("open_external_url", { url: FACEBOOK_URL }).catch(() => {});
                  }}
                  title="Buka halaman Facebook pengembang di browser bawaan perangkat"
                >
                  Halaman Facebook Pengembang
                </a>
              </div>
              <div className="about-row">
                <Github size={14} />
                <a
                  href={GITHUB_URL}
                  onClick={(e) => {
                    e.preventDefault();
                    playClickSound();
                    invoke("open_external_url", { url: GITHUB_URL }).catch(() => {});
                  }}
                  title="Buka repositori GitHub resmi Epic Claimer v1 di browser"
                >
                  Repositori GitHub Resmi
                </a>
              </div>
            </div>
            <div className="modal-footer">
              <button
                className="primary-btn"
                onClick={() => {
                  playClickSound();
                  setAboutOpen(false);
                }}
              >
                Tutup
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
