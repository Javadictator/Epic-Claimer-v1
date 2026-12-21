use std::time::Duration;
use chrono::{Local, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedGameThumb {
    pub title: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub label: String,
    pub proxy: Option<String>,
    pub login_status: String,
    pub claim_status: String,
    pub last_checked: Option<String>,
    pub owned_games: Option<Vec<OwnedGameThumb>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(default)]
pub struct AppSettings {
    pub delay_min_sec: u64,
    pub delay_max_sec: u64,
    pub schedule_notify_enabled: bool,
    pub estimate_next_schedule: String,
    pub schedule_notified_for: String,
    pub start_in_tray: bool,
    pub hide_log_panel: bool,
    pub run_in_background: bool,
    pub start_on_boot: bool,
    pub last_catalog_key: String,
    pub win_x: Option<f64>,
    pub win_y: Option<f64>,
    pub win_width: Option<f64>,
    pub win_height: Option<f64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            delay_min_sec: 3,
            delay_max_sec: 8,
            schedule_notify_enabled: false,
            estimate_next_schedule: String::new(),
            schedule_notified_for: String::new(),
            start_in_tray: true,
            hide_log_panel: false,
            run_in_background: true,
            start_on_boot: false,
            last_catalog_key: String::new(),
            win_x: None,
            win_y: None,
            win_width: None,
            win_height: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeGameItem {
    pub title: String,
    pub url: String,
    pub image_url: String,
    pub status: String,
    pub start_date: String,
    pub end_date: String,
}

static LAST_FREE_CATALOG: Mutex<Vec<FreeGameItem>> = Mutex::new(Vec::new());
static LAST_POS_SAVE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn portable_data_dir() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let data = base.join("data");
    let _ = fs::create_dir_all(data.join("webview_main"));
    let _ = fs::create_dir_all(data.join("profiles"));
    let _ = fs::create_dir_all(data.join("logs"));
    data
}

fn read_accounts() -> Vec<Account> {
    let path = portable_data_dir().join("accounts.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_accounts(accounts: &[Account]) -> Result<(), String> {
    let path = portable_data_dir().join("accounts.json");
    let json = serde_json::to_string_pretty(accounts).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn is_placeholder_label(lbl: &str) -> bool {
    let u = lbl.trim().to_uppercase();
    u.is_empty()
        || u == "AKUN EPIC"
        || u == "MENUNGGU MASUK..."
        || u == "INDONESIA"
        || u == "ENGLISH"
        || lbl.trim().ends_with('/')
        || lbl.trim().ends_with("/ ...")
}

fn is_valid_display_label(lbl: &str) -> bool {
    let t = lbl.trim();
    if t.len() < 2 || t.len() > 64 {
        return false;
    }
    let u = t.to_uppercase();
    let blocked = [
        "INDONESIA",
        "ENGLISH",
        "TOKO",
        "STORE",
        "BERITA",
        "NEWS",
        "UNDUH",
        "DOWNLOAD",
        "BANTUAN",
        "SUPPORT",
        "PERTANYAAN UMUM",
        "TENTANG EPIC",
        "ACCOUNT INFORMATION",
        "INFORMASI AKUN",
        "AKUN EPIC",
    ];
    !blocked.contains(&u.as_str())
}

fn update_account_in_file(
    account_id: &str,
    label: Option<&str>,
    login_status: Option<&str>,
    claim_status: Option<&str>,
    owned_games: Option<Vec<OwnedGameThumb>>,
) {
    let mut list = read_accounts();
    if let Some(acc) = list.iter_mut().find(|a| a.id == account_id) {
        if let Some(lbl) = label {
            let trimmed = lbl.trim();
            if is_valid_display_label(trimmed) {
                acc.label = trimmed.to_string();
            }
        }
        if let Some(ls) = login_status {
            acc.login_status = ls.to_string();
        }
        if let Some(cs) = claim_status {
            acc.claim_status = cs.to_string();
        }
        if let Some(og) = owned_games {
            acc.owned_games = Some(og);
        }
        let _ = write_accounts(&list);
    }
}

fn read_settings() -> AppSettings {
    let path = portable_data_dir().join("settings.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_settings(settings: &AppSettings) -> Result<(), String> {
    let path = portable_data_dir().join("settings.json");
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn clamp_to_monitor(app: &AppHandle, req_w: f64, req_h: f64, pos_x: Option<f64>, pos_y: Option<f64>) -> (f64, f64, f64, f64) {
    if let Ok(Some(mon)) = app.primary_monitor() {
        let scale = mon.scale_factor();
        let mon_w = mon.size().width as f64 / scale;
        let mon_h = mon.size().height as f64 / scale;
        // Sisakan margin aman agar tidak terpotong taskbar Windows
        let safe_w = req_w.min((mon_w - 24.0).max(460.0));
        let safe_h = req_h.min((mon_h - 68.0).max(500.0));
        let max_x = (mon_w - safe_w - 12.0).max(8.0);
        let max_y = (mon_h - safe_h - 56.0).max(8.0);
        let x = pos_x.unwrap_or(max_x).clamp(8.0, max_x);
        let y = pos_y.unwrap_or(28.0).clamp(8.0, max_y);
        (x, y, safe_w, safe_h)
    } else {
        (pos_x.unwrap_or(100.0), pos_y.unwrap_or(40.0), req_w, req_h)
    }
}

#[tauri::command]
fn get_accounts() -> Vec<Account> {
    read_accounts()
}

#[tauri::command]
fn reset_accounts_claim_status() -> Result<Vec<Account>, String> {
    let mut list = read_accounts();
    for acc in list.iter_mut() {
        if acc.login_status == "online" {
            acc.claim_status = "idle".to_string();
        }
    }
    write_accounts(&list)?;
    Ok(list)
}

#[tauri::command]
fn save_account(account: Account) -> Result<Vec<Account>, String> {
    let mut list = read_accounts();
    if let Some(pos) = list.iter().position(|a| a.id == account.id) {
        list[pos] = account;
    } else {
        list.push(account);
    }
    write_accounts(&list)?;
    Ok(list)
}

#[tauri::command]
fn logout_account(account_id: String) -> Result<Vec<Account>, String> {
    let mut list = read_accounts();
    if let Some(acc) = list.iter_mut().find(|a| a.id == account_id) {
        acc.login_status = "unknown".into();
        acc.claim_status = "idle".into();
        acc.owned_games = None;
    }
    write_accounts(&list)?;
    let profile_dir = portable_data_dir().join("profiles").join(&account_id);
    if profile_dir.exists() {
        let _ = fs::remove_dir_all(profile_dir);
    }
    Ok(list)
}

#[tauri::command]
fn delete_account(account_id: String) -> Result<Vec<Account>, String> {
    let mut list = read_accounts();
    list.retain(|a| a.id != account_id);
    write_accounts(&list)?;
    let profile_dir = portable_data_dir().join("profiles").join(&account_id);
    if profile_dir.exists() {
        let _ = fs::remove_dir_all(profile_dir);
    }
    Ok(list)
}

#[tauri::command]
fn get_settings() -> AppSettings {
    read_settings()
}

#[cfg(target_os = "windows")]
fn sync_windows_alarm_task(settings: &AppSettings) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let exe_path = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    if settings.schedule_notify_enabled && !settings.estimate_next_schedule.is_empty() && !exe_path.is_empty() {
        let clean_dt = settings.estimate_next_schedule.replace("'", "");
        let clean_exe = exe_path.replace("'", "''");
        let ps_alarm = format!(
            "$dt = [DateTime]::ParseExact('{dt}', 'yyyy-MM-ddTHH:mm', $null); \
             if ($dt -gt (Get-Date)) {{ \
               $t = New-ScheduledTaskTrigger -Once -At $dt; \
               $s = New-ScheduledTaskSettingsSet -WakeToRun -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries; \
               $a = New-ScheduledTaskAction -Execute '{exe}'; \
               Register-ScheduledTask -TaskName 'EpicClaimerAlarm' -Trigger $t -Action $a -Settings $s -Force | Out-Null \
             }}",
            dt = clean_dt,
            exe = clean_exe
        );
        let _ = std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_alarm])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    } else {
        let _ = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "if (Get-ScheduledTask -TaskName 'EpicClaimerAlarm' -ErrorAction SilentlyContinue) { Unregister-ScheduledTask -TaskName 'EpicClaimerAlarm' -Confirm:$false -ErrorAction SilentlyContinue }",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
}

#[cfg(not(target_os = "windows"))]
fn sync_windows_alarm_task(_settings: &AppSettings) {}

#[cfg(target_os = "windows")]
fn play_windows_alarm_sound() {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let _ = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "if (Test-Path 'C:\\Windows\\Media\\Alarm01.wav') { (New-Object Media.SoundPlayer 'C:\\Windows\\Media\\Alarm01.wav').PlaySync() } else { [System.Media.SystemSounds]::Exclamation.Play() }",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn();
}

#[cfg(not(target_os = "windows"))]
fn play_windows_alarm_sound() {}

#[cfg(target_os = "windows")]
fn sync_windows_startup(enabled: bool) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let reg_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let cmd_val = format!(r#""{}" --minimized"#, exe.to_string_lossy());
            let _ = std::process::Command::new("reg")
                .args(["add", reg_key, "/v", "EpicClaimer", "/t", "REG_SZ", "/d", &cmd_val, "/f"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    } else {
        let exists = std::process::Command::new("reg")
            .args(["query", reg_key, "/v", "EpicClaimer"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if exists {
            let _ = std::process::Command::new("reg")
                .args(["delete", reg_key, "/v", "EpicClaimer", "/f"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn sync_windows_startup(_enabled: bool) {}

#[tauri::command]
fn save_ui_settings(settings: AppSettings) -> Result<(), String> {
    let mut current = read_settings();
    current.hide_log_panel = settings.hide_log_panel;
    write_settings(&current)
}

#[tauri::command]
fn save_settings(settings: AppSettings) -> Result<(), String> {
    let mut merged = settings;
    let prev = read_settings();
    if merged.win_x.is_none() { merged.win_x = prev.win_x; }
    if merged.win_y.is_none() { merged.win_y = prev.win_y; }
    if merged.win_width.is_none() { merged.win_width = prev.win_width; }
    if merged.win_height.is_none() { merged.win_height = prev.win_height; }
    write_settings(&merged)?;
    sync_windows_alarm_task(&merged);
    sync_windows_startup(merged.start_on_boot);
    Ok(())
}

#[tauri::command]
fn adjust_window_size(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let cfg = read_settings();
        let (x, y, safe_w, safe_h) = clamp_to_monitor(&app, width, height, cfg.win_x, cfg.win_y);
        let _ = win.set_size(tauri::LogicalSize::new(safe_w, safe_h));
        let _ = win.set_position(tauri::LogicalPosition::new(x, y));
    }
    Ok(())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://") || trimmed.starts_with("mailto:")) {
        return Err("URL tidak valid".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = trimmed;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn pick_backup_file(save_mode: bool) -> Result<PathBuf, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let ps_script = if save_mode {
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.SaveFileDialog; \
         $d.Filter = 'Epic Profile Backup (*.epbak)|*.epbak'; \
         $d.FileName = 'epic-claimer-profil.epbak'; \
         if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }"
    } else {
        "Add-Type -AssemblyName System.Windows.Forms; \
         $d = New-Object System.Windows.Forms.OpenFileDialog; \
         $d.Filter = 'Epic Profile Backup (*.epbak;*.zip)|*.epbak;*.zip'; \
         if ($d.ShowDialog() -eq 'OK') { Write-Output $d.FileName }"
    };
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", ps_script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let path_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path_str.is_empty() {
        Err("Dibatalkan oleh pengguna.".to_string())
    } else {
        Ok(PathBuf::from(path_str))
    }
}

#[cfg(not(target_os = "windows"))]
fn pick_backup_file(_save_mode: bool) -> Result<PathBuf, String> {
    Err("Hanya didukung di Windows.".to_string())
}

fn is_cache_or_heavy_dir(name: &str) -> bool {
    matches!(
        name,
        "Cache"
            | "Code Cache"
            | "GPUCache"
            | "DawnCache"
            | "DawnGraphiteCache"
            | "DawnWebGPUCache"
            | "GrShaderCache"
            | "ShaderCache"
            | "Service Worker"
            | "blob_storage"
            | "Crashpad"
            | "BrowserMetrics"
            | "AutofillStrikeDatabase"
            | "OptimizationGuidePredictionModels"
            | "Safe Browsing"
            | "VideoDecodeStats"
            | "WebStorage"
            | "IndexedDB"
            | "Extension Rules"
            | "Extensions"
    )
}

fn add_dir_to_zip<W: std::io::Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    src_dir: &std::path::Path,
    prefix: &str,
) -> Result<(), String> {
    use std::io::Write;
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    if !src_dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(src_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if is_cache_or_heavy_dir(&name) || name.starts_with("LOG") || name.ends_with(".tmp") {
            continue;
        }
        let rel = if prefix.is_empty() { name.clone() } else { format!("{}/{}", prefix, name) };
        if path.is_dir() {
            add_dir_to_zip(zip, &path, &rel)?;
        } else if path.is_file() {
            if let Ok(meta) = fs::metadata(&path) {
                if meta.len() > 2 * 1024 * 1024 {
                    continue;
                }
            }
            if let Ok(bytes) = fs::read(&path) {
                let _ = zip.start_file(&rel, options);
                let _ = zip.write_all(&bytes);
            }
        }
    }
    Ok(())
}

#[tauri::command]
fn export_account_backup() -> Result<String, String> {
    use std::io::Write;
    let target_file = pick_backup_file(true)?;
    let data_dir = portable_data_dir();
    let file = fs::File::create(&target_file).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for cfg_name in ["accounts.json", "settings.json"] {
        let cfg_file = data_dir.join(cfg_name);
        if cfg_file.exists() {
            let bytes = fs::read(&cfg_file).map_err(|e| e.to_string())?;
            zip.start_file(cfg_name, options).map_err(|e| e.to_string())?;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
    }
    add_dir_to_zip(&mut zip, &data_dir.join("profiles"), "profiles")?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(format!("Cadangan profil berhasil disimpan ke {}.", target_file.display()))
}

#[tauri::command]
fn import_account_backup() -> Result<String, String> {
    let src_file = pick_backup_file(false)?;
    let file = fs::File::open(&src_file).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Format file tidak valid: {}", e))?;
    let data_dir = portable_data_dir();

    let mut count = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let rel_str = rel_path.to_string_lossy();
        if !(rel_str == "accounts.json" || rel_str == "settings.json" || rel_str.starts_with("profiles")) {
            continue;
        }
        let out_path = data_dir.join(&rel_path);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let mut out = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    Ok(format!("Profil akun berhasil diimpor ({} berkas dipulihkan).", count))
}

#[tauri::command]
async fn open_account_login_window(app: AppHandle, account_id: String) -> Result<(), String> {
    let profile_dir = portable_data_dir().join("profiles").join(&account_id);
    fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

    let win_label = format!("login_{}_{}", account_id, chrono::Utc::now().timestamp_millis());
    let url = WebviewUrl::External(
        "https://www.epicgames.com/id/login"
            .parse::<tauri::Url>()
            .map_err(|e| e.to_string())?,
    );

    let login_probe_js = r#"
      let readyTicks = 0;
      const blocked = ['INDONESIA', 'ENGLISH', 'TOKO', 'STORE', 'BERITA', 'NEWS', 'UNDUH', 'DOWNLOAD', 'BANTUAN', 'SUPPORT', 'PERTANYAAN UMUM', 'TENTANG EPIC'];
      setInterval(() => {
        const href = window.location.href || '';
        const text = (document.body && document.body.innerText) || '';
        const onAccountPage = href.includes('/account/') || text.includes('Account information') || text.includes('Informasi Akun');
        if (onAccountPage && !href.includes('/id/')) {
          let displayName = '';
          const dnInput = document.querySelector('input[name="displayName"], input[id*="displayName"]');
          if (dnInput && dnInput.value && !dnInput.value.includes('*') && !blocked.includes(dnInput.value.trim().toUpperCase())) {
            displayName = dnInput.value.trim();
          } else {
            const navBtn = document.querySelector('[data-testid="user-menu"], a[href*="/account/personal"]');
            const navText = navBtn ? (navBtn.innerText || '').trim() : '';
            if (navText && navText.length >= 2 && navText.length <= 32 && !navText.includes('\n') && !blocked.includes(navText.toUpperCase())) {
              displayName = navText;
            }
          }
          let userIdent = '';
          const emailInput = document.querySelector('input[name="email"], input[type="email"]');
          if (emailInput && emailInput.value) {
            userIdent = emailInput.value.trim();
          } else {
            const emailMatch = text.match(/[a-zA-Z0-9._*+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/);
            if (emailMatch) userIdent = emailMatch[0];
          }
          readyTicks++;
          if (displayName || (userIdent && readyTicks >= 3) || readyTicks >= 6) {
            let formatted = displayName || userIdent || '';
            if (userIdent && displayName && userIdent.toLowerCase() !== displayName.toLowerCase()) {
              formatted = userIdent + ' / ' + displayName;
            }
            const q = encodeURIComponent(formatted);
            window.location.replace('https://epic-claimer.local/login-ok?username=' + q);
          }
        }
      }, 900);
    "#;

    let acc_id_clone = account_id.clone();
    let app_clone = app.clone();
    let win_label_clone = win_label.clone();

    let mut builder = WebviewWindowBuilder::new(&app, win_label, url)
        .title("Masuk Akun Epic Games")
        .inner_size(480.0, 680.0)
        .data_directory(profile_dir)
        .initialization_script(login_probe_js);

    if let Some(acc) = read_accounts().into_iter().find(|a| a.id == account_id) {
        if let Some(proxy_str) = acc.proxy {
            if let Ok(p_url) = proxy_str.parse::<tauri::Url>() {
                builder = builder.proxy_url(p_url);
            }
        }
    }

    builder
        .on_navigation(move |nav_url| {
            let s = nav_url.as_str();
            if s.starts_with("https://epic-claimer.local/login-ok") {
                let raw_name = nav_url
                    .query_pairs()
                    .find(|(k, _)| k == "username")
                    .map(|(_, v)| v.trim().to_string())
                    .unwrap_or_default();
                let final_lbl = if is_valid_display_label(&raw_name) {
                    Some(raw_name.as_str())
                } else {
                    None
                };

                update_account_in_file(&acc_id_clone, final_lbl, Some("online"), Some("idle"), None);
                let _ = app_clone.emit(
                    "account-status",
                    serde_json::json!({
                        "accountId": acc_id_clone,
                        "label": final_lbl,
                        "loginStatus": "online",
                        "claimStatus": "idle"
                    }),
                );
                let _ = app_clone.emit(
                    "claimer-log",
                    serde_json::json!({
                        "level": "success",
                        "message": format!("[{}] Berhasil masuk.", final_lbl.unwrap_or("Akun Epic"))
                    }),
                );
                if let Some(w) = app_clone.get_webview_window(&win_label_clone) {
                    let _ = w.destroy();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
async fn fetch_weekly_free_games() -> Result<Vec<FreeGameItem>, String> {
    let endpoint = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US&country=ID&allowCountries=ID";
    let resp: serde_json::Value = reqwest::get(endpoint)
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let mut items = Vec::new();
    if let Some(elements) = resp["data"]["Catalog"]["searchStore"]["elements"].as_array() {
        for el in elements {
            let title = el["title"].as_str().unwrap_or("Game Gratis").to_string();
            let raw_slug = el["offerMappings"]
                .as_array()
                .and_then(|m| m.first())
                .and_then(|m| m["pageSlug"].as_str())
                .or_else(|| {
                    el["catalogNs"]["mappings"]
                        .as_array()
                        .and_then(|m| m.first())
                        .and_then(|m| m["pageSlug"].as_str())
                })
                .or_else(|| el["productSlug"].as_str())
                .or_else(|| el["urlSlug"].as_str())
                .unwrap_or("");
            let slug = raw_slug.trim_end_matches("/home");
            if slug.is_empty() {
                continue;
            }

            let image_url = el["keyImages"]
                .as_array()
                .and_then(|imgs| {
                    imgs.iter()
                        .find(|i| i["type"].as_str() == Some("OfferImageWide"))
                        .or_else(|| imgs.iter().find(|i| i["type"].as_str() == Some("Thumbnail")))
                        .or_else(|| imgs.first())
                })
                .and_then(|i| i["url"].as_str())
                .unwrap_or("")
                .to_string();

            let discount = el["price"]["totalPrice"]["discountPrice"].as_i64().unwrap_or(-1);
            let orig = el["price"]["totalPrice"]["originalPrice"].as_i64().unwrap_or(0);
            let promo_now = &el["promotions"]["promotionalOffers"][0]["promotionalOffers"][0];
            let promo_next = &el["promotions"]["upcomingPromotionalOffers"][0]["promotionalOffers"][0];

            if discount == 0 && (orig > 0 || promo_now["endDate"].is_string()) {
                items.push(FreeGameItem {
                    title,
                    url: format!("https://store.epicgames.com/en-US/p/{}", slug),
                    image_url,
                    status: "free".into(),
                    start_date: promo_now["startDate"].as_str().unwrap_or("-").into(),
                    end_date: promo_now["endDate"].as_str().unwrap_or("-").into(),
                });
            } else if promo_next["startDate"].is_string() {
                items.push(FreeGameItem {
                    title,
                    url: format!("https://store.epicgames.com/en-US/p/{}", slug),
                    image_url,
                    status: "upcoming".into(),
                    start_date: promo_next["startDate"].as_str().unwrap_or("-").into(),
                    end_date: promo_next["endDate"].as_str().unwrap_or("-").into(),
                });
            }
        }
    }
    if let Ok(mut cache) = LAST_FREE_CATALOG.lock() {
        *cache = items.clone();
    }
    Ok(items)
}

#[tauri::command]
async fn verify_account_session(app: AppHandle, account_id: String) -> Result<(), String> {
    let profile_dir = portable_data_dir().join("profiles").join(&account_id);
    fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

    let acc_opt = read_accounts().into_iter().find(|a| a.id == account_id);
    let acc_label = acc_opt
        .as_ref()
        .map(|a| a.label.clone())
        .unwrap_or_else(|| account_id.clone());

    let win_label = format!("verify_{}_{}", account_id, chrono::Utc::now().timestamp_millis());
    let parsed_url = "https://www.epicgames.com/account/personal"
        .parse::<tauri::Url>()
        .map_err(|e| e.to_string())?;

    let verify_js = r#"
      let done = false;
      let ticks = 0;
      const blocked = ['INDONESIA', 'ENGLISH', 'TOKO', 'STORE', 'BERITA', 'NEWS', 'UNDUH', 'DOWNLOAD', 'BANTUAN', 'SUPPORT', 'PERTANYAAN UMUM', 'TENTANG EPIC'];
      setInterval(() => {
        if (done) return;
        ticks++;
        const href = window.location.href || '';
        const text = (document.body && document.body.innerText) || '';
        const lower = text.toLowerCase();

        if (href.includes('/id/login')) {
          const hasPinOr2fa = !!document.querySelector('input[name="pin"], input[autocomplete="one-time-code"]') ||
            lower.includes('two-factor') || lower.includes('verification code') || lower.includes('kode verifikasi');
          if (hasPinOr2fa) {
            done = true;
            window.location.replace('https://epic-claimer.local/verify?state=action_required');
            return;
          }
          const hasLogin = !!document.querySelector('input[type="email"], input[type="password"]');
          if (hasLogin && ticks >= 2) {
            done = true;
            window.location.replace('https://epic-claimer.local/verify?state=expired');
          }
          return;
        }

        if (href.includes('/account/')) {
          let displayName = '';
          const dnInput = document.querySelector('input[name="displayName"], input[id*="displayName"]');
          if (dnInput && dnInput.value && !dnInput.value.includes('*') && !blocked.includes(dnInput.value.trim().toUpperCase())) {
            displayName = dnInput.value.trim();
          } else {
            const navBtn = document.querySelector('[data-testid="user-menu"], a[href*="/account/personal"]');
            const navText = navBtn ? (navBtn.innerText || '').trim() : '';
            if (navText && navText.length >= 2 && navText.length <= 32 && !navText.includes('\n') && !blocked.includes(navText.toUpperCase())) {
              displayName = navText;
            }
          }
          let userIdent = '';
          const emailInput = document.querySelector('input[name="email"], input[type="email"]');
          if (emailInput && emailInput.value) {
            userIdent = emailInput.value.trim();
          } else {
            const emailMatch = text.match(/[a-zA-Z0-9._*+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/);
            if (emailMatch) userIdent = emailMatch[0];
          }
          if (displayName || userIdent || ticks >= 4) {
            let formatted = displayName || userIdent || '';
            if (userIdent && displayName && userIdent.toLowerCase() !== displayName.toLowerCase()) {
              formatted = userIdent + ' / ' + displayName;
            }
            done = true;
            window.location.replace('https://epic-claimer.local/verify?state=online&name=' + encodeURIComponent(formatted));
          }
        }
      }, 900);
    "#;

    let finished_flag = Arc::new(AtomicBool::new(false));
    let flag_nav = finished_flag.clone();
    let flag_to = finished_flag.clone();
    let acc_id_nav = account_id.clone();
    let acc_label_nav = acc_label.clone();
    let app_nav = app.clone();
    let win_label_nav = win_label.clone();

    let mut builder = WebviewWindowBuilder::new(&app, win_label.clone(), WebviewUrl::External(parsed_url))
        .title(format!("Verifikasi Sesi - {}", acc_label))
        .inner_size(640.0, 520.0)
        .visible(false)
        .data_directory(profile_dir)
        .initialization_script(verify_js);

    if let Some(acc) = acc_opt {
        if let Some(proxy_str) = acc.proxy {
            if let Ok(p_url) = proxy_str.parse::<tauri::Url>() {
                builder = builder.proxy_url(p_url);
            }
        }
    }

    builder
        .on_navigation(move |nav_url| {
            let s = nav_url.as_str();
            if s.starts_with("https://epic-claimer.local/verify") {
                if flag_nav.swap(true, Ordering::SeqCst) {
                    return false;
                }
                let state = nav_url
                    .query_pairs()
                    .find(|(k, _)| k == "state")
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_else(|| "action_required".to_string());
                let name = nav_url
                    .query_pairs()
                    .find(|(k, _)| k == "name")
                    .map(|(_, v)| v.trim().to_string())
                    .filter(|v| is_valid_display_label(v));

                let (login_st, claim_st) = match state.as_str() {
                    "online" => (Some("online"), None),
                    "expired" => (Some("expired"), Some("action_required")),
                    _ => (Some("online"), Some("action_required")),
                };

                let update_lbl = if is_placeholder_label(&acc_label_nav) {
                    name.as_deref()
                } else {
                    None
                };

                update_account_in_file(&acc_id_nav, update_lbl, login_st, claim_st, None);
                let _ = app_nav.emit(
                    "account-status",
                    serde_json::json!({
                        "accountId": acc_id_nav,
                        "label": update_lbl,
                        "loginStatus": login_st,
                        "claimStatus": claim_st
                    }),
                );
                let _ = app_nav.emit("verify-finished", serde_json::json!({ "accountId": acc_id_nav }));
                if let Some(w) = app_nav.get_webview_window(&win_label_nav) {
                    let _ = w.destroy();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    let app_to = app.clone();
    let acc_id_to = account_id;
    let win_label_to = win_label;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(14)).await;
        if !flag_to.swap(true, Ordering::SeqCst) {
            update_account_in_file(&acc_id_to, None, None, Some("action_required"), None);
            let _ = app_to.emit(
                "account-status",
                serde_json::json!({
                    "accountId": acc_id_to,
                    "claimStatus": "action_required"
                }),
            );
            let _ = app_to.emit("verify-finished", serde_json::json!({ "accountId": acc_id_to }));
            if let Some(w) = app_to.get_webview_window(&win_label_to) {
                let _ = w.destroy();
            }
        }
    });

    Ok(())
}

#[tauri::command]
async fn sync_account_purchases(app: AppHandle, account_id: String) -> Result<(), String> {
    let profile_dir = portable_data_dir().join("profiles").join(&account_id);
    fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

    let acc_opt = read_accounts().into_iter().find(|a| a.id == account_id);
    let acc_label = acc_opt
        .as_ref()
        .map(|a| a.label.clone())
        .unwrap_or_else(|| account_id.clone());

    let win_label = format!("tx_{}_{}", account_id, chrono::Utc::now().timestamp_millis());
    let parsed_url = "https://accounts.epicgames.com/account/transactions/purchases?productName=epicgames"
        .parse::<tauri::Url>()
        .map_err(|e| e.to_string())?;

    let tx_script = r#"
      let done = false;
      const blocked = ['INDONESIA', 'ENGLISH', 'TOKO', 'STORE', 'BERITA', 'NEWS', 'UNDUH', 'DOWNLOAD', 'BANTUAN', 'SUPPORT', 'PERTANYAAN UMUM', 'TENTANG EPIC'];
      setInterval(() => {
        if (done) return;
        const href = window.location.href || '';
        if (href.includes('/id/login')) {
          const hasInput = !!document.querySelector('input[type="email"], input[type="password"]');
          if (hasInput) {
            done = true;
            window.location.replace('https://epic-claimer.local/tx-expired');
          }
          return;
        }
        const text = (document.body && document.body.innerText) || '';
        const rows = Array.from(document.querySelectorAll('table tbody tr, [class*="transaction"], [data-testid*="transaction"]'));
        if (rows.length > 0 || text.includes('ID Pesanan') || text.includes('Order ID') || text.includes('Dibeli') || text.includes('Purchased')) {
          const titles = [];
          const lines = text.split('\n').map(s => s.trim()).filter(Boolean);
          for (let i = 0; i < lines.length; i++) {
            if (lines[i] === 'Dibeli' || lines[i] === 'Purchased') {
              if (lines[i + 1] && !titles.includes(lines[i + 1])) {
                titles.push(lines[i + 1]);
              }
            }
          }
          if (titles.length > 0 || text.includes('ID Pesanan') || text.includes('Order ID')) {
            done = true;
            let navName = '';
            const btns = Array.from(document.querySelectorAll('[data-testid="user-menu"], header a[href*="/account/"], header button[data-testid*="user"]'));
            const userEl = btns.find(el => {
              const t = (el.innerText || '').trim();
              return t.length >= 2 && t.length <= 32 && !t.includes('\n') && !blocked.includes(t.toUpperCase());
            });
            if (userEl) navName = (userEl.innerText || '').trim();
            window.location.replace('https://epic-claimer.local/tx-ok?titles=' + encodeURIComponent(JSON.stringify(titles.slice(0, 12))) + '&name=' + encodeURIComponent(navName));
          }
        }
      }, 1200);
    "#;

    let finished_flag = Arc::new(AtomicBool::new(false));
    let flag_nav = finished_flag.clone();
    let flag_to = finished_flag.clone();
    let acc_id_nav = account_id.clone();
    let acc_label_nav = acc_label.clone();
    let app_nav = app.clone();
    let win_label_nav = win_label.clone();

    let mut builder = WebviewWindowBuilder::new(&app, win_label.clone(), WebviewUrl::External(parsed_url))
        .title(format!("Riwayat Pembelian - {}", acc_label))
        .inner_size(960.0, 680.0)
        .visible(!read_settings().run_in_background)
        .data_directory(profile_dir)
        .initialization_script(tx_script);

    if let Some(acc) = acc_opt {
        if let Some(proxy_str) = acc.proxy {
            if let Ok(p_url) = proxy_str.parse::<tauri::Url>() {
                builder = builder.proxy_url(p_url);
            }
        }
    }

    builder
        .on_navigation(move |nav_url| {
            let s = nav_url.as_str();
            if s.starts_with("https://epic-claimer.local/tx-ok") {
                if flag_nav.swap(true, Ordering::SeqCst) {
                    return false;
                }
                let raw_titles = nav_url
                    .query_pairs()
                    .find(|(k, _)| k == "titles")
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_else(|| "[]".to_string());
                let nav_name = nav_url
                    .query_pairs()
                    .find(|(k, _)| k == "name")
                    .map(|(_, v)| v.trim().to_string())
                    .filter(|v| is_valid_display_label(v));

                let update_lbl = if is_placeholder_label(&acc_label_nav) {
                    nav_name.as_deref()
                } else {
                    None
                };

                let titles: Vec<String> = serde_json::from_str(&raw_titles).unwrap_or_default();
                let catalog_snapshot = LAST_FREE_CATALOG.lock().map(|c| c.clone()).unwrap_or_default();
                let existing_imgs: std::collections::HashMap<String, String> = read_accounts()
                    .into_iter()
                    .find(|a| a.id == acc_id_nav)
                    .and_then(|a| a.owned_games)
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|og| og.image_url.map(|img| (og.title.to_lowercase(), img)))
                    .collect();

                let owned: Vec<OwnedGameThumb> = titles
                    .into_iter()
                    .map(|t| {
                        let t_low = t.to_lowercase();
                        let img = catalog_snapshot
                            .iter()
                            .find(|fg| {
                                let fg_low = fg.title.to_lowercase();
                                t_low.contains(&fg_low) || fg_low.contains(&t_low)
                            })
                            .map(|fg| fg.image_url.clone())
                            .or_else(|| existing_imgs.get(&t_low).cloned());
                        OwnedGameThumb { title: t, image_url: img }
                    })
                    .collect();

                update_account_in_file(&acc_id_nav, update_lbl, Some("online"), None, Some(owned.clone()));
                let _ = app_nav.emit(
                    "account-status",
                    serde_json::json!({
                        "accountId": acc_id_nav,
                        "label": update_lbl,
                        "loginStatus": "online",
                        "ownedGames": owned
                    }),
                );
                let _ = app_nav.emit(
                    "claimer-log",
                    serde_json::json!({
                        "level": "success",
                        "message": format!("[{}] {} riwayat kepemilikan disinkronkan.", update_lbl.unwrap_or(&acc_label_nav), owned.len())
                    }),
                );
                if let Some(w) = app_nav.get_webview_window(&win_label_nav) {
                    let _ = w.destroy();
                }
                return false;
            }
            if s.starts_with("https://epic-claimer.local/tx-expired") {
                if flag_nav.swap(true, Ordering::SeqCst) {
                    return false;
                }
                update_account_in_file(&acc_id_nav, None, Some("expired"), None, None);
                let _ = app_nav.emit(
                    "account-status",
                    serde_json::json!({ "accountId": acc_id_nav, "loginStatus": "expired" }),
                );
                let _ = app_nav.emit(
                    "claimer-log",
                    serde_json::json!({
                        "level": "warn",
                        "message": format!("[{}] Sesi kedaluwarsa saat memeriksa kepemilikan.", acc_label_nav)
                    }),
                );
                if let Some(w) = app_nav.get_webview_window(&win_label_nav) {
                    let _ = w.destroy();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    let app_to = app.clone();
    let acc_label_to = acc_label;
    let win_label_to = win_label;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(35)).await;
        if !flag_to.swap(true, Ordering::SeqCst) {
            let _ = app_to.emit(
                "claimer-log",
                serde_json::json!({
                    "level": "warn",
                    "message": format!("[{}] Waktu sinkronisasi kepemilikan habis.", acc_label_to)
                }),
            );
            if let Some(w) = app_to.get_webview_window(&win_label_to) {
                let _ = w.destroy();
            }
        }
    });

    Ok(())
}

#[tauri::command]
async fn check_and_claim_account(
    app: AppHandle,
    account_id: String,
    game_url: String,
    force_visible: Option<bool>,
    check_only: Option<bool>,
) -> Result<(), String> {
    let profile_dir = portable_data_dir().join("profiles").join(&account_id);
    fs::create_dir_all(&profile_dir).map_err(|e| e.to_string())?;

    let acc_opt = read_accounts().into_iter().find(|a| a.id == account_id);
    let acc_label = acc_opt
        .as_ref()
        .map(|a| a.label.clone())
        .unwrap_or_else(|| account_id.clone());

    let is_check_only = check_only.unwrap_or(false);

    update_account_in_file(&account_id, None, None, Some("checking"), None);
    let _ = app.emit(
        "account-status",
        serde_json::json!({
            "accountId": account_id,
            "claimStatus": "checking"
        }),
    );
    let _ = app.emit(
        "claimer-log",
        serde_json::json!({
            "level": "info",
            "message": format!(
                "[{}] {}...",
                acc_label,
                if is_check_only { "Memeriksa status game" } else { "Memproses klaim game" }
            )
        }),
    );

    let win_label = format!("claim_{}_{}", account_id, chrono::Utc::now().timestamp_millis());
    let parsed_url = game_url
        .parse::<tauri::Url>()
        .map_err(|e| e.to_string())?;

    let check_only_js_flag = if is_check_only { "true" } else { "false" };
    let claim_script = format!(
        r#"
      const CHECK_ONLY = {check_only};
      let done = false;
      let loginFormTicks = 0;
      let clickedGet = false;
      let clickedWelcome = false;

      const realClick = (el) => {{
        if (!el) return;
        el.dispatchEvent(new MouseEvent('mousedown', {{ bubbles: true, cancelable: true }}));
        el.dispatchEvent(new MouseEvent('mouseup', {{ bubbles: true, cancelable: true }}));
        el.click();
      }};

      const finish = (state) => {{
        if (done) return;
        done = true;
        if (window === window.top) {{
          window.location.replace('https://epic-claimer.local/result?state=' + state);
        }} else if (window.top) {{
          window.top.postMessage({{ epicClaimerState: state }}, '*');
        }}
      }};

      if (window === window.top) {{
        window.addEventListener('message', (e) => {{
          if (e.data && e.data.epicClaimerState) {{
            finish(e.data.epicClaimerState);
          }}
        }});
      }}

      setInterval(() => {{
        if (done) return;
        const href = window.location.href || '';
        const text = (document.body && document.body.innerText) || '';
        const lower = text.toLowerCase();

        if (href.includes('/id/login')) {{
          if (!clickedWelcome && (lower.includes('welcome back') || lower.includes('selamat datang kembali'))) {{
            const candidates = Array.from(document.querySelectorAll('button, [role="button"]'));
            const accBtn = candidates.find(el => {{
              const t = (el.innerText || '').trim().toLowerCase();
              return t.includes('@') && !t.includes('use another') && !t.includes('gunakan akun lain');
            }});
            if (accBtn) {{
              clickedWelcome = true;
              realClick(accBtn);
              return;
            }}
          }}
          const hasLoginInput = !!document.querySelector('input[type="email"], input[name="email"], input[type="password"]');
          if (hasLoginInput) {{
            loginFormTicks++;
            if (loginFormTicks >= 4) {{
              finish('expired');
            }}
          }}
          return;
        }}
        loginFormTicks = 0;

        const hasPinChallenge =
          !!document.querySelector('input[name="pin"], input[autocomplete="one-time-code"]') ||
          lower.includes('enter your pin') ||
          lower.includes('masukkan pin') ||
          lower.includes('parental controls pin');
        if (hasPinChallenge) {{
          finish('pin_required');
          return;
        }}

        if (lower.includes('thank you for buying') || lower.includes('terima kasih telah membeli') || lower.includes('a receipt has been emailed')) {{
          finish('claimed');
          return;
        }}

        const ctaEl = document.querySelector('button[data-testid="purchase-cta-button"]');
        const ctaText = (ctaEl && ctaEl.innerText ? ctaEl.innerText : '').trim().toLowerCase();
        const isOwned =
          ctaText.includes('in library') ||
          ctaText.includes('di perpustakaan') ||
          ctaText.includes('dalam koleksi') ||
          ctaText.includes('dimiliki') ||
          lower.includes('in library') ||
          lower.includes('di perpustakaan') ||
          lower.includes('dalam koleksi') ||
          lower.includes('sudah dimiliki');

        if (isOwned) {{
          finish(clickedGet ? 'claimed' : 'already_claimed');
          return;
        }}

        const clickables = Array.from(document.querySelectorAll('button, [role="button"]'));

        const continueBtn = clickables.find(b => {{
          const t = (b.innerText || '').trim().toLowerCase();
          return (t === 'continue' || t === 'lanjutkan') && !b.disabled;
        }});
        if (continueBtn && (lower.includes('age') || lower.includes('usia') || lower.includes('date of birth') || lower.includes('mature'))) {{
          const selects = Array.from(document.querySelectorAll('select'));
          selects.forEach(s => {{
            const opt = Array.from(s.options).find(o => o.value === '1995' || o.text === '1995' || o.value === '01' || o.value === '1');
            if (opt) {{
              s.value = opt.value;
              s.dispatchEvent(new Event('change', {{ bubbles: true }}));
            }}
          }});
          realClick(continueBtn);
          return;
        }}

        const getBtn = ctaEl || clickables.find(b => {{
          const t = (b.innerText || '').trim().toUpperCase();
          return (t === 'GET' || t === 'DAPATKAN') && !b.disabled;
        }});

        if (CHECK_ONLY && getBtn && !getBtn.disabled) {{
          const t = (getBtn.innerText || '').trim().toLowerCase();
          if (t.includes('get') || t.includes('dapatkan')) {{
            finish('unclaimed');
            return;
          }}
        }}

        const acceptBtn = clickables.find(b => {{
          const t = (b.innerText || '').trim().toLowerCase();
          return (t === 'accept' || t === 'setuju') && !b.disabled;
        }});
        if (acceptBtn) {{
          document.querySelectorAll('div').forEach(d => {{
            if (d.scrollHeight > d.clientHeight + 50) d.scrollTop = d.scrollHeight;
          }});
          clickedGet = true;
          realClick(acceptBtn);
          return;
        }}

        const checkoutBtn = clickables.find(b => {{
          const t = (b.innerText || '').trim().toLowerCase();
          return (
            t === 'add to library' ||
            t === 'place order' ||
            t === 'tambahkan ke perpustakaan' ||
            t === 'buat pesanan'
          ) && !b.disabled;
        }});
        if (checkoutBtn) {{
          clickedGet = true;
          realClick(checkoutBtn);
          return;
        }}

        if (getBtn && !getBtn.disabled) {{
          const t = (getBtn.innerText || '').trim().toLowerCase();
          if (t.includes('get') || t.includes('dapatkan')) {{
            clickedGet = true;
            realClick(getBtn);
          }}
        }}
      }}, 1400);
    "#,
        check_only = check_only_js_flag
    );

    let finished_flag = Arc::new(AtomicBool::new(false));
    let flag_nav = finished_flag.clone();
    let flag_close = finished_flag.clone();
    let acc_id_nav = account_id.clone();
    let acc_id_close = account_id.clone();
    let acc_label_nav = acc_label.clone();
    let app_nav = app.clone();
    let app_close = app.clone();
    let win_label_nav = win_label.clone();

    let mut builder = WebviewWindowBuilder::new(&app, win_label.clone(), WebviewUrl::External(parsed_url))
        .title(format!("Pemeriksa Klaim - {}", acc_label))
        .inner_size(1024.0, 720.0)
        .visible(force_visible.unwrap_or(false) || !read_settings().run_in_background)
        .data_directory(profile_dir)
        .initialization_script(&claim_script);

    if let Some(acc) = acc_opt {
        if let Some(proxy_str) = acc.proxy {
            if let Ok(p_url) = proxy_str.parse::<tauri::Url>() {
                builder = builder.proxy_url(p_url);
            }
        }
    }

    let win = builder
        .on_navigation(move |nav_url| {
            let s = nav_url.as_str();
            if s.starts_with("https://epic-claimer.local/result") {
                if flag_nav.swap(true, Ordering::SeqCst) {
                    return false;
                }
                let state = nav_url
                    .query_pairs()
                    .find(|(k, _)| k == "state")
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_else(|| "error".to_string());

                let (login_st, claim_st, level, msg) = match state.as_str() {
                    "unclaimed" => (
                        Some("online"),
                        "unclaimed",
                        "info",
                        format!("[{}] Game belum diklaim — siap diklaim.", acc_label_nav),
                    ),
                    "already_claimed" => (
                        Some("online"),
                        "already_claimed",
                        "info",
                        format!("[{}] Sudah diklaim sebelumnya.", acc_label_nav),
                    ),
                    "claimed" => (
                        Some("online"),
                        "claimed",
                        "success",
                        format!("[{}] Berhasil diklaim.", acc_label_nav),
                    ),
                    "expired" => (
                        Some("expired"),
                        "action_required",
                        "warn",
                        format!("[{}] Sesi kedaluwarsa.", acc_label_nav),
                    ),
                    "pin_required" => (
                        Some("online"),
                        "action_required",
                        "warn",
                        format!("[{}] Memerlukan verifikasi PIN/keamanan manual.", acc_label_nav),
                    ),
                    _ => (
                        None,
                        "error",
                        "error",
                        format!("[{}] Gagal memproses klaim.", acc_label_nav),
                    ),
                };

                update_account_in_file(&acc_id_nav, None, login_st, Some(claim_st), None);
                let _ = app_nav.emit(
                    "account-status",
                    serde_json::json!({
                        "accountId": acc_id_nav,
                        "loginStatus": login_st,
                        "claimStatus": claim_st
                    }),
                );
                let _ = app_nav.emit("claimer-log", serde_json::json!({ "level": level, "message": msg }));
                let _ = app_nav.emit("claim-finished", serde_json::json!({ "accountId": acc_id_nav }));

                if let Some(w) = app_nav.get_webview_window(&win_label_nav) {
                    let _ = w.destroy();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    win.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            if !flag_close.swap(true, Ordering::SeqCst) {
                let _ = app_close.emit("claim-finished", serde_json::json!({ "accountId": acc_id_close }));
            }
        }
    });

    let app_to = app.clone();
    let acc_id_to = account_id.clone();
    let acc_label_to = acc_label.clone();
    let win_label_to = win_label;
    let flag_to = finished_flag;

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(45)).await;
        if !flag_to.swap(true, Ordering::SeqCst) {
            update_account_in_file(&acc_id_to, None, None, Some("action_required"), None);
            let _ = app_to.emit(
                "account-status",
                serde_json::json!({
                    "accountId": acc_id_to,
                    "claimStatus": "action_required"
                }),
            );
            let _ = app_to.emit(
                "claimer-log",
                serde_json::json!({
                    "level": "warn",
                    "message": format!("[{}] Waktu tunggu habis (perlu verifikasi manual).", acc_label_to)
                }),
            );
            let _ = app_to.emit("claim-finished", serde_json::json!({ "accountId": acc_id_to }));
            if let Some(w) = app_to.get_webview_window(&win_label_to) {
                let _ = w.destroy();
            }
        }
    });

    Ok(())
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    has_update: bool,
    current_version: String,
    latest_version: String,
    download_url: String,
    release_url: String,
    release_notes: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches(|c| c == 'v' || c == 'V');
    let mut parts = clean.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
async fn check_app_update() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent(format!("EpicClaimer/{}", current))
        .build()
        .map_err(|e| format!("Gagal membuat HTTP client: {}", e))?;

    let resp = client
        .get("https://api.github.com/repos/Javadictator/Epic-Claimer-v1/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Gagal memeriksa pembaruan: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API status: {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Gagal membaca data rilis: {}", e))?;

    let tag_name = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let latest_clean = tag_name.trim().trim_start_matches(|c| c == 'v' || c == 'V').to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/Javadictator/Epic-Claimer-v1/releases/latest")
        .to_string();
    let release_notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut download_url = String::new();
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.eq_ignore_ascii_case("EpicClaimer-Portable.exe")
                || (name.to_lowercase().contains("portable") && name.to_lowercase().ends_with(".exe"))
            {
                if let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) {
                    download_url = url.to_string();
                    break;
                }
            }
        }
    }

    let has_update = !latest_clean.is_empty() && parse_semver(&latest_clean) > parse_semver(&current);

    Ok(UpdateInfo {
        has_update,
        current_version: current,
        latest_version: if latest_clean.is_empty() { tag_name } else { latest_clean },
        download_url,
        release_url,
        release_notes,
    })
}

#[tauri::command]
async fn apply_app_update(app: AppHandle, download_url: String) -> Result<(), String> {
    if download_url.trim().is_empty() {
        return Err("Tautan unduhan berkas pembaruan tidak tersedia.".to_string());
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Gagal mendeteksi lokasi aplikasi: {}", e))?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Folder aplikasi tidak valid.".to_string())?;

    let tmp_exe = exe_dir.join("epic-claimer.update.tmp.exe");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent(format!("EpicClaimer/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Gagal membuat HTTP client: {}", e))?;

    let resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Gagal mengunduh pembaruan: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Gagal mengunduh pembaruan (HTTP {}).", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Gagal membaca berkas pembaruan: {}", e))?;

    if bytes.len() < 1_000_000 {
        return Err("Berkas pembaruan terlalu kecil atau tidak valid.".to_string());
    }

    fs::write(&tmp_exe, &bytes)
        .map_err(|e| format!("Gagal menyimpan berkas sementara (coba jalankan sebagai Administrator): {}", e))?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let bat_path = std::env::temp_dir().join("epic_claimer_self_update.bat");
        let cur_str = current_exe.to_string_lossy().replace('"', "");
        let tmp_str = tmp_exe.to_string_lossy().replace('"', "");
        let bat_content = format!(
            "@echo off\r\n\
timeout /t 2 /nobreak >nul\r\n\
set \"CUR={cur}\"\r\n\
set \"TMP={tmp}\"\r\n\
for /L %%i in (1,1,15) do (\r\n\
  move /Y \"%TMP%\" \"%CUR%\" >nul 2>&1\r\n\
  if not exist \"%TMP%\" goto DONE\r\n\
  timeout /t 1 /nobreak >nul\r\n\
)\r\n\
:DONE\r\n\
start \"\" \"%CUR%\"\r\n\
del \"%~f0\"\r\n",
            cur = cur_str,
            tmp = tmp_str
        );

        fs::write(&bat_path, bat_content)
            .map_err(|e| format!("Gagal membuat skrip pembaruan: {}", e))?;

        let _ = std::process::Command::new("cmd")
            .args(["/C", &bat_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Gagal menjalankan pembaruan otomatis: {}", e))?;
    }

    app.exit(0);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::Moved(pos) => {
                        if pos.x > -10000 && pos.y > -10000 {
                            let should_save = if let Ok(mut last) = LAST_POS_SAVE.lock() {
                                let now = std::time::Instant::now();
                                if last.map(|t| now.duration_since(t).as_millis() >= 400).unwrap_or(true) {
                                    *last = Some(now);
                                    true
                                } else {
                                    false
                                }
                            } else {
                                false
                            };
                            if should_save {
                                let scale = window.scale_factor().unwrap_or(1.0);
                                let mut cfg = read_settings();
                                cfg.win_x = Some(pos.x as f64 / scale);
                                cfg.win_y = Some(pos.y as f64 / scale);
                                let _ = write_settings(&cfg);
                            }
                        }
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        if let Ok(pos) = window.outer_position() {
                            if pos.x > -10000 && pos.y > -10000 {
                                let scale = window.scale_factor().unwrap_or(1.0);
                                let mut cfg = read_settings();
                                cfg.win_x = Some(pos.x as f64 / scale);
                                cfg.win_y = Some(pos.y as f64 / scale);
                                let _ = write_settings(&cfg);
                            }
                        }
                        if read_settings().start_in_tray {
                            api.prevent_close();
                            let _ = window.hide();
                        }
                    }
                    _ => {}
                }
            }
        })
        .setup(|app| {
            let init_cfg = read_settings();
            let start_minimized = std::env::args().any(|a| a == "--minimized") && init_cfg.start_in_tray;
            let main_dir = portable_data_dir().join("webview_main");
            let req_w = init_cfg.win_width.unwrap_or(540.0);
            let req_h = init_cfg.win_height.unwrap_or(650.0);
            let (safe_x, safe_y, safe_w, safe_h) = clamp_to_monitor(app.handle(), req_w, req_h, init_cfg.win_x, init_cfg.win_y);

            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Epic Claimer v1.1.1 - Windows Edition")
                .inner_size(safe_w, safe_h)
                .position(safe_x, safe_y)
                .visible(!start_minimized)
                .data_directory(main_dir)
                .build()?;

            let show_i = MenuItem::with_id(app, "show", "Tampilkan Aplikasi", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip("Epic Claimer v1.1.1 - Windows Edition")
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.unminimize();
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _tray = tray_builder.build(app)?;

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                    let mut cfg = read_settings();
                    if cfg.schedule_notify_enabled
                        && !cfg.estimate_next_schedule.is_empty()
                        && cfg.schedule_notified_for != cfg.estimate_next_schedule
                    {
                        if let Ok(target) = NaiveDateTime::parse_from_str(
                            &cfg.estimate_next_schedule,
                            "%Y-%m-%dT%H:%M",
                        ) {
                            let now = Local::now().naive_local();
                            if now >= target {
                                let _ = handle
                                    .notification()
                                    .builder()
                                    .title("Epic Claimer v1.1.1 — Waktunya Klaim!")
                                    .body("Jadwal klaim game gratis berikutnya telah tiba.")
                                    .show();

                                if let Some(tray) = handle.tray_by_id("main-tray") {
                                    let _ = tray.set_tooltip(Some("Epic Claimer v1.1.1 — Waktunya klaim game gratis!"));
                                }
                                play_windows_alarm_sound();
                                if let Some(w) = handle.get_webview_window("main") {
                                    let _ = w.unminimize();
                                    let _ = w.show();
                                    let _ = w.set_focus();
                                }
                                let _ = handle.emit("schedule-reminder", ());

                                cfg.schedule_notified_for = cfg.estimate_next_schedule.clone();
                                let _ = write_settings(&cfg);
                            }
                        }
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_accounts,
            reset_accounts_claim_status,
            save_account,
            logout_account,
            delete_account,
            get_settings,
            save_settings,
            save_ui_settings,
            open_external_url,
            adjust_window_size,
            import_account_backup,
            export_account_backup,
            open_account_login_window,
            fetch_weekly_free_games,
            verify_account_session,
            sync_account_purchases,
            check_and_claim_account,
            check_app_update,
            apply_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
