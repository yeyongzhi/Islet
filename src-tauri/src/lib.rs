#[cfg(windows)]
mod netease_timeline;

use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, State,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

/// 收起态（胶囊）尺寸，单位：逻辑像素
const PILL_WIDTH: f64 = 250.0;
const PILL_HEIGHT: f64 = 40.0;
/// 侧边停靠时的收起态（竖向长条）尺寸
const DOCK_STRIP_WIDTH: f64 = 112.0;
const DOCK_STRIP_HEIGHT: f64 = 220.0;
/// 展开态（面板）尺寸，单位：逻辑像素
const EXPANDED_WIDTH: f64 = 440.0;
const EXPANDED_HEIGHT: f64 = 224.0;
/// 距屏幕边缘的贴边间距
const EDGE_MARGIN: f64 = 8.0;
const DISPLAY_ISLAND_PREFIX: &str = "island-display-";
/// 吸附判定阈值：距某边小于该值视为停靠该边
const EDGE_SNAP_THRESHOLD: f64 = 160.0;

/// 数据根目录：安装（exe）根目录下的 setting/ 与 data/
fn app_root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn setting_file() -> PathBuf {
    let dir = app_root().join("setting");
    let _ = fs::create_dir_all(&dir);
    dir.join("preferences.json")
}

fn data_file() -> PathBuf {
    let dir = app_root().join("data");
    let _ = fs::create_dir_all(&dir);
    dir.join("counters.json")
}

fn transfer_file() -> PathBuf {
    let dir = app_root().join("data");
    let _ = fs::create_dir_all(&dir);
    dir.join("transfer.json")
}

/// 读取 JSON 文件，不存在返回 None；损坏时保留原文件并报错，不用默认值覆盖
fn read_json(path: &PathBuf) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    // 校验 JSON 合法性
    serde_json::from_str::<serde_json::Value>(&raw)
        .map_err(|e| format!("配置文件损坏（已保留原文件）：{e}"))?;
    Ok(Some(raw))
}

fn write_json(path: &PathBuf, json: &str) -> Result<(), String> {
    // 校验后再写入，避免把非法内容落盘
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("JSON 无效：{e}"))?;
    fs::write(path, serde_json::to_string_pretty(&value).unwrap_or_else(|_| json.to_string()))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn load_preferences() -> Result<Option<String>, String> {
    read_json(&setting_file())
}

#[tauri::command]
fn save_preferences(json: String) -> Result<(), String> {
    write_json(&setting_file(), &json)
}

#[tauri::command]
fn load_counters() -> Result<Option<String>, String> {
    read_json(&data_file())
}

#[tauri::command]
fn save_counters(json: String) -> Result<(), String> {
    write_json(&data_file(), &json)
}

#[tauri::command]
fn load_transfer() -> Result<Option<String>, String> {
    read_json(&transfer_file())
}

#[tauri::command]
fn save_transfer(json: String) -> Result<(), String> {
    write_json(&transfer_file(), &json)
}

#[tauri::command]
fn inspect_transfer_paths(paths: Vec<String>) -> Vec<serde_json::Value> {
    paths.into_iter().map(|path| {
        let metadata = fs::metadata(&path).ok();
        serde_json::json!({ "path": path, "exists": metadata.is_some(), "is_dir": metadata.as_ref().map(|m| m.is_dir()), "size": metadata.as_ref().filter(|m| m.is_file()).map(|m| m.len()) })
    }).collect()
}

struct AppState {
    updating: AtomicBool,
    downloaded_update: std::sync::Mutex<Option<(PathBuf, String)>>,
    clipboard_started: AtomicBool,
    clipboard_enabled: AtomicBool,
    /// 备份导入/导出互斥：同一时刻只允许一个备份操作
    backup_busy: AtomicBool,
    restore_hotkey: AtomicBool,
    islands_manually_hidden: AtomicBool,
    /// 当前生效的全局热键规范（index + 1 即 RegisterHotKey 的 id）
    hotkeys: std::sync::Mutex<Vec<HotkeySpec>>,
    /// 各动作的注册结果（action → 是否注册成功）
    hotkey_status: std::sync::Mutex<std::collections::HashMap<String, bool>>,
    /// 热键服务线程 id（PostThreadMessage 重载用）
    hotkey_thread: std::sync::atomic::AtomicU32,
    /// 常驻 sysinfo 实例：CPU 占用需要跨调用刷新才能得到增量
    system: std::sync::Mutex<sysinfo::System>,
    /// 网速计算：上次快照（Networks、时间戳、累计字节数、是否已建立基线）
    net: std::sync::Mutex<(sysinfo::Networks, std::time::Instant, u64, u64, bool)>,
}

#[derive(serde::Serialize, Clone)]
struct HotkeySpec {
    action: String,
    mods: u32,
    vk: u32,
}

#[derive(serde::Deserialize)]
struct HotkeyInput {
    action: String,
    ctrl: bool,
    alt: bool,
    shift: bool,
    meta: bool,
    key: String,
}

/// 单实例保护：命名互斥体已被占用时直接退出，已有实例继续运行。
#[cfg(windows)]
fn ensure_single_instance() {
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let _ = CreateMutexW(None, false, windows::core::w!("Local\\Islet.SingleInstance.Mutex"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            log::warn!("Islet 已在运行，本次启动直接退出");
            std::process::exit(0);
        }
        // 句柄故意不关闭：互斥体随进程生命周期持有，退出时自动释放
    }
}

#[cfg(not(windows))]
fn ensure_single_instance() {}

// 项目沿用 beta1、beta2 命名；比较时按数字排序，避免 beta10 排在 beta3 之前。
fn update_version_order(version: &semver::Version) -> semver::Version {
    let mut normalized = version.clone();
    let parts: Vec<String> = version.pre.as_str().split('.').map(|part| {
        for prefix in ["alpha", "beta", "rc"] {
            if let Some(number) = part.strip_prefix(prefix) {
                if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) {
                    return format!("{prefix}.{}", number.trim_start_matches('0').parse::<u64>().unwrap_or(0));
                }
            }
        }
        part.to_string()
    }).collect();
    if let Ok(pre) = semver::Prerelease::new(&parts.join(".")) { normalized.pre = pre; }
    normalized
}

/// 检查官方版本，可选下载并校验安装包；安装由用户另行确认。
#[tauri::command]
async fn check_update(app: AppHandle, state: State<'_, AppState>, download: bool) -> Result<String, String> {
    if !state.updating.load(Ordering::SeqCst) {
        let _ = app.emit("island://update-progress", serde_json::json!({"stage":"check"}));
    }
    let result = run_update(&app, &state, download).await;
    // 并发请求不得覆盖正在进行的下载状态。
    if !state.updating.load(Ordering::SeqCst) {
        match &result {
            Ok(message) => { let _ = app.emit("island://update-progress", serde_json::json!({"stage":"done", "message":message})); }
            Err(message) => { let _ = app.emit("island://update-progress", serde_json::json!({"stage":"error", "message":message})); }
        }
    }
    result
}

async fn run_update(app: &AppHandle, state: &State<'_, AppState>, download: bool) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    if cfg!(debug_assertions) { return Err("开发预览不执行自动安装，请使用正式安装版".into()); }
    if state.updating.swap(true, Ordering::SeqCst) { return Err("更新检查或下载正在进行中".into()); }
    struct UpdateGuard<'a>(&'a AtomicBool);
    impl Drop for UpdateGuard<'_> { fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); } }
    let _guard = UpdateGuard(&state.updating);
    let client = reqwest::Client::builder().user_agent("Islet-updater").timeout(std::time::Duration::from_secs(180)).build().map_err(|e| e.to_string())?;
    let manifest: serde_json::Value = client.get("https://raw.githubusercontent.com/yeyongzhi/Islet/main/latest-version.json").send().await.map_err(|e| format!("无法检查更新：{e}"))?.error_for_status().map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    let latest_text = manifest["version"].as_str().ok_or("版本清单缺少版本号")?;
    let latest = semver::Version::parse(latest_text.trim_start_matches('v')).map_err(|_| "版本清单中的版本号无效")?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|_| "当前版本号无效")?;
    if update_version_order(&latest) <= update_version_order(&current) { return Ok("当前已是最新版本".into()); }
    let version = latest.to_string();
    if state.downloaded_update.lock().map_err(|e| e.to_string())?.as_ref().is_some_and(|(_, v)| v == &version) {
        let _ = app.emit("island://update-progress", serde_json::json!({"stage":"ready", "version":version}));
        return Ok(format!("v{version} 已下载，等待安装"));
    }
    if let Ok(response) = client.get("https://raw.githubusercontent.com/yeyongzhi/Islet/main/CHANGELOG.md").send().await {
        if let Ok(changelog) = response.text().await {
            let header = format!("## v{version}");
            if let Some(section) = changelog.lines().skip_while(|line| !line.starts_with(&header)).skip(1).take_while(|line| !line.starts_with("## ")).collect::<Vec<_>>().join("\n").trim().strip_prefix("") {
                let _ = app.emit("island://update-progress", serde_json::json!({"stage":"changelog", "version":version, "changelog":section}));
            }
        }
    }
    if !download {
        let _ = app.emit("island://update-progress", serde_json::json!({"stage":"available", "version":version}));
        return Ok(format!("发现新版本 v{version}"));
    }
    let tag = format!("v{version}");
    let arch = if cfg!(target_arch = "x86_64") { "x64" } else if cfg!(target_arch = "aarch64") { "arm64" } else { return Err("当前架构不支持自动更新".into()); };
    let filename = format!("Islet_{version}_{arch}-setup.exe");
    let url = format!("https://github.com/yeyongzhi/Islet/releases/download/{tag}/{filename}");
    let checksum_url = format!("{url}.sha256");
    let checksum = client.get(checksum_url).send().await.map_err(|e| format!("无法读取安装包校验值：{e}"))?.error_for_status().map_err(|_| "该版本未提供安装包校验文件，暂不能自动安装")?.text().await.map_err(|e| e.to_string())?;
    let digest = checksum.split_whitespace().next().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("安装包校验值无效")?.to_ascii_lowercase();
    let mut response = client.get(url).send().await.map_err(|e| format!("下载安装包失败：{e}"))?.error_for_status().map_err(|e| e.to_string())?;
    let size = response.content_length().unwrap_or(0);
    if size > 200 * 1024 * 1024 { return Err("安装包大小无效".into()); }
    let _ = app.emit("island://update-progress", serde_json::json!({"stage":"download", "version":version, "downloaded":0, "total":size}));
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
    let directory = std::env::temp_dir().join(format!("islet-update-{}-{nonce}", std::process::id()));
    fs::create_dir(&directory).map_err(|e| format!("无法创建更新目录：{e}"))?;
    let path = directory.join(&filename);
    let download_result: Result<(), String> = async {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut downloaded = 0u64;
        while let Some(chunk) = response.chunk().await.map_err(|e| format!("下载中断：{e}"))? {
            downloaded = downloaded.checked_add(chunk.len() as u64).ok_or("安装包大小无效")?;
            if downloaded > 200 * 1024 * 1024 || (size > 0 && downloaded > size) { return Err("安装包大小无效".into()); }
            file.write_all(&chunk).map_err(|e| format!("写入安装包失败：{e}"))?;
            hasher.update(&chunk);
            let _ = app.emit("island://update-progress", serde_json::json!({"stage":"download", "version":version, "downloaded":downloaded, "total":size}));
        }
        file.flush().map_err(|e| e.to_string())?;
        if downloaded == 0 || (size > 0 && downloaded != size) || format!("{:x}", hasher.finalize()) != digest { return Err("安装包校验失败，请重试".into()); }
        Ok(())
    }.await;
    if let Err(error) = download_result { let _ = fs::remove_file(&path); let _ = fs::remove_dir(&directory); return Err(error); }
    *state.downloaded_update.lock().map_err(|e| e.to_string())? = Some((path, version.clone()));
    let _ = app.emit("island://update-progress", serde_json::json!({"stage":"ready", "version":version}));
    Ok(format!("v{version} 已下载，等待安装"))
}

#[tauri::command]
fn install_downloaded_update(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let update = state.downloaded_update.lock().map_err(|e| e.to_string())?;
    let (path, _) = update.as_ref().ok_or("没有已下载的更新，请重新检查")?;
    std::process::Command::new(path).args(["/P", "/UPDATE", "/R"]).spawn().map_err(|e| format!("无法启动安装程序：{e}"))?;
    app.exit(0);
    Ok(())
}

#[derive(Serialize)]
struct SystemStatsOut {
    cpu_pct: f32,
    mem_used_gb: f32,
    mem_total_gb: f32,
    mem_pct: f32,
}

/// 系统监控数据：CPU 占用 + 内存用量（面板轮询调用）
#[tauri::command]
fn get_system_stats(state: State<'_, AppState>) -> Result<SystemStatsOut, String> {
    let mut sys = state.system.lock().map_err(|e| e.to_string())?;
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let mem_total = sys.total_memory() as f64;
    let mem_used = sys.used_memory() as f64;
    Ok(SystemStatsOut {
        cpu_pct: sys.global_cpu_usage().clamp(0.0, 100.0),
        mem_used_gb: ((mem_used / 1073741824.0 * 10.0).round() / 10.0) as f32,
        mem_total_gb: ((mem_total / 1073741824.0 * 10.0).round() / 10.0) as f32,
        mem_pct: if mem_total > 0.0 {
            (mem_used / mem_total * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        },
    })
}

fn network_rates(down: u64, up: u64, previous_down: u64, previous_up: u64, elapsed: f64, primed: bool) -> Option<(u64, u64)> {
    if !primed || elapsed > 5.0 { return None; }
    let seconds = elapsed.max(0.5);
    Some(((down.saturating_sub(previous_down) as f64 / seconds / 1024.0).round() as u64,
          (up.saturating_sub(previous_up) as f64 / seconds / 1024.0).round() as u64))
}

/// 实时网速：基于上次快照的字节增量（面板每秒轮询）
#[tauri::command]
fn get_network_speed(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut guard = state.net.lock().map_err(|e| e.to_string())?;
    guard.0.refresh(true);
    let now = std::time::Instant::now();
    let elapsed = now.duration_since(guard.1).as_secs_f64();
    let mut down = 0u64;
    let mut up = 0u64;
    for (_, data) in guard.0.iter() {
        down += data.total_received();
        up += data.total_transmitted();
    }
    // 首次采样或长时间未打开面板时只建立基线，不把累计流量误报成实时网速。
    let rates = network_rates(down, up, guard.2, guard.3, elapsed, guard.4);
    let speed = serde_json::json!({
        "down_kbps": rates.map(|rate| rate.0),
        "up_kbps": rates.map(|rate| rate.1),
    });
    guard.1 = now;
    guard.2 = down;
    guard.3 = up;
    guard.4 = true;
    Ok(speed)
}

#[tauri::command]
fn get_network_connection() -> Result<serde_json::Value, String> {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    let profile = match NetworkInformation::GetInternetConnectionProfile() {
        Ok(profile) => Some(profile),
        Err(_) => {
            let profiles = NetworkInformation::GetConnectionProfiles().map_err(|e| e.to_string())?;
            profiles.into_iter().find(|profile| profile.GetNetworkConnectivityLevel().is_ok_and(|level| level != NetworkConnectivityLevel::None))
        }
    };
    let Some(profile) = profile else { return Ok(serde_json::json!({"connected": false})); };
    let level = profile.GetNetworkConnectivityLevel().map_err(|e| e.to_string())?;
    let wifi = profile.IsWlanConnectionProfile().unwrap_or(false);
    let name = if wifi {
        profile.WlanConnectionProfileDetails().and_then(|details| details.GetConnectedSsid()).or_else(|_| profile.ProfileName()).ok()
    } else { profile.ProfileName().ok() };
    let signal = if wifi { profile.GetSignalBars().ok().and_then(|value| value.Value().ok()) } else { None };
    Ok(serde_json::json!({
        "connected": true,
        "internet": level == NetworkConnectivityLevel::InternetAccess,
        "wifi": wifi,
        "name": name.map(|s| s.to_string()),
        "signal": signal,
    }))
}

#[tauri::command]
fn get_power_state() -> Result<serde_json::Value, String> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, PowerGetActiveScheme, PowerReadFriendlyName, SYSTEM_POWER_STATUS};
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.map_err(|e| e.to_string())?;
    let has_battery = if status.BatteryFlag == 255 { if status.BatteryLifePercent <= 100 { Some(true) } else { None } } else { Some((status.BatteryFlag & 128) == 0) };
    let plan = unsafe {
        let mut guid = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut guid).is_ok() && !guid.is_null() {
            let mut bytes = 0u32;
            let _ = PowerReadFriendlyName(None, Some(guid), None, None, None, &mut bytes);
            let result = if bytes > 0 && bytes <= 4096 {
                let mut buffer = vec![0u16; (bytes as usize + 1) / 2];
                if PowerReadFriendlyName(None, Some(guid), None, None, Some(buffer.as_mut_ptr() as *mut u8), &mut bytes).is_ok() {
                    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                    Some(String::from_utf16_lossy(&buffer[..end]))
                } else { None }
            } else { None };
            let _ = LocalFree(Some(HLOCAL(guid.cast())));
            result
        } else { None }
    };
    Ok(serde_json::json!({
        "hasBattery": has_battery,
        "percent": if has_battery == Some(true) && status.BatteryLifePercent <= 100 { Some(status.BatteryLifePercent) } else { None },
        "ac": match status.ACLineStatus { 0 => Some(false), 1 => Some(true), _ => None },
        "charging": if has_battery == Some(true) && status.BatteryFlag != 255 { Some((status.BatteryFlag & 8) != 0) } else { None },
        "remainingSeconds": if has_battery == Some(true) && status.BatteryLifeTime != u32::MAX { Some(status.BatteryLifeTime) } else { None },
        "batterySaver": status.SystemStatusFlag == 1,
        "powerPlan": plan,
    }))
}

fn with_default_audio<T>(operation: impl FnOnce(&windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume) -> windows::core::Result<T>) -> Result<T, String> {
    use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|e| e.to_string())?;
        struct ComGuard;
        impl Drop for ComGuard { fn drop(&mut self) { unsafe { CoUninitialize() } } }
        let _guard = ComGuard;
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).map_err(|e| e.to_string())?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).map_err(|e| e.to_string())?;
        operation(&volume).map_err(|e| e.to_string())
    }
}

// Windows' undocumented policy interface is used only to set the default output.
#[repr(transparent)]
#[derive(Clone, Debug, PartialEq, Eq)]
struct AudioPolicy(windows::core::IUnknown);
impl windows::core::imp::CanInto<windows::core::IUnknown> for AudioPolicy {}
unsafe impl windows::core::Interface for AudioPolicy {
    type Vtable = AudioPolicyVtable;
    const IID: windows::core::GUID = windows::core::GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
}
#[repr(C)]
struct AudioPolicyVtable {
    base: windows::core::IUnknown_Vtbl,
    unused: [usize; 10],
    set_default: unsafe extern "system" fn(*mut std::ffi::c_void, windows::core::PCWSTR, windows::Win32::Media::Audio::ERole) -> windows::core::HRESULT,
}

fn audio_devices() -> Result<serde_json::Value, String> {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE, eMultimedia, eRender};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
    use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|e| e.to_string())?;
        struct Guard;
        impl Drop for Guard { fn drop(&mut self) { unsafe { CoUninitialize() } } }
        let _guard = Guard;
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let default = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok().and_then(|d| d.GetId().ok()).map(|v| { let s = v.to_string().unwrap_or_default(); CoTaskMemFree(Some(v.0.cast())); s });
        let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).map_err(|e| e.to_string())?;
        let mut items = Vec::new();
        for i in 0..devices.GetCount().map_err(|e| e.to_string())? {
            let device = devices.Item(i).map_err(|e| e.to_string())?;
            let ptr = device.GetId().map_err(|e| e.to_string())?;
            let id = ptr.to_string().map_err(|e| e.to_string());
            CoTaskMemFree(Some(ptr.0.cast()));
            let props = device.OpenPropertyStore(STGM_READ).map_err(|e| e.to_string())?;
            let value = props.GetValue(&PKEY_Device_FriendlyName).map_err(|e| e.to_string())?;
            let ptr = PropVariantToStringAlloc(&value).map_err(|e| e.to_string())?;
            let name = ptr.to_string().map_err(|e| e.to_string());
            CoTaskMemFree(Some(ptr.0.cast()));
            items.push(serde_json::json!({ "id": id?, "name": name? }));
        }
        Ok(serde_json::json!({ "devices": items, "defaultId": default }))
    }
}
#[tauri::command]
async fn get_output_devices() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(audio_devices).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn set_output_device(id: String) -> Result<(), String> {
    if id.is_empty() || id.contains('\0') { return Err("设备标识无效".into()); }
    tauri::async_runtime::spawn_blocking(move || {
        use windows::core::{GUID, Interface, PCWSTR};
        use windows::Win32::Media::Audio::{eConsole, eMultimedia};
        use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|e| e.to_string())?;
            struct Guard;
            impl Drop for Guard { fn drop(&mut self) { unsafe { CoUninitialize() } } }
            let _guard = Guard;
            let policy: AudioPolicy = CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL).map_err(|e| e.to_string())?;
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            for role in [eMultimedia, eConsole] {
                (Interface::vtable(&policy).set_default)(Interface::as_raw(&policy), PCWSTR(wide.as_ptr()), role).ok().map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod system_panel_tests {
    use super::*;

    #[test]
    fn network_speed_uses_fresh_deltas() {
        assert_eq!(network_rates(10000, 5000, 0, 0, 1.0, false), None);
        assert_eq!(network_rates(10000, 5000, 0, 0, 6.0, true), None);
        assert_eq!(network_rates(3072, 2048, 1024, 1024, 1.0, true), Some((2, 1)));
        assert_eq!(network_rates(100, 100, 1024, 1024, 1.0, true), Some((0, 0)));
    }

    #[test]
    fn power_state_has_consistent_values() {
        let state = get_power_state().expect("应能读取 Windows 电源状态");
        if let Some(percent) = state["percent"].as_u64() { assert!(percent <= 100); }
        if state["hasBattery"] == false { assert!(state["percent"].is_null()); }
    }

    #[test]
    fn network_state_reports_connection() {
        let state = get_network_connection().expect("应能读取 Windows 网络状态");
        assert!(state["connected"].is_boolean());
        if state["connected"] == true { assert!(state["internet"].is_boolean()); }
    }

    #[test]
    fn output_devices_have_ids_and_names_when_available() {
        match audio_devices() {
            Ok(result) => {
                let devices = result["devices"].as_array().expect("设备列表应为数组");
                for device in devices {
                    assert!(!device["id"].as_str().unwrap_or_default().is_empty());
                    assert!(!device["name"].as_str().unwrap_or_default().is_empty());
                }
                if let Some(default_id) = result["defaultId"].as_str() {
                    assert!(devices.iter().any(|device| device["id"] == default_id));
                }
            }
            Err(error) => println!("当前环境无法读取音频设备：{error}"),
        }
    }

    #[test]
    fn default_output_volume_is_in_range_when_available() {
        match with_default_audio(|volume| unsafe { volume.GetMasterVolumeLevelScalar() }) {
            Ok(value) => { assert!((0.0..=1.0).contains(&value)); println!("默认输出音量读取成功"); }
            Err(_) => println!("当前没有可读取的默认音频输出设备，已验证错误分支"),
        }
    }
}

#[tauri::command]
async fn get_output_volume() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| with_default_audio(|volume| unsafe {
        Ok(serde_json::json!({ "percent": (volume.GetMasterVolumeLevelScalar()? * 100.0).round() as u8, "muted": volume.GetMute()?.as_bool() }))
    })).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_output_volume(percent: Option<u8>, muted: Option<bool>) -> Result<(), String> {
    if percent.is_some_and(|value| value > 100) { return Err("音量必须在 0 到 100 之间".into()); }
    tauri::async_runtime::spawn_blocking(move || with_default_audio(|volume| unsafe {
        if let Some(value) = percent { volume.SetMasterVolumeLevelScalar(value as f32 / 100.0, std::ptr::null())?; }
        if let Some(value) = muted { volume.SetMute(value, std::ptr::null())?; }
        Ok(())
    })).await.map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct DiskOut {
    mount: String,
    total_gb: f32,
    available_gb: f32,
    pct: f32,
}

/// 磁盘占用列表
#[tauri::command]
fn get_disks() -> Result<Vec<DiskOut>, String> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    Ok(disks
        .list()
        .iter()
        .map(|d| {
            let total = d.total_space() as f64;
            let available = d.available_space() as f64;
            let mount = d.mount_point().to_string_lossy().to_string();
            DiskOut {
                mount,
                total_gb: ((total / 1073741824.0) * 10.0).round() as f32 / 10.0,
                available_gb: ((available / 1073741824.0) * 10.0).round() as f32 / 10.0,
                pct: if total > 0.0 {
                    (((total - available) / total) * 100.0) as f32
                } else {
                    0.0
                },
            }
        })
        .collect())
}

#[derive(Serialize)]
struct SystemInfoOut {
    uptime_secs: u64,
    boot_time: u64,
    hostname: Option<String>,
    os_name: Option<String>,
    cpu_name: Option<String>,
    cpu_threads: usize,
    memory_bytes: u64,
    battery_pct: Option<f32>,
    battery_charging: Option<bool>,
}

/// 系统信息：开机时长 + 电池（台式机无电池则为 null）
#[tauri::command]
fn get_system_info(state: State<'_, AppState>) -> Result<SystemInfoOut, String> {
    let mut system = state.system.lock().map_err(|e| e.to_string())?;
    system.refresh_cpu_all();
    system.refresh_memory();
    let boot = sysinfo::System::boot_time();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let uptime_secs = now.saturating_sub(boot);
    // 电池信息：复用 Win32 电源 API（sysinfo 0.38 已移除 battery 模块）
    let mut ps = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default();
    let (battery_pct, battery_charging) = if unsafe {
        windows::Win32::System::Power::GetSystemPowerStatus(&mut ps)
    }
    .is_ok()
        && ps.BatteryLifePercent != 255
    {
        (
            Some(ps.BatteryLifePercent as f32),
            match ps.ACLineStatus { 0 => Some(false), 1 => Some(true), _ => None },
        )
    } else {
        (None, None)
    };
    Ok(SystemInfoOut {
        uptime_secs,
        boot_time: boot,
        hostname: sysinfo::System::host_name(),
        os_name: sysinfo::System::long_os_version(),
        cpu_name: system.cpus().first().map(|cpu| cpu.brand().trim().to_owned()).filter(|name| !name.is_empty()),
        cpu_threads: system.cpus().len(),
        memory_bytes: system.total_memory(),
        battery_pct,
        battery_charging,
    })
}

/// 面板卡片数据文件：data/panels/<key>.json
fn panel_data_file(key: &str) -> PathBuf {
    let dir = app_root().join("data").join("panels");
    let _ = fs::create_dir_all(&dir);
    dir.join(format!("{key}.json"))
}

/// 读取面板卡片数据（倒数日 / 快速启动等）
#[tauri::command]
fn load_panel_data(key: String) -> Result<Option<String>, String> {
    let safe: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    if safe.is_empty() {
        return Err("无效的数据键".into());
    }
    read_json(&panel_data_file(&safe))
}

/// 保存面板卡片数据
#[tauri::command]
fn save_panel_data(key: String, json: String) -> Result<(), String> {
    let safe: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    if safe.is_empty() {
        return Err("无效的数据键".into());
    }
    write_json(&panel_data_file(&safe), &json)
}

/// 打开文件/文件夹/网址（快速启动卡片）
#[tauri::command]
fn launch_path(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let result = unsafe { ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL) };
        if result.0 as isize <= 32 { return Err("无法打开目标，请检查路径或链接".into()); }
        Ok(())
    }
    #[cfg(not(windows))]
    { let _ = path; Err("仅支持 Windows".into()) }
}

#[tauri::command]
fn lock_workstation() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Shutdown::LockWorkStation;
        unsafe { LockWorkStation() }.map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        Err("仅支持 Windows".into())
    }
}

#[derive(Serialize)]
struct GpuInfo {
    name: String,
    utilization_pct: u8,
    memory_used_mb: u32,
    memory_total_mb: u32,
    temperature_c: u8,
}

/// GPU 监控：通过 nvidia-smi 读取 NVIDIA 显卡状态（AMD/Intel 暂不支持）
#[tauri::command]
async fn get_gpu_info() -> Result<Vec<GpuInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(0x08000000)
            .output()
            .map_err(|_| "未检测到 nvidia-smi（需要 NVIDIA 显卡及驱动）".to_string())?;
        let gpus: Vec<GpuInfo> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let parts: Vec<&str> = line.split(',').map(|part| part.trim()).collect();
                GpuInfo {
                    name: parts.first().copied().unwrap_or_default().to_string(),
                    utilization_pct: parts.get(1).and_then(|value| value.parse().ok()).unwrap_or(0),
                    memory_used_mb: parts.get(2).and_then(|value| value.parse().ok()).unwrap_or(0),
                    memory_total_mb: parts.get(3).and_then(|value| value.parse().ok()).unwrap_or(0),
                    temperature_c: parts.get(4).and_then(|value| value.parse().ok()).unwrap_or(0),
                }
            })
            .collect();
        if gpus.is_empty() { Err("未能读取显卡信息，本面板目前仅支持 NVIDIA 显卡".into()) } else { Ok(gpus) }
    }).await.map_err(|e| e.to_string())?
}

/// 屏幕取色：等待发起点击松开后轮询光标像素，单击返回颜色；Esc 取消，30 秒超时。
#[tauri::command]
async fn pick_screen_color() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| unsafe {
        use std::time::{Duration, Instant};
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON};
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        const PRESSED: u16 = 0x8000;
        // 等待发起取色的点击松开，避免拾取到面板本身
        let mut deadline = Instant::now() + Duration::from_secs(2);
        while (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & PRESSED) != 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(30));
        }
        deadline = Instant::now() + Duration::from_secs(30);
        let hdc = GetDC(None);
        // 多显示器下 GetPixel 对虚拟屏部分区域可能取不到值，沿用最后一次有效颜色
        let mut last: Option<String> = None;
        let result = loop {
            if (GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & PRESSED) != 0 || Instant::now() > deadline {
                break None;
            }
            let mut point = POINT::default();
            if GetCursorPos(&mut point).is_ok() {
                let color = GetPixel(hdc, point.x, point.y);
                if color.0 != 0xFFFF_FFFF {
                    last = Some(format!("#{:02X}{:02X}{:02X}", color.0 & 0xFF, (color.0 >> 8) & 0xFF, (color.0 >> 16) & 0xFF));
                }
            }
            if (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & PRESSED) != 0 {
                break last;
            }
            std::thread::sleep(Duration::from_millis(16));
        };
        ReleaseDC(None, hdc);
        result
    }).await.map_err(|e| e.to_string())
}

/// 从 Windows 可执行文件提取图标。无法识别的目标返回空值。
#[tauri::command]
async fn get_launch_icon(path: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use std::os::windows::process::CommandExt;
        if path.starts_with("http:") || path.starts_with("https:") { return Ok(None); }
        let path = if path.starts_with("ms-settings:") { format!("{}\\ImmersiveControlPanel\\SystemSettings.exe", std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned())) } else { path };
        let script = r#"Add-Type -AssemblyName System.Drawing; $p = $env:ISLET_ICON_PATH; if ($p -like 'shell:*') { Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class IsletShellIcon { [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct Info { public IntPtr icon; public int index; public uint attributes; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=80)] public string type; } [DllImport("shell32.dll", CharSet=CharSet.Unicode)] public static extern int SHParseDisplayName(string name, IntPtr binding, out IntPtr pidl, uint mask, out uint attrs); [DllImport("shell32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SHGetFileInfo(IntPtr pidl, uint attrs, out Info info, uint size, uint flags); [DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr icon); [DllImport("ole32.dll")] public static extern void CoTaskMemFree(IntPtr p); }'; $pidl = [IntPtr]::Zero; $attrs = [uint32]0; if ([IsletShellIcon]::SHParseDisplayName($p, [IntPtr]::Zero, [ref]$pidl, 0, [ref]$attrs) -eq 0) { try { $info = New-Object IsletShellIcon+Info; $result = [IsletShellIcon]::SHGetFileInfo($pidl, 0, [ref]$info, [Runtime.InteropServices.Marshal]::SizeOf([type][IsletShellIcon+Info]), 0x108); if ($result -ne [IntPtr]::Zero -and $info.icon -ne [IntPtr]::Zero) { try { $icon = [System.Drawing.Icon]::FromHandle($info.icon); $bitmap = $icon.ToBitmap(); $stream = [System.IO.MemoryStream]::new(); $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png); [Console]::Write([Convert]::ToBase64String($stream.ToArray())); $stream.Dispose(); $bitmap.Dispose() } finally { [void][IsletShellIcon]::DestroyIcon($info.icon) } } } finally { [IsletShellIcon]::CoTaskMemFree($pidl) } }; exit 0 }; if (-not (Test-Path -LiteralPath $p)) { $c = Get-Command $p -ErrorAction SilentlyContinue; if ($c) { $p = $c.Source } }; if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { exit 0 }; $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($p); if ($icon) { $bitmap = $icon.ToBitmap(); $stream = [System.IO.MemoryStream]::new(); $bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png); [Console]::Write([Convert]::ToBase64String($stream.ToArray())); $stream.Dispose(); $bitmap.Dispose(); $icon.Dispose() }"#;
        let output = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]).env("ISLET_ICON_PATH", path).creation_flags(0x08000000).output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Ok(None); }
        let encoded = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(if encoded.is_empty() { None } else { Some(format!("data:image/png;base64,{encoded}")) })
    }).await.map_err(|e| e.to_string())?
}

/// 使用系统文件选择器选择本机图片。
#[tauri::command]
async fn choose_gallery_images() -> Result<Vec<String>, String> {
    choose_local_files("图片|*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp", true).await
}

#[tauri::command]
async fn choose_quickstart_file() -> Result<Option<String>, String> {
    Ok(choose_local_files("所有文件|*.*|应用程序与快捷方式|*.exe;*.lnk;*.appref-ms", false).await?.into_iter().next())
}

async fn choose_local_files(filter: &'static str, multiselect: bool) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let script = r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $dialog = New-Object System.Windows.Forms.OpenFileDialog; try { $dialog.Filter = $env:ISLET_FILE_FILTER; $dialog.Multiselect = $env:ISLET_MULTIPLE_FILES -eq '1'; if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { ConvertTo-Json -InputObject @($dialog.FileNames) -Compress } } finally { $dialog.Dispose() }"#;
        let mut command = std::process::Command::new("powershell.exe");
        command.args(["-NoProfile", "-STA", "-NonInteractive", "-Command", script])
            .env("ISLET_FILE_FILTER", filter)
            .env("ISLET_MULTIPLE_FILES", if multiselect { "1" } else { "0" });
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        let output = command.output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).into_owned()); }
        let result = String::from_utf8_lossy(&output.stdout);
        if result.trim().is_empty() { return Ok(Vec::new()); }
        serde_json::from_str(result.trim()).map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

/// 默认读取用户图片目录下的前两张图片。
#[tauri::command]
fn default_gallery_images() -> Vec<String> {
    let mut dirs = Vec::new();
    if let Some(profile) = std::env::var_os("USERPROFILE") { dirs.push(PathBuf::from(profile).join("Pictures")); }
    if let Some(onedrive) = std::env::var_os("OneDrive") { dirs.push(PathBuf::from(onedrive).join("Pictures")); }
    if let Some(windows) = std::env::var_os("WINDIR") { dirs.push(PathBuf::from(windows).join("Web").join("Wallpaper")); }
    let mut pictures = Vec::new();
    for dir in dirs {
        let mut pending = vec![(dir, 0)];
        while let Some((folder, depth)) = pending.pop() {
            let Ok(entries) = fs::read_dir(folder) else { continue };
            let mut paths: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).collect();
            paths.sort();
            for path in paths {
                if path.is_file() && gallery_mime(&path).is_some() {
                    pictures.push(path.to_string_lossy().into_owned());
                    if pictures.len() == 2 { return pictures; }
                } else if depth < 1 && path.is_dir() { pending.push((path, depth + 1)); }
            }
        }
    }
    pictures
}

fn gallery_mime(path: &std::path::Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"), "jpg" | "jpeg" => Some("image/jpeg"), "gif" => Some("image/gif"), "webp" => Some("image/webp"), "bmp" => Some("image/bmp"), _ => None,
    }
}

#[tauri::command]
async fn read_gallery_image(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use base64::Engine;
        let path = PathBuf::from(path);
        let mime = gallery_mime(&path).ok_or("不支持的图片格式")?;
        let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
        if metadata.len() > 20 * 1024 * 1024 { return Err("图片大于 20 MB".into()); }
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    }).await.map_err(|e| e.to_string())?
}

/// 批量生成相册缩略图（PowerShell System.Drawing，320px JPEG base64）。
/// 失败的条目（如 GDI+ 不支持的 webp）data 返回空串，由前端回退读原图。
#[tauri::command]
async fn read_gallery_thumbnails(paths: Vec<String>) -> Result<Vec<serde_json::Value>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let script = r#"Add-Type -AssemblyName System.Drawing; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $paths = ConvertFrom-Json $env:ISLET_GALLERY_PATHS; $res = @(); foreach ($p in $paths) { try { $img = [System.Drawing.Image]::FromFile($p); $w = 320; $h = [Math]::Max(1, [int]($img.Height * $w / $img.Width)); $bmp = New-Object System.Drawing.Bitmap($w, $h); $g = [System.Drawing.Graphics]::FromImage($bmp); $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic; $g.DrawImage($img, 0, 0, $w, $h); $ms = New-Object System.IO.MemoryStream; $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }; $ep = New-Object System.Drawing.Imaging.EncoderParameters(1); $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter([System.Drawing.Imaging.Encoder]::Quality, [long]80); $bmp.Save($ms, $codec, $ep); $res += @{ path = $p; data = ('data:image/jpeg;base64,' + [Convert]::ToBase64String($ms.ToArray())) }; $g.Dispose(); $bmp.Dispose(); $ms.Dispose(); $img.Dispose() } catch { $res += @{ path = $p; data = '' } } }; ConvertTo-Json -InputObject @($res) -Compress"#;
        let mut command = std::process::Command::new("powershell.exe");
        command.args(["-NoProfile", "-STA", "-NonInteractive", "-Command", script])
            .env("ISLET_GALLERY_PATHS", serde_json::to_string(&paths).unwrap_or_default());
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        let output = command.output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).into_owned()); }
        let result = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if result.is_empty() { return Ok(Vec::new()); }
        let value: serde_json::Value = serde_json::from_str(&result).map_err(|e| e.to_string())?;
        Ok(match value {
            serde_json::Value::Array(items) => items,
            other => vec![other],
        })
    }).await.map_err(|e| e.to_string())?
}

/// 屏幕工作区信息（逻辑像素）
fn screen_metrics(window: &WebviewWindow) -> Option<(f64, f64, f64)> {
    let monitor = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let size = monitor.size();
    Some((size.width as f64 / scale, size.height as f64 / scale, scale))
}

fn screen_origin(window: &WebviewWindow) -> (i32, i32) {
    window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten())
        .map(|m| (m.position().x, m.position().y)).unwrap_or((0, 0))
}

/// 归一化边名与偏移量：offset 为胶囊中心沿该边的坐标（逻辑像素）
fn clamp_offset(edge: &str, offset: f64, screen: (f64, f64), pill: (f64, f64)) -> f64 {
    let (sw, sh) = screen;
    match edge {
        "top" | "bottom" => offset.clamp(pill.0 / 2.0, sw - pill.0 / 2.0),
        _ => offset.clamp(pill.1 / 2.0, sh - pill.1 / 2.0),
    }
}

fn island_surface_pixels(viewport: (f64, f64), horizontal_compact: f64, frame: (f64, f64), scale: f64) -> (i32, i32) {
    (
        (viewport.0.max(horizontal_compact).max(frame.0) * scale).round() as i32,
        (viewport.1.max(DOCK_STRIP_HEIGHT).max(frame.1) * scale).round() as i32,
    )
}

#[cfg(test)]
mod island_surface_tests {
    use super::island_surface_pixels;

    #[test]
    fn surface_stays_fixed_across_panel_pill_and_side_notification() {
        for scale in [1.0, 1.25, 1.5] {
            let panel = (400.0, 216.0);
            let expected = island_surface_pixels(panel, 322.0, panel, scale);
            assert_eq!(expected, island_surface_pixels(panel, 322.0, (322.0, 40.0), scale));
            assert_eq!(expected, island_surface_pixels(panel, 322.0, (112.0, 220.0), scale));
            assert_eq!(expected, island_surface_pixels(panel, 322.0, (220.0, 64.0), scale));
        }
    }

    #[test]
    fn surface_accommodates_a_pill_wider_than_the_panel() {
        assert_eq!(island_surface_pixels((360.0, 196.0), 450.0, (450.0, 40.0), 1.0), (450, 220));
        assert_eq!(island_surface_pixels((360.0, 196.0), 450.0, (360.0, 196.0), 1.0), (450, 220));
    }
}

/// 应用灵动岛布局：按停靠边与展开状态计算窗口尺寸与位置并应用
/// panel 为展开态尺寸（可选，来自前端面板尺寸偏好）；None 时使用默认值
/// gap 为距屏幕边缘的间距（贴边展示为 0，悬浮为 EDGE_MARGIN）
fn apply_layout(
    window: &WebviewWindow,
    edge: &str,
    expanded: bool,
    offset: f64,
    panel: Option<(f64, f64)>,
    surface: Option<(f64, f64)>,
    compact_width: Option<f64>,
    gap: f64,
) -> Result<std::sync::mpsc::Receiver<Result<(), String>>, String> {
    let Some((sw, sh, scale)) = screen_metrics(window) else {
        return Err("无法获取灵动岛所在显示器信息".into());
    };
    let screen = (sw, sh);
    let compact = if edge == "top" || edge == "bottom" {
        (compact_width.unwrap_or(PILL_WIDTH).clamp(80.0, sw), PILL_HEIGHT)
    } else {
        (DOCK_STRIP_WIDTH, DOCK_STRIP_HEIGHT)
    };
    let size = if expanded { panel.unwrap_or((EXPANDED_WIDTH, EXPANDED_HEIGHT)) } else { compact };
    let center = clamp_offset(edge, offset, screen, compact);
    let m = gap;

    let (x, y) = match edge {
        "top" => (center - size.0 / 2.0, m),
        "bottom" => (center - size.0 / 2.0, sh - m - size.1),
        "left" => (m, center - size.1 / 2.0),
        _ => (sw - m - size.0, center - size.1 / 2.0),
    };

    let x = x.clamp(0.0, (sw - size.0).max(0.0));
    let y = y.clamp(0.0, (sh - size.1).max(0.0));

    // 同一次原生调用完成位置和尺寸更新，避免透明窗口在两次更新之间闪现。
    let (origin_x, origin_y) = screen_origin(window);
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let hwnd_value = hwnd.0 as isize;
    let (px, py) = (origin_x + (x * scale).round() as i32, origin_y + (y * scale).round() as i32);
    let (width, height) = ((size.0 * scale).round() as i32, (size.1 * scale).round() as i32);
    let viewport = surface.or(panel).unwrap_or((EXPANDED_WIDTH, EXPANDED_HEIGHT));
    // 覆盖横向胶囊和侧边长条，即使切换停靠边也不必重新调整 WebView 大小。
    let horizontal_compact = compact_width.unwrap_or(PILL_WIDTH).clamp(80.0, sw);
    let (surface_w, surface_h) = island_surface_pixels(viewport, horizontal_compact, size, scale);
    let (child_x, child_y) = match edge {
        "top" => ((width - surface_w) / 2, 0),
        "bottom" => ((width - surface_w) / 2, height - surface_h),
        "left" => (0, (height - surface_h) / 2),
        _ => (width - surface_w, (height - surface_h) / 2),
    };
    // 外层窗口依旧切换实际尺寸；WebView 保持面板大小并由父窗口裁剪。
    let (completed, completion) = std::sync::mpsc::sync_channel(1);
    window.with_webview(move |webview| unsafe {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
        let result = (|| -> windows::core::Result<()> {
            let controller = webview.controller();
            let mut container = HWND::default();
            controller.ParentWindow(&mut container)?;
            let native = HWND(hwnd_value as _);
            let mut current = RECT::default();
            GetWindowRect(native, &mut current)?;
            if current.left != px || current.top != py || current.right - current.left != width || current.bottom - current.top != height {
                SetWindowPos(native, None, px, py, width, height, SWP_NOACTIVATE | SWP_NOZORDER)?;
            }
            let mut old = RECT::default();
            GetClientRect(container, &mut old)?;
            let size_changed = old.right - old.left != surface_w || old.bottom - old.top != surface_h;
            let flags = SWP_NOACTIVATE | SWP_NOZORDER | if size_changed { Default::default() } else { SWP_NOSIZE };
            SetWindowPos(container, None, child_x, child_y, surface_w, surface_h, flags)?;
            if size_changed {
                controller.SetBounds(RECT { left: 0, top: 0, right: surface_w, bottom: surface_h })?;
            }
            Ok(())
        })();
        let result = result.map_err(|error| format!("灵动岛布局更新失败: {error}"));
        if let Err(error) = &result { log::error!("{error}"); }
        let _ = completed.send(result);
    }).map_err(|e| e.to_string())?;
    Ok(completion)
}

/// 在后台等待 UI 线程完成布局，不阻塞窗口消息循环。
async fn wait_for_layout(completion: std::sync::mpsc::Receiver<Result<(), String>>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        completion.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|error| format!("等待灵动岛布局完成失败: {error}"))?
    }).await.map_err(|error| error.to_string())?
}

/// 枚举 Windows 已安装的字体族（包含用户级安装的字体）。
#[tauri::command]
fn list_system_fonts() -> Result<Vec<String>, String> {
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::Graphics::Gdi::{DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW};

    unsafe extern "system" fn collect(font: *const LOGFONTW, _: *const TEXTMETRICW, _: u32, data: LPARAM) -> i32 {
        if font.is_null() { return 1; }
        let face = unsafe { &(*font).lfFaceName };
        let end = face.iter().position(|&c| c == 0).unwrap_or(face.len());
        let name = String::from_utf16_lossy(&face[..end]);
        if !name.is_empty() && !name.starts_with('@') {
            unsafe { &mut *(data.0 as *mut Vec<String>) }.push(name);
        }
        1
    }

    let mut fonts = Vec::<String>::new();
    let mut filter = LOGFONTW::default();
    filter.lfCharSet = DEFAULT_CHARSET;
    unsafe {
        let dc = GetDC(None);
        if dc.0.is_null() { return Err("无法读取系统字体".into()); }
        EnumFontFamiliesExW(dc, &filter, Some(collect), LPARAM(&mut fonts as *mut _ as isize), 0);
        ReleaseDC(None, dc);
    }
    fonts.sort_unstable_by_key(|name| name.to_lowercase());
    fonts.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    Ok(fonts)
}

/// 设置灵动岛布局（展开/收起 + 停靠边 + 沿边偏移 + 可选面板尺寸 + 边缘间距）
#[tauri::command]
async fn set_island_state(
    window: WebviewWindow,
    edge: String,
    expanded: bool,
    offset: f64,
    panel_width: Option<f64>,
    panel_height: Option<f64>,
    surface_width: Option<f64>,
    surface_height: Option<f64>,
    compact_width: Option<f64>,
    edge_gap: Option<f64>,
) -> Result<(), String> {
    let offset = display_island_offset(&window, &edge, offset);
    let completion = apply_layout(
        &window,
        &edge,
        expanded,
        offset,
        panel_width.zip(panel_height),
        surface_width.zip(surface_height),
        compact_width,
        edge_gap.unwrap_or(EDGE_MARGIN),
    )?;
    wait_for_layout(completion).await
}

/// 拖动结束后的吸附计算：返回 {edge, offset}，并应用当前尺寸的布局。
#[tauri::command]
async fn finish_drag(window: WebviewWindow, current_edge: String, edge_gap: Option<f64>, expanded: bool, panel_width: Option<f64>, panel_height: Option<f64>, surface_width: Option<f64>, surface_height: Option<f64>, compact_width: Option<f64>) -> Result<serde_json::Value, String> {
    let Some((sw, sh, scale)) = screen_metrics(&window) else {
        return Err("无法获取屏幕信息".into());
    };
    let Ok(PhysicalPosition { x, y }) = window.outer_position() else {
        return Err("无法获取窗口位置".into());
    };
    let (origin_x, origin_y) = screen_origin(&window);
    let (px, py) = ((x - origin_x) as f64 / scale, (y - origin_y) as f64 / scale);
    let Ok(size) = window.outer_size() else {
        return Err("无法获取窗口尺寸".into());
    };
    let (pw, ph) = (size.width as f64 / scale, size.height as f64 / scale);

    // 到四边的距离
    let d_top = py;
    let d_bottom = sh - (py + ph);
    let d_left = px;
    let d_right = sw - (px + pw);
    let candidates = [
        ("top", d_top),
        ("bottom", d_bottom),
        ("left", d_left),
        ("right", d_right),
    ];
    let nearest = candidates
        .iter()
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .expect("至少存在一条边");

    // 距所有边都太远时保持原边；否则吸附最近边
    let edge = if nearest.1 <= EDGE_SNAP_THRESHOLD {
        nearest.0.to_string()
    } else {
        current_edge
    };
    let compact = if edge == "top" || edge == "bottom" {
        (PILL_WIDTH, PILL_HEIGHT)
    } else {
        (DOCK_STRIP_WIDTH, DOCK_STRIP_HEIGHT)
    };

    // 沿边偏移：取窗口中心在边方向上的投影
    let offset = if edge == "top" || edge == "bottom" {
        px + pw / 2.0
    } else {
        py + ph / 2.0
    };
    let offset = clamp_offset(&edge, offset, (sw, sh), compact);

    // 从偏好文件读取贴边展示设置（前端松手后还会按实时值再应用一次）
    let attached = read_json(&setting_file())
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .map(|v| v["compactStyle"].as_str() == Some("notch") || v["edgeAttached"].as_bool().unwrap_or(false))
        .unwrap_or(false);
    let gap = edge_gap.unwrap_or(if attached { 0.0 } else { EDGE_MARGIN });
    let completion = apply_layout(&window, &edge, expanded, offset, panel_width.zip(panel_height), surface_width.zip(surface_height), compact_width, gap)?;
    log::info!(
        "[drag] finish_drag: edge={edge} offset={offset} pos=({px:.0},{py:.0}) size=({pw:.0},{ph:.0}) dists=(t:{d_top:.0},b:{d_bottom:.0},l:{d_left:.0},r:{d_right:.0})"
    );
    let monitor = window.current_monitor().ok().flatten().and_then(|m| m.name().cloned());
    wait_for_layout(completion).await?;
    Ok(serde_json::json!({ "edge": edge, "offset": offset, "monitor": monitor }))
}

/// 打开设置窗口（隐藏 → 显示并聚焦）
#[tauri::command]
fn open_settings(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    Ok(())
}

/// 返回应用数据根目录（exe 所在目录），供设置页展示
#[tauri::command]
fn get_data_dir() -> Result<String, String> {
    Ok(app_root().to_string_lossy().to_string())
}

/// 屏幕工作区逻辑尺寸（设置页停靠位置滑条需要）
#[tauri::command]
fn get_screen_size(app: AppHandle) -> Result<serde_json::Value, String> {
    let window = app.get_webview_window("main").ok_or("找不到灵动岛窗口")?;
    match screen_metrics(&window) {
        Some((w, h, _)) => Ok(serde_json::json!({ "width": w, "height": h })),
        None => Err("无法获取屏幕信息".into()),
    }
}

#[derive(Serialize)]
struct MonitorChoice { id: String, label: String }

#[tauri::command]
fn list_island_monitors(app: AppHandle) -> Result<Vec<MonitorChoice>, String> {
    use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
    let window = app.get_webview_window("main").ok_or("找不到灵动岛窗口")?;
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    // EDID 包含显示器型号；按硬件实例匹配，避免用枚举顺序推测。
    use std::os::windows::process::CommandExt;
    let script = r#"$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $m=@(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorID | ForEach-Object { [PSCustomObject]@{ instance=$_.InstanceName; name=(-join ($_.UserFriendlyName | Where-Object { $_ -ne 0 } | ForEach-Object { [char]$_ })).Trim() } }); ConvertTo-Json -InputObject $m -Compress"#;
    let edid: Vec<serde_json::Value> = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]).creation_flags(0x08000000).output().ok().filter(|o| o.status.success()).and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
    Ok(monitors.iter().enumerate().filter_map(|(index, monitor)| {
        let id = monitor.name()?.clone();
        let mut device = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let wide = windows::core::HSTRING::from(&id);
        let found = unsafe { EnumDisplayDevicesW(&wide, 0, &mut device, 0).as_bool() };
        let raw = if found { String::from_utf16_lossy(&device.DeviceString).trim_matches(char::from(0)).trim().to_owned() } else { String::new() };
        let device_id = String::from_utf16_lossy(&device.DeviceID).trim_matches(char::from(0)).to_ascii_uppercase();
        let friendly = edid.iter().find_map(|entry| {
            let instance = entry.get("instance")?.as_str()?.to_ascii_uppercase();
            let name = entry.get("name")?.as_str()?.trim();
            if !device_id.is_empty() && !name.is_empty() && (instance.starts_with(&device_id) || device_id.starts_with(&instance)) { Some(name.to_owned()) } else { None }
        }).unwrap_or(raw);
        let label = if friendly.is_empty() { format!("显示器 {}", index + 1) } else { format!("显示器 {} · {}", index + 1, friendly) };
        Some(MonitorChoice { id, label })
    }).collect())
}

#[tauri::command]
fn select_island_monitor(app: AppHandle, name: String) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("找不到灵动岛窗口")?;
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    let monitor = monitors.iter().find(|m| m.name().map(|n| n.as_str()) == Some(name.as_str()))
        .or_else(|| monitors.first()).ok_or("没有可用的显示器")?;
    let position = monitor.position();
    window.set_position(PhysicalPosition::new(position.x + 10, position.y + 10)).map_err(|e| e.to_string())
}

/// 重置灵动岛位置：回到主显示器顶部居中（复用现有布局管线，成功后由前端同步偏好）
#[tauri::command]
async fn reset_island_position(window: WebviewWindow) -> Result<serde_json::Value, String> {
    let primary = window.primary_monitor().map_err(|e| e.to_string())?.ok_or("没有可用的显示器")?;
    let position = primary.position();
    window.set_position(PhysicalPosition::new(position.x + 10, position.y + 10)).map_err(|e| e.to_string())?;
    let (sw, sh, _) = screen_metrics(&window).ok_or("无法获取主显示器信息")?;
    let offset = clamp_offset("top", sw / 2.0, (sw, sh), (PILL_WIDTH, PILL_HEIGHT));
    let completion = apply_layout(&window, "top", false, offset, None, None, None, EDGE_MARGIN)?;
    wait_for_layout(completion).await?;
    let name = primary.name().map(|n| n.to_string()).unwrap_or_default();
    Ok(serde_json::json!({ "edge": "top", "offset": offset, "monitor": name }))
}

/// 显示器看门狗：主窗口所在显示器消失（断连、分辨率/DPI 变化、休眠唤醒后异常）
/// 或窗口完全跑出可见区域时，回退主显示器并限制到可见边界。
/// 仅处理主窗口（多屏副本由 sync_island_displays 管理），同一异常状态只修复一次（去重）。
fn start_display_watchdog(app: AppHandle) {
    std::thread::spawn(move || {
        let mut fixing = false;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let Some(window) = app.get_webview_window("main") else { continue };
            // 托盘手动隐藏时不自动恢复，避免覆盖用户操作
            if app.state::<AppState>().islands_manually_hidden.load(Ordering::SeqCst) { fixing = false; continue; }
            if window.is_visible().unwrap_or(false) == false { fixing = false; continue; }
            let monitors = match window.available_monitors() { Ok(list) => list, Err(_) => continue };
            let current = window.current_monitor().ok().flatten();
            let on_known = match &current {
                Some(cur) => monitors.iter().any(|m| m.name() == cur.name()),
                None => false,
            };
            let mut offscreen = false;
            if let (Some(cur), Ok(pos), Ok(size)) = (&current, window.outer_position(), window.outer_size()) {
                let (mx, my) = (cur.position().x, cur.position().y);
                let (mw, mh) = (cur.size().width as i32, cur.size().height as i32);
                offscreen = pos.x + size.width as i32 <= mx + 8
                    || pos.x >= mx + mw - 8
                    || pos.y + size.height as i32 <= my + 8
                    || pos.y >= my + mh - 8;
            }
            if on_known && !offscreen { fixing = false; continue; }
            if fixing { continue; }
            fixing = true;
            // 回退主显示器，再按偏好边与偏移应用布局（apply_layout 会限制到可见边界）
            if let Some(primary) = window.primary_monitor().ok().flatten() {
                let p = primary.position();
                let _ = window.set_position(PhysicalPosition::new(p.x + 10, p.y + 10));
            }
            let (edge, offset, attached) = read_json(&setting_file()).ok().flatten()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .map(|v| (
                    v["islandEdge"].as_str().unwrap_or("top").to_string(),
                    v["islandOffset"].as_f64().unwrap_or(f64::MAX),
                    v["compactStyle"].as_str() == Some("notch") || v["edgeAttached"].as_bool().unwrap_or(false),
                ))
                .unwrap_or(("top".to_string(), f64::MAX, false));
            let (sw, sh, _) = screen_metrics(&window).unwrap_or((1280.0, 800.0, 1.0));
            let compact = if edge == "top" || edge == "bottom" { (PILL_WIDTH, PILL_HEIGHT) } else { (DOCK_STRIP_WIDTH, DOCK_STRIP_HEIGHT) };
            let offset = if offset == f64::MAX || offset.is_nan() { sw / 2.0 } else { offset };
            let offset = clamp_offset(&edge, offset, (sw, sh), compact);
            let gap = if attached { 0.0 } else { EDGE_MARGIN };
            let Ok(completion) = apply_layout(&window, &edge, false, offset, None, None, None, gap) else { continue };
            let _ = completion.recv_timeout(std::time::Duration::from_secs(5));
            let monitor = window.current_monitor().ok().flatten().and_then(|m| m.name().cloned()).unwrap_or_default();
            let _ = app.emit("island://display-fallback", serde_json::json!({ "edge": edge, "offset": offset, "monitor": monitor }));
            log::info!("[display-watchdog] 窗口所在显示器异常，已回退主显示器：edge={edge} offset={offset}");
        }
    });
}

fn mark_fixed_webview(window: &WebviewWindow) -> Result<(), String> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::SetPropW;
    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    unsafe { SetPropW(hwnd, windows::core::w!("IsletFixedWebView"), Some(HANDLE(1usize as _))) }
        .map_err(|error| error.to_string())
}

fn display_island_offset(window: &WebviewWindow, edge: &str, offset: f64) -> f64 {
    if !window.label().starts_with(DISPLAY_ISLAND_PREFIX) { return offset; }
    let Some(main) = window.app_handle().get_webview_window("main") else { return offset; };
    let Some((main_w, main_h, _)) = screen_metrics(&main) else { return offset; };
    let Some((width, height, _)) = screen_metrics(window) else { return offset; };
    if edge == "left" || edge == "right" {
        offset * height / main_h
    } else {
        offset * width / main_w
    }
}

#[tauri::command]
async fn sync_island_displays(app: AppHandle, enabled: bool, edge: String, offset: f64, compact_width: f64, edge_gap: f64) -> Result<(), String> {
    use std::hash::{Hash, Hasher};
    let main = app.get_webview_window("main").ok_or("找不到灵动岛窗口")?;
    let mut wanted = std::collections::HashSet::new();
    if enabled {
        let monitors = main.available_monitors().map_err(|error| error.to_string())?;
        let primary = main.primary_monitor().ok().flatten();
        let current = main.current_monitor().ok().flatten().or(primary);
        let current_position = current.as_ref().map(|monitor| *monitor.position());
        for monitor in monitors {
            if Some(*monitor.position()) == current_position { continue; }
            let mut id = std::collections::hash_map::DefaultHasher::new();
            if let Some(name) = monitor.name() { name.hash(&mut id); }
            else { (monitor.position().x, monitor.position().y).hash(&mut id); }
            let label = format!("{DISPLAY_ISLAND_PREFIX}{:016x}", id.finish());
            wanted.insert(label.clone());
            if app.get_webview_window(&label).is_some() { continue; }

            let position = monitor.position();
            let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
                .title("Islet 灵岛")
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .maximizable(false)
                .minimizable(false)
                .closable(false)
                .focused(false)
                .visible(false)
                .build().map_err(|error| error.to_string())?;
            let placed = async {
                mark_fixed_webview(&window).map_err(|error| error.to_string())?;
                window.set_position(PhysicalPosition::new(position.x + 10, position.y + 10)).map_err(|error| error.to_string())?;
                let offset = display_island_offset(&window, &edge, offset);
                wait_for_layout(apply_layout(&window, &edge, false, offset, None, None, Some(compact_width), edge_gap)?).await
            }.await;
            if let Err(error) = placed {
                let _ = window.destroy();
                return Err(error);
            }
            if !app.state::<AppState>().islands_manually_hidden.load(Ordering::SeqCst) {
                window.show().map_err(|error| error.to_string())?;
            }
        }
    }
    for (label, window) in app.webview_windows() {
        if label.starts_with(DISPLAY_ISLAND_PREFIX) && !wanted.contains(&label) {
            window.destroy().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// 设置页实时调整岛窗口布局（直接作用于 main 窗口，绕过偏好广播延迟）
#[tauri::command]
async fn apply_island_layout(
    app: AppHandle,
    edge: String,
    expanded: bool,
    offset: f64,
    panel_width: Option<f64>,
    panel_height: Option<f64>,
    compact_width: Option<f64>,
    edge_gap: Option<f64>,
) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let completion = apply_layout(
        &window,
        &edge,
        expanded,
        offset,
        panel_width.zip(panel_height),
        None,
        compact_width,
        edge_gap.unwrap_or(EDGE_MARGIN),
    )?;
    wait_for_layout(completion).await
}

/// 退出应用（托盘菜单与面板设置菜单共用）
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// 重启应用（导入配置后生效用）
#[tauri::command]
fn restart_app(app: AppHandle) {
    app.restart();
}

/// 使用系统「另存为」对话框选择导出路径
#[tauri::command]
async fn choose_save_path(default_name: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let script = r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $dialog = New-Object System.Windows.Forms.SaveFileDialog; try { $dialog.Filter = 'JSON 文件|*.json'; $dialog.FileName = $env:ISLET_SAVE_NAME; if ($dialog.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { ConvertTo-Json -InputObject $dialog.FileName -Compress } } finally { $dialog.Dispose() }"#;
        let mut command = std::process::Command::new("powershell.exe");
        command.args(["-NoProfile", "-STA", "-NonInteractive", "-Command", script])
            .env("ISLET_SAVE_NAME", default_name);
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        let output = command.output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).into_owned()); }
        let result = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if result.is_empty() { return Ok(None); }
        Ok(serde_json::from_str::<String>(&result).ok())
    }).await.map_err(|e| e.to_string())?
}

/// 使用系统文件选择器选择待导入的 JSON 文件
#[tauri::command]
async fn choose_import_file() -> Result<Option<String>, String> {
    Ok(choose_local_files("JSON 文件|*.json", false).await?.into_iter().next())
}

// ---------- 用户数据备份与恢复 ----------

/// 备份类别（按真实数据文件划分）；剪贴板历史仅在内存，不纳入备份
const BACKUP_CATEGORIES: &[&str] = &["preferences", "counters", "transfer", "panels"];
/// 备份文件大小上限：防止误选超大文件导致内存暴涨
const BACKUP_FILE_MAX_BYTES: u64 = 10 * 1024 * 1024;

fn format_epoch_time(secs: u64) -> String {
    // 将秒级时间戳格式化为本地时间字符串（无额外依赖，使用简化格式）
    let days = secs / 86400;
    let rest = secs % 86400;
    // civil-from-days 算法（Howard Hinnant）
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// 从导出文件读取并校验公共结构；返回 (内容, 格式版本, 导出时间文本, 警告)
fn read_backup_file(path: &str) -> Result<(serde_json::Value, u32, String, Vec<String>), String> {
    let metadata = fs::metadata(path).map_err(|e| format!("读取备份文件失败：{e}"))?;
    if metadata.len() > BACKUP_FILE_MAX_BYTES {
        return Err("备份文件超过 10 MB，请确认文件正确".into());
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("读取备份文件失败：{e}"))?;
    let bundle: serde_json::Value = serde_json::from_str(&raw).map_err(|e| format!("备份文件不是有效的 JSON：{e}"))?;
    if bundle.get("app").and_then(|v| v.as_str()) != Some("islet") {
        return Err("不是 Islet 灵岛的备份文件".into());
    }
    let mut warnings = Vec::new();
    let format_version = match bundle.get("formatVersion").and_then(|v| v.as_u64()) {
        Some(2) => 2u32,
        Some(other) => return Err(format!("不支持的备份格式版本：{other}，请升级应用后重试")),
        None => {
            warnings.push("备份文件缺少格式版本标记，按旧版格式（v1）解析".to_string());
            1u32
        }
    };
    let exported_at = match format_version {
        2 => bundle.get("exportedAt").and_then(|v| v.as_str()).unwrap_or("未知时间").to_string(),
        _ => bundle.get("exportedAt").and_then(|v| v.as_u64()).map(format_epoch_time).unwrap_or_else(|| "未知时间".into()),
    };
    Ok((bundle, format_version, exported_at, warnings))
}

/// 备份内的面板数据键白名单（与 load_panel_data 一致）
fn valid_panel_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Serialize)]
struct BackupCategoryInfo {
    key: String,
    label: &'static str,
    /// 条目数量（preferences 为设置项数，panels 为面板数据文件数）
    items: usize,
    available: bool,
}

/// 只读预检：解析并验证备份文件，返回可展示的类别、导出时间、警告；不修改任何数据
#[tauri::command]
fn inspect_import_file(path: String) -> Result<serde_json::Value, String> {
    let (bundle, format_version, exported_at, mut warnings) = read_backup_file(&path)?;
    let version = bundle.get("version").and_then(|v| v.as_str()).unwrap_or("未知").to_string();
    let mut categories = Vec::new();
    let preferences = bundle.get("preferences");
    if let Some(value) = preferences {
        if !value.is_object() { warnings.push("偏好设置数据不是对象，恢复时将被跳过".into()); }
    }
    categories.push(BackupCategoryInfo {
        key: "preferences".into(),
        label: "全部设置（含面板启用与顺序）",
        items: preferences.and_then(|v| v.as_object()).map(|o| o.len()).unwrap_or(0),
        available: preferences.is_some_and(|v| v.is_object()),
    });
    let counters = bundle.get("counters");
    if let Some(value) = counters {
        if !value.is_object() { warnings.push("健康计数数据不是对象，恢复时将被跳过".into()); }
    }
    categories.push(BackupCategoryInfo {
        key: "counters".into(),
        label: "今日健康计数（喝水 / 上厕所 / 咖啡因）",
        items: counters.and_then(|v| v.as_object()).map(|o| o.len()).unwrap_or(0),
        available: counters.is_some_and(|v| v.is_object()),
    });
    let transfer = bundle.get("transfer");
    if let Some(value) = transfer {
        if !value.is_array() { warnings.push("中转站数据不是列表，恢复时将被跳过".into()); }
    }
    categories.push(BackupCategoryInfo {
        key: "transfer".into(),
        label: "中转站路径（仅恢复引用，不包含原文件）",
        items: transfer.and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        available: transfer.is_some_and(|v| v.is_array()),
    });
    let panels = bundle.get("panels");
    let panels_obj = panels.and_then(|v| v.as_object());
    if let Some(_) = panels {
        if panels_obj.is_none() { warnings.push("面板数据不是对象，恢复时将被跳过".into()); }
    }
    if let Some(obj) = panels_obj {
        let invalid = obj.keys().filter(|key| !valid_panel_key(key)).count();
        if invalid > 0 { warnings.push(format!("{invalid} 个面板数据键名无效，恢复时将被跳过")); }
    }
    categories.push(BackupCategoryInfo {
        key: "panels".into(),
        label: "面板数据（倒数日、日程、快速启动、健康历史等）",
        items: panels_obj.map(|o| o.len()).unwrap_or(0),
        available: panels_obj.is_some(),
    });
    Ok(serde_json::json!({
        "app": "islet",
        "version": version,
        "formatVersion": format_version,
        "exportedAt": exported_at,
        "categories": categories,
        "warnings": warnings,
    }))
}

/// 导出所选类别到指定路径；先写临时文件再原子重命名，失败不留半截文件
#[tauri::command]
fn export_user_data(path: String, categories: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    if categories.is_empty() { return Err("至少选择一个要导出的类别".into()); }
    if categories.iter().any(|c| !BACKUP_CATEGORIES.contains(&c.as_str())) {
        return Err("包含未知的备份类别".into());
    }
    if state.backup_busy.swap(true, Ordering::SeqCst) { return Err("已有备份操作在进行中".into()); }
    struct BackupGuard<'a>(&'a AtomicBool);
    impl Drop for BackupGuard<'_> { fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); } }
    let _guard = BackupGuard(&state.backup_busy);

    let parse = |raw: Result<Option<String>, String>| -> serde_json::Value {
        raw.ok().flatten().and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok()).unwrap_or(serde_json::Value::Null)
    };
    let mut bundle = serde_json::json!({
        "app": "islet",
        "version": env!("CARGO_PKG_VERSION"),
        "formatVersion": 2,
        "exportedAt": chrono_now_string(),
    });
    if categories.iter().any(|c| c == "preferences") { bundle["preferences"] = parse(read_json(&setting_file())); }
    if categories.iter().any(|c| c == "counters") { bundle["counters"] = parse(read_json(&data_file())); }
    if categories.iter().any(|c| c == "transfer") { bundle["transfer"] = parse(read_json(&transfer_file())); }
    if categories.iter().any(|c| c == "panels") {
        let mut panels = serde_json::Map::new();
        let dir = app_root().join("data").join("panels");
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") { continue; }
                let Some(key) = path.file_stem().and_then(|s| s.to_str()) else { continue };
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                        panels.insert(key.to_string(), parsed);
                    }
                }
            }
        }
        bundle["panels"] = serde_json::Value::Object(panels);
    }
    let payload = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    // 临时文件 + 重命名：保证目标路径要么是完整备份、要么保持原状
    let temp = PathBuf::from(&path).with_extension("json.tmp");
    fs::write(&temp, &payload).map_err(|e| format!("写入导出文件失败：{e}"))?;
    fs::rename(&temp, &path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("保存导出文件失败：{e}")
    })
}

/// 当前本地时间字符串（无外部时间库，按系统时区偏移计算）
fn chrono_now_string() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let offset = local_utc_offset_secs();
    format_epoch_time(secs + offset as u64)
}

/// 读取本地时区偏移（秒）。std 无此 API，使用 Windows GetTimeZoneInformation。
fn local_utc_offset_secs() -> i32 {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
        let mut tz = TIME_ZONE_INFORMATION::default();
        let result = GetTimeZoneInformation(&mut tz);
        // 返回值：0 未知、1 标准、2 夏令时；Bias 为 UTC = 本地 + Bias（分钟）
        let bias_minutes: i32 = if result == 2 { tz.DaylightBias } else if result == 1 { tz.StandardBias } else { tz.Bias } as i32;
        // 本地秒 = UTC 秒 - Bias*60
        -bias_minutes * 60
    }
    #[cfg(not(windows))]
    { 0 }
}

/// 从备份文件恢复所选类别；整体替换所选类别，未选类别保持原状。
/// 先写入全部目标文件，任一步失败则从恢复前快照回滚；绝不报告未发生的成功。
/// 返回 { restored, categories, restart: true } 供前端提示。
#[tauri::command]
fn import_user_data(path: String, categories: Vec<String>, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    if categories.is_empty() { return Err("至少选择一个要恢复的类别".into()); }
    if categories.iter().any(|c| !BACKUP_CATEGORIES.contains(&c.as_str())) {
        return Err("包含未知的恢复类别".into());
    }
    if state.backup_busy.swap(true, Ordering::SeqCst) { return Err("已有备份操作在进行中".into()); }
    let result = perform_import(&path, &categories);
    state.backup_busy.store(false, Ordering::SeqCst);
    result
}

/// 恢复前快照：记录原始文件内容，失败时按原样回滚
struct ImportSnapshot {
    dir: PathBuf,
    /// 快照文件相对路径 → 原始内容（None 表示原文件不存在）
    files: Vec<(PathBuf, Option<Vec<u8>>)>,
}

impl ImportSnapshot {
    fn create(targets: &[(PathBuf, serde_json::Value)]) -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("islet-import-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
        fs::create_dir_all(&dir).map_err(|e| format!("创建恢复快照目录失败：{e}"))?;
        let mut files = Vec::new();
        for (target, _) in targets {
            let original = if target.exists() {
                Some(fs::read(target).map_err(|e| format!("读取原文件失败：{e}"))?)
            } else {
                None
            };
            files.push((target.clone(), original));
        }
        Ok(ImportSnapshot { dir, files })
    }

    /// 回滚全部目标文件到快照状态；返回失败清单（空表示完全成功）
    fn rollback(&self) -> Vec<String> {
        let mut failures = Vec::new();
        for (target, original) in &self.files {
            let result = match original {
                Some(bytes) => fs::write(target, bytes).map_err(|e| e.to_string()),
                None => {
                    // 原文件不存在：删除恢复过程中新建的文件
                    match fs::remove_file(target) {
                        Ok(()) => Ok(()),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                        Err(e) => Err(e.to_string()),
                    }
                }
            };
            if let Err(error) = result { failures.push(format!("{}：{error}", target.display())); }
        }
        failures
    }

    fn cleanup(&self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn perform_import(path: &str, categories: &[String]) -> Result<serde_json::Value, String> {
    let (bundle, _, _, _) = read_backup_file(path)?;

    // 组装全部写入目标（路径 → 内容），全部成功前不落盘任何文件
    let mut targets: Vec<(PathBuf, serde_json::Value)> = Vec::new();
    let mut restored = 0usize;
    let mut restored_keys: Vec<String> = Vec::new();
    let panels_dir = app_root().join("data").join("panels");

    if categories.iter().any(|c| c == "preferences") {
        let value = bundle.get("preferences").ok_or("备份文件缺少偏好设置数据")?;
        if !value.is_object() { return Err("偏好设置数据无效（不是对象）".into()); }
        targets.push((setting_file(), value.clone()));
        restored += 1;
        restored_keys.push("preferences".into());
    }
    if categories.iter().any(|c| c == "counters") {
        let value = bundle.get("counters").ok_or("备份文件缺少健康计数数据")?;
        if !value.is_object() { return Err("健康计数数据无效（不是对象）".into()); }
        targets.push((data_file(), value.clone()));
        restored += 1;
        restored_keys.push("counters".into());
    }
    if categories.iter().any(|c| c == "transfer") {
        let value = bundle.get("transfer").ok_or("备份文件缺少中转站数据")?;
        if !value.is_array() { return Err("中转站数据无效（不是列表）".into()); }
        targets.push((transfer_file(), value.clone()));
        restored += 1;
        restored_keys.push("transfer".into());
    }
    if categories.iter().any(|c| c == "panels") {
        let panels = bundle.get("panels").and_then(|v| v.as_object()).ok_or("面板数据无效（不是对象）")?;
        let valid: Vec<(&String, &serde_json::Value)> = panels.iter().filter(|(key, _)| valid_panel_key(key)).collect();
        if valid.is_empty() { return Err("面板数据中没有可恢复的条目".into()); }
        // 类别整体替换：先快照现有全部面板文件
        let mut existing: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = fs::read_dir(&panels_dir) {
            for entry in entries.filter_map(Result::ok) {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("json") { existing.push(p); }
            }
        }
        let mut panel_targets: Vec<(PathBuf, serde_json::Value)> = existing.iter().map(|p| (p.clone(), serde_json::Value::Null)).collect();
        for (key, item) in &valid {
            panel_targets.push((panels_dir.join(format!("{key}.json")), (*item).clone()));
        }
        targets.extend(panel_targets);
        restored += valid.len();
        restored_keys.push("panels".into());
    }
    if targets.is_empty() { return Err("没有可恢复的数据".into()); }

    let snapshot = ImportSnapshot::create(&targets)?;
    // 依次写入；任一步失败立即回滚
    let mut write_error: Option<String> = None;
    for (target, value) in &targets {
        if let serde_json::Value::Null = value {
            // Null 表示删除该文件（面板类别整体替换时移除备份中不存在的文件）
            match fs::remove_file(target) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => { write_error = Some(format!("写入 {} 失败：{e}", target.display())); break; }
            }
            continue;
        }
        let payload = match serde_json::to_string_pretty(value) {
            Ok(payload) => payload,
            Err(e) => { write_error = Some(format!("序列化数据失败：{e}")); break; }
        };
        if let Err(e) = fs::write(target, payload) { write_error = Some(format!("写入 {} 失败：{e}", target.display())); break; }
    }
    if let Some(error) = write_error {
        let failures = snapshot.rollback();
        let rollback_note = if failures.is_empty() {
            "已回滚全部更改，原数据未受影响".to_string()
        } else {
            format!("回滚失败 {} 项，快照保留在 {}", failures.len(), snapshot.dir.display())
        };
        if failures.is_empty() { snapshot.cleanup(); }
        return Err(format!("恢复失败：{error}；{rollback_note}"));
    }
    snapshot.cleanup();
    Ok(serde_json::json!({ "restored": restored, "categories": restored_keys }))
}

#[cfg(test)]
mod backup_tests {
    use super::*;

    #[test]
    fn epoch_time_formats_date_and_time() {
        assert_eq!(format_epoch_time(0), "1970-01-01 00:00:00");
        assert_eq!(format_epoch_time(1_800_000_000), "2027-01-15 08:00:00");
    }

    #[test]
    fn panel_key_whitelist_blocks_traversal_and_empty() {
        assert!(valid_panel_key("countdown"));
        assert!(valid_panel_key("health-history"));
        assert!(!valid_panel_key("../preferences"));
        assert!(!valid_panel_key(""));
        assert!(!valid_panel_key("countdown\\x"));
        assert!(!valid_panel_key("a b"));
    }

    #[test]
    fn read_backup_file_rejects_foreign_app_and_bad_json() {
        let dir = std::env::temp_dir().join(format!("islet-backup-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let foreign = dir.join("foreign.json");
        fs::write(&foreign, r#"{"app":"other"}"#).unwrap();
        assert!(read_backup_file(foreign.to_str().unwrap()).is_err());
        let broken = dir.join("broken.json");
        fs::write(&broken, "{not json").unwrap();
        assert!(read_backup_file(broken.to_str().unwrap()).is_err());
        let good = dir.join("good.json");
        fs::write(&good, r#"{"app":"islet","formatVersion":2,"exportedAt":"2026-12-19T10:00:00","preferences":{},"panels":{"countdown":[]}}"#).unwrap();
        let (bundle, version, exported_at, warnings) = read_backup_file(good.to_str().unwrap()).unwrap();
        assert_eq!(version, 2);
        assert_eq!(exported_at, "2026-12-19T10:00:00");
        assert_eq!(bundle["panels"]["countdown"], serde_json::json!([]));
        assert!(warnings.is_empty());
        let legacy = dir.join("legacy.json");
        fs::write(&legacy, r#"{"app":"islet","exportedAt":1800000000,"preferences":{}}"#).unwrap();
        let (_, version, exported_at, warnings) = read_backup_file(legacy.to_str().unwrap()).unwrap();
        assert_eq!(version, 1);
        assert_eq!(exported_at, "2027-01-15 08:00:00");
        assert!(!warnings.is_empty());
        let future = dir.join("future.json");
        fs::write(&future, r#"{"app":"islet","formatVersion":3}"#).unwrap();
        assert!(read_backup_file(future.to_str().unwrap()).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[tauri::command]
fn set_island_visible(window: WebviewWindow, visible: bool) -> Result<(), String> {
    if visible { window.show() } else { window.hide() }.map_err(|e| e.to_string())
}

#[tauri::command]
fn set_all_islands_visible(app: AppHandle, visible: bool) {
    app.state::<AppState>().islands_manually_hidden.store(!visible, Ordering::SeqCst);
    let _ = app.emit(if visible { "island://manual-show" } else { "island://manual-hide" }, ());
    for (label, window) in app.webview_windows() {
        if label == "main" || label.starts_with(DISPLAY_ISLAND_PREFIX) {
            let _ = set_island_visible(window, visible);
        }
    }
}

#[tauri::command]
fn islands_manually_hidden(state: State<'_, AppState>) -> bool {
    state.islands_manually_hidden.load(Ordering::SeqCst)
}

#[tauri::command]
fn restore_hotkey_available(state: State<'_, AppState>) -> bool {
    state.restore_hotkey.load(Ordering::SeqCst)
}



/// 注册当前配置的全部热键，更新状态并广播；返回注册成功的 id 列表
fn register_hotkey_specs(app: &AppHandle) -> Vec<i32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, HOT_KEY_MODIFIERS};
    let state = app.state::<AppState>();
    let specs = state.hotkeys.lock().unwrap().clone();
    let mut status = std::collections::HashMap::new();
    let mut ids = Vec::new();
    for (index, spec) in specs.iter().enumerate() {
        let id = index as i32 + 1;
        let ok = unsafe { RegisterHotKey(None, id, HOT_KEY_MODIFIERS(spec.mods), spec.vk) }.is_ok();
        if ok { ids.push(id); }
        status.insert(spec.action.clone(), ok);
    }
    *state.hotkey_status.lock().unwrap() = status.clone();
    state.restore_hotkey.store(status.get("toggle").copied().unwrap_or(false), Ordering::SeqCst);
    let _ = app.emit("island://hotkey-status", serde_json::json!(status));
    ids
}

fn parse_hotkey(item: &HotkeyInput) -> Option<HotkeySpec> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN};
    // 至少需要一个可脱离应用生效的修饰键
    if !item.ctrl && !item.alt && !item.meta { return None; }
    let mut mods = MOD_NOREPEAT;
    if item.ctrl { mods = mods | MOD_CONTROL; }
    if item.alt { mods = mods | MOD_ALT; }
    if item.shift { mods = mods | MOD_SHIFT; }
    if item.meta { mods = mods | MOD_WIN; }
    let key = item.key.trim().to_ascii_uppercase();
    let bytes = key.as_bytes();
    let vk = if bytes.len() == 1 && bytes[0].is_ascii_uppercase() {
        bytes[0] as u32
    } else if bytes.len() == 1 && bytes[0].is_ascii_digit() {
        bytes[0] as u32
    } else if key == "SPACE" {
        0x20
    } else if key.len() >= 2 && key.starts_with('F') {
        match key[1..].parse::<u32>() {
            Ok(number) if (1..=24).contains(&number) => 0x70 + number - 1,
            _ => return None,
        }
    } else {
        return None;
    };
    Some(HotkeySpec { action: item.action.clone(), mods: mods.0, vk })
}

/// 全局热键服务：按偏好注册（默认含 Ctrl+Alt+I 显示/隐藏），收到重载消息后注销并重注册。
fn start_hotkey_service(app: AppHandle) {
    const WM_APP_RELOAD: u32 = 0x8001; // WM_APP + 1
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
        use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
        let state = app.state::<AppState>();
        state.hotkey_thread.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mut ids: Vec<i32> = register_hotkey_specs(&app);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_HOTKEY {
                let index = message.wParam.0 as i32 - 1;
                let specs = state.hotkeys.lock().unwrap().clone();
                if let Some(spec) = specs.get(index as usize) {
                    match spec.action.as_str() {
                        "toggle" => {
                            let visible = app.get_webview_window("main").map(|window| window.is_visible().unwrap_or(false)).unwrap_or(false);
                            set_all_islands_visible(app.clone(), !visible);
                        }
                        "settings" => {
                            if let Some(window) = app.get_webview_window("settings") {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                        _ => {}
                    }
                }
            } else if message.message == WM_APP_RELOAD {
                for id in &ids {
                    let _ = UnregisterHotKey(None, *id);
                }
                ids = register_hotkey_specs(&app);
            }
        }
        for id in &ids {
            let _ = UnregisterHotKey(None, *id);
        }
    });
}

/// 通知热键线程按最新配置重注册
fn post_hotkey_reload(app: &AppHandle) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
    let thread_id = app.state::<AppState>().hotkey_thread.load(Ordering::SeqCst);
    if thread_id == 0 { return; }
    unsafe {
        for _ in 0..10 {
            if PostThreadMessageW(thread_id, 0x8001, WPARAM(1), LPARAM(0)).is_ok() { return; }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    log::warn!("热键重载消息发送失败");
}

#[tauri::command]
fn set_global_hotkeys(app: AppHandle, hotkeys: Vec<HotkeyInput>) -> Result<usize, String> {
    let specs: Vec<HotkeySpec> = hotkeys.iter().filter_map(parse_hotkey).collect();
    let count = specs.len();
    app.state::<AppState>().hotkeys.lock().unwrap().clone_from(&specs);
    post_hotkey_reload(&app);
    Ok(count)
}

#[tauri::command]
fn get_hotkey_status(state: State<'_, AppState>) -> serde_json::Value {
    let status = state.hotkey_status.lock().unwrap().clone();
    serde_json::json!(status)
}

#[tauri::command]
fn is_foreground_fullscreen(window: WebviewWindow) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetShellWindow, GetWindowRect, IsWindowVisible};
    let Some(monitor) = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten()) else { return false };
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.0.is_null() || foreground == unsafe { GetShellWindow() } || !unsafe { IsWindowVisible(foreground).as_bool() } { return false; }
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(foreground, &mut rect) }.is_err() { return false; }
    let p = monitor.position();
    let size = monitor.size();
    rect.left <= p.x && rect.top <= p.y && rect.right >= p.x + size.width as i32 && rect.bottom >= p.y + size.height as i32
}

#[tauri::command]
fn get_window_display_context(window: WebviewWindow) -> (bool, bool) {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, IsZoomed};

    struct Search { monitor: RECT, found: bool, own_pid: u32 }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let search = unsafe { &mut *(data.0 as *mut Search) };
        if !unsafe { IsWindowVisible(hwnd).as_bool() && IsZoomed(hwnd).as_bool() } { return BOOL(1); }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)); }
        if pid == search.own_pid { return BOOL(1); }
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok()
            && rect.left < search.monitor.right && rect.right > search.monitor.left
            && rect.top < search.monitor.bottom && rect.bottom > search.monitor.top {
            search.found = true;
            return BOOL(0);
        }
        BOOL(1)
    }

    let exclusive = unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN);
    let Some(monitor) = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten()) else { return (false, exclusive) };
    let p = monitor.position();
    let size = monitor.size();
    let mut search = Search { monitor: RECT { left: p.x, top: p.y, right: p.x + size.width as i32, bottom: p.y + size.height as i32 }, found: false, own_pid: std::process::id() };
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut _ as isize)) };
    (search.found, exclusive)
}

/// 发起系统级文件拖拽：从面板把暂存文件拖出到资源管理器等目标应用
/// 阻塞到拖拽结束（模态循环），因此放在异步命令的工作线程 + 主线程调度中执行
#[tauri::command]
async fn start_files_drag(
    app: AppHandle,
    window: tauri::Window,
    paths: Vec<String>,
) -> Result<(), String> {
    use std::sync::mpsc;

    if paths.is_empty() {
        return Err("没有可拖拽的文件".into());
    }

    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    app.run_on_main_thread(move || {
        // DragItem 含非 Send 的数据提供者 trait，只能在主线程闭包内构造
        let item = drag::DragItem::Files(paths.iter().map(PathBuf::from).collect());
        // 拖拽光标预览图：应用图标（WIC 可解码的 PNG）
        let image = drag::Image::Raw(include_bytes!("../icons/32x32.png").to_vec());
        let result = drag::start_drag(&window, item, image, |_, _| {}, drag::Options::default())
            .map(|_| ())
            .map_err(|e| e.to_string());
        let _ = tx.send(result);
    })
    .map_err(|e| e.to_string())?;

    rx.recv().map_err(|e| e.to_string())?
}

/// 将文件或文件夹作为文件列表写入 Windows 剪贴板，可直接在资源管理器粘贴。
#[tauri::command]
async fn copy_transfer_files(paths: Vec<String>) -> Result<(), String> {
    if paths.is_empty() { return Err("没有可复制的文件".into()); }
    if paths.iter().any(|path| !PathBuf::from(path).exists()) { return Err("原文件不存在，请检查后重试".into()); }
    let json = serde_json::to_string(&paths).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        use std::os::windows::process::CommandExt;
        let script = r#"$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Windows.Forms; $items = [System.Collections.Specialized.StringCollection]::new(); foreach ($path in (ConvertFrom-Json -InputObject $env:ISLET_COPY_FILES)) { [void]$items.Add([string]$path) }; [System.Windows.Forms.Clipboard]::SetFileDropList($items)"#;
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-STA", "-NonInteractive", "-Command", script])
            .env("ISLET_COPY_FILES", json)
            .creation_flags(0x08000000)
            .output().map_err(|e| e.to_string())?;
        if output.status.success() { Ok(()) } else { Err("无法写入系统剪贴板，请重试".into()) }
    }).await.map_err(|e| e.to_string())?
}

// ---------- SMTC（Windows 系统媒体控制） ----------

#[derive(Serialize)]
struct MediaStateOut {
    title: String,
    artist: String,
    position_secs: f64,
    duration_secs: f64,
    playing: bool,
    player: String,
    can_play: bool,
    can_pause: bool,
    can_next: bool,
    can_prev: bool,
    can_seek: bool,
    title_only: bool,
    netease_track_id: Option<String>,
}

fn select_media_session(manager: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager) -> Result<windows::Media::Control::GlobalSystemMediaTransportControlsSession, String> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus;
    let current = manager.GetCurrentSession().ok();
    if let Some(session) = &current {
        if session.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) {
            return Ok(session.clone());
        }
    }
    if let Ok(sessions) = manager.GetSessions() {
        for session in sessions {
            if session.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing) {
                return Ok(session);
            }
        }
    }
    current.ok_or_else(|| "无活动媒体会话".to_string())
}

/// 读取当前系统媒体会话状态；无播放会话时返回 None
#[tauri::command]
async fn get_media_state() -> Result<Option<MediaStateOut>, String> {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
        GlobalSystemMediaTransportControlsSessionManager,
    };

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .await
        .map_err(|e| e.to_string())?;
    let Ok(session) = select_media_session(&manager) else {
        return tauri::async_runtime::spawn_blocking(|| {
            use std::os::windows::process::CommandExt;
            let output = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Process cloudmusic -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -match ' - ' } | Select-Object -First 1 -ExpandProperty MainWindowTitle"])
                .creation_flags(0x08000000).output().map_err(|e| e.to_string())?;
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let Some((title, artist)) = text.split_once(" - ") else { return Ok(None) };
            Ok(Some(MediaStateOut { title: title.trim().to_string(), artist: artist.trim().to_string(), player: "网易云音乐 · 窗口标题".into(), position_secs: 0.0, duration_secs: 0.0, playing: false, can_play: false, can_pause: false, can_next: false, can_prev: false, can_seek: false, title_only: true, netease_track_id: None }))
        }).await.map_err(|e| e.to_string())?;
    };

    let playback = session.GetPlaybackInfo().map_err(|e| e.to_string())?;
    let controls = playback.Controls().map_err(|e| e.to_string())?;
    let player = session.SourceAppUserModelId().map(|id| id.to_string()).unwrap_or_default();
    let playing = playback.PlaybackStatus().map_err(|e| e.to_string())?
        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let timeline = session.GetTimelineProperties().map_err(|e| e.to_string())?;
    let mut position_secs = timeline.Position().map_err(|e| e.to_string())?.Duration as f64 / 1e7;
    let mut duration_secs = timeline.EndTime().map_err(|e| e.to_string())?.Duration as f64 / 1e7;

    let props = session
        .TryGetMediaPropertiesAsync()
        .map_err(|e| e.to_string())?
        .await
        .map_err(|e| e.to_string())?;
    let title = props.Title().map_err(|e| e.to_string())?.to_string();
    let artist = props.Artist().map_err(|e| e.to_string())?.to_string();
    let mut netease_track_id = None;
    if duration_secs <= 0.0 && player.to_ascii_lowercase().ends_with("cloudmusic.exe") {
        let expected_title = title.clone();
        if let Ok(Some((position, duration, id))) = tauri::async_runtime::spawn_blocking(move || netease_timeline::timeline(&expected_title, playing)).await {
            position_secs = position;
            duration_secs = duration;
            netease_track_id = Some(id);
        }
    }

    Ok(Some(MediaStateOut { title, artist, position_secs, duration_secs, playing, player,
        can_play: controls.IsPlayEnabled().unwrap_or(false), can_pause: controls.IsPauseEnabled().unwrap_or(false),
        can_next: controls.IsNextEnabled().unwrap_or(false), can_prev: controls.IsPreviousEnabled().unwrap_or(false),
        can_seek: controls.IsPlaybackPositionEnabled().unwrap_or(false), title_only: false, netease_track_id }))
}

#[tauri::command]
async fn media_seek(position_secs: f64) -> Result<(), String> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    if !position_secs.is_finite() || position_secs < 0.0 || position_secs > i64::MAX as f64 / 1e7 {
        return Err("无效的播放位置".into());
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?;
    let session = select_media_session(&manager)?;
    let controls = session.GetPlaybackInfo().map_err(|e| e.to_string())?.Controls().map_err(|e| e.to_string())?;
    if !controls.IsPlaybackPositionEnabled().unwrap_or(false) {
        return Err("当前播放器不支持后台调整进度".into());
    }
    let timeline = session.GetTimelineProperties().map_err(|e| e.to_string())?;
    let min = timeline.MinSeekTime().map_err(|e| e.to_string())?.Duration;
    let max = timeline.MaxSeekTime().map_err(|e| e.to_string())?.Duration;
    if max <= min { return Err("播放器未提供可调整的进度范围".into()); }
    let requested = ((position_secs * 1e7).round() as i64).clamp(min, max);
    let accepted = session.TryChangePlaybackPositionAsync(requested).map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?;
    if accepted { Ok(()) } else { Err("播放器未接受进度调整".into()) }
}

/// 按已验证的网易云歌曲 ID 获取带时间戳的歌词。
#[tauri::command]
async fn get_netease_lyrics(track_id: String) -> Result<Option<String>, String> {
    if track_id.is_empty() || track_id.len() > 32 || !track_id.bytes().all(|b| b.is_ascii_digit()) { return Err("无效的歌曲 ID".into()); }
    let url = format!("https://music.163.com/api/song/lyric?id={track_id}&lv=-1");
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(8)).user_agent("Mozilla/5.0").build().map_err(|e| e.to_string())?;
    let response = client.get(url).send().await.map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?;
    if response.content_length().is_some_and(|size| size > 1_000_000) { return Err("歌词数据过大".into()); }
    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > 1_000_000 { return Err("歌词数据过大".into()); }
    let data: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(data.get("lrc").and_then(|lrc| lrc.get("lyric")).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(str::to_string))
}

/// 读取当前媒体会话的专辑封面，返回 data URL；无封面时返回 None
#[tauri::command]
async fn get_media_thumbnail() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        use base64::Engine as _;
        use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
        use windows::Storage::Streams::DataReader;

        let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let Ok(session) = select_media_session(&manager) else {
            return Ok(None);
        };
        let props = session
            .TryGetMediaPropertiesAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let Ok(thumbnail) = props.Thumbnail() else {
            return Ok(None);
        };

        // 打开缩略图只读流并读出全部字节
        let stream = thumbnail
            .OpenReadAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let content_type = stream
            .ContentType()
            .map(|c| c.to_string())
            .unwrap_or_default();
        // 部分播放器返回以逗号分隔的 MIME 列表，data URL 只能使用一个 MIME 类型。
        let content_type = content_type.split(',').next().unwrap_or("").trim().to_ascii_lowercase();
        let size = stream.Size().map_err(|e| e.to_string())?;
        if size == 0 {
            return Ok(None);
        }

        let input = stream.GetInputStreamAt(0).map_err(|e| e.to_string())?;
        let reader = DataReader::CreateDataReader(&input).map_err(|e| e.to_string())?;
        let loaded: u32 = reader
            .LoadAsync(size as u32)
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;

        let mut buf = vec![0u8; loaded as usize];
        reader.ReadBytes(&mut buf).map_err(|e| e.to_string())?;
        let content_type = if buf.starts_with(&[0xff, 0xd8, 0xff]) { "image/jpeg" }
            else if buf.starts_with(b"\x89PNG\r\n\x1a\n") { "image/png" }
            else if buf.starts_with(b"GIF8") { "image/gif" }
            else if buf.starts_with(b"RIFF") && buf.get(8..12) == Some(b"WEBP") { "image/webp" }
            else if matches!(content_type.as_str(), "image/jpeg" | "image/png" | "image/gif" | "image/webp") { content_type.as_str() }
            else { return Ok(None) };

        Ok(Some(format!(
            "data:{content_type};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(buf)
        )))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 媒体控制：play / pause / next / prev
#[tauri::command]
async fn media_control(action: String) -> Result<(), String> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;

    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .await
        .map_err(|e| e.to_string())?;
    let Ok(session) = select_media_session(&manager) else {
        return Err("无活动媒体会话".to_string());
    };
    let accepted = match action.as_str() {
        "play" => session.TryPlayAsync().map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?,
        "pause" => session.TryPauseAsync().map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?,
        "next" => session.TrySkipNextAsync().map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?,
        "prev" => session.TrySkipPreviousAsync().map_err(|e| e.to_string())?.await.map_err(|e| e.to_string())?,
        _ => return Err(format!("未知操作：{action}")),
    };
    if accepted { Ok(()) } else { Err("播放器未接受此操作".into()) }
}

// ---------- 剪贴板 ----------

/// 启动剪贴板监听线程（800ms 轮询去重），新内容通过 clipboard://new 事件推送
#[tauri::command]
fn start_clipboard_monitor(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.clipboard_started.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let Ok(mut clip) = arboard::Clipboard::new() else {
            log::error!("剪贴板初始化失败");
            handle.state::<AppState>().clipboard_started.store(false, Ordering::SeqCst);
            let _ = handle.emit("clipboard://error", "剪贴板监听初始化失败");
            return;
        };
        let mut last = String::new();
        loop {
            if !handle.state::<AppState>().clipboard_enabled.load(Ordering::SeqCst) {
                // 暂停期间不接收新记录；保留去重基线，恢复后未变化的剪贴板内容不重复入库
                std::thread::sleep(std::time::Duration::from_millis(800));
                continue;
            }
            if let Ok(text) = clip.get_text() {
                if !text.trim().is_empty() && text != last {
                    last = text.clone();
                    let _ = handle.emit("clipboard://new", text);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
    });
    Ok(())
}

#[tauri::command]
fn set_clipboard_monitor_enabled(enabled: bool, state: State<'_, AppState>) {
    state.clipboard_enabled.store(enabled, Ordering::SeqCst);
}

/// 将文本写入系统剪贴板
#[tauri::command]
fn write_clipboard(text: String) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text))
        .map_err(|e| e.to_string())
}

// ---------- 系统事件监听（通知中心数据源） ----------

/// 输入法中/英文切换监听：轮询前台窗口默认 IME 窗口的转换模式（NATIVE 位 = 中文）
fn ime_monitor(app: AppHandle) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SendMessageW, WM_IME_CONTROL,
    };
    const IMC_GETCONVERSIONMODE: usize = 0x0001;

    let mut last = -1i32;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_invalid() {
                continue;
            }
            let ime_wnd = ImmGetDefaultIMEWnd(fg);
            if ime_wnd.is_invalid() {
                continue;
            }
            let mode =
                SendMessageW(
                    ime_wnd,
                    WM_IME_CONTROL,
                    Some(WPARAM(IMC_GETCONVERSIONMODE)),
                    Some(LPARAM(0)),
                )
                .0;
            let chinese = (mode & 1) == 1; // IME_CMODE_NATIVE
            let cur = chinese as i32;
            if last != -1 && cur != last {
                let _ = app.emit("system://ime", chinese);
            }
            last = cur;
        }
    }
}

/// 网络连接状态监听：轮询 WinRT 网络列表管理器的互联网连接级别
fn network_monitor(app: AppHandle) {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};

    let mut last = -1i32;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let connected = NetworkInformation::GetInternetConnectionProfile()
            .map(|p| p.GetNetworkConnectivityLevel() == Ok(NetworkConnectivityLevel::InternetAccess))
            .unwrap_or(false);
        let cur = connected as i32;
        if last != -1 && cur != last {
            let _ = app.emit("system://network", connected);
        }
        last = cur;
    }
}

/// 电池状态监听：电源接通/切换电池、低电量（≤20% 且放电）、充电完成
fn battery_monitor(app: AppHandle) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    let mut last_ac = -1i32;
    let mut last_low = false;
    let mut last_full = false;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(10));
        let mut ps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut ps) }.is_err() {
            continue;
        }
        let ac = if ps.ACLineStatus == 1 { 1i32 } else { 0i32 };
        let pct = ps.BatteryLifePercent; // 0-100，255 未知
        let known = pct != 255;
        let pct_val: i32 = if known { pct as i32 } else { -1 };

        if last_ac != -1 && ac != last_ac {
            let _ = app.emit(
                "system://battery",
                serde_json::json!({ "kind": if ac == 1 { "ac" } else { "battery" }, "pct": pct_val }),
            );
        }
        let low = known && ac == 0 && pct <= 20;
        if low && !last_low {
            let _ = app.emit(
                "system://battery",
                serde_json::json!({ "kind": "low", "pct": pct_val }),
            );
        }
        let full = known && ac == 1 && pct == 100;
        if full && !last_full {
            let _ = app.emit(
                "system://battery",
                serde_json::json!({ "kind": "full", "pct": 100 }),
            );
        }
        last_ac = ac;
        last_low = low;
        last_full = full;
    }
}

/// 系统音量监听：轮询默认输出设备主音量与静音状态（变化时推送）
fn volume_monitor(app: AppHandle) {
    use windows::Win32::Media::Audio::{
        Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator,
        eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let enumerator_result: Result<IMMDeviceEnumerator, windows::core::Error> =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
    let Ok(enumerator) = enumerator_result else {
        return;
    };
    let mut last = -1i32;
    let mut last_mute = -1i32;
    let mut last_device = String::new();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let Ok(device) = (unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }) else {
            last = -1;
            last_device.clear();
            continue;
        };
        let Ok(id_ptr) = (unsafe { device.GetId() }) else { continue };
        let id = unsafe { id_ptr.to_string().unwrap_or_default() };
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(id_ptr.0.cast())) };
        if last_device != id { last_device = id; last = -1; }
        let Ok(volume) = (unsafe { device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }) else { continue };
        let Ok(v) = (unsafe { volume.GetMasterVolumeLevelScalar() }) else {
            continue;
        };
        let Ok(m) = (unsafe { volume.GetMute() }) else {
            continue;
        };
        let pct = (v * 100.0).round() as i32;
        let mute = m.as_bool() as i32;
        if last != -1 && (pct != last || mute != last_mute) {
            let _ = app.emit(
                "system://volume",
                serde_json::json!({ "pct": pct, "mute": mute == 1 }),
            );
        }
        last = pct;
        last_mute = mute;
    }
}

/// 监听键盘锁定键的开关状态，仅在变化时发送事件。
fn keyboard_monitor(app: AppHandle) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_NUMLOCK};
    let mut previous: Option<(bool, bool)> = None;
    loop {
        let state = unsafe { ((GetKeyState(VK_CAPITAL.0 as i32) & 1) != 0, (GetKeyState(VK_NUMLOCK.0 as i32) & 1) != 0) };
        if let Some(old) = previous {
            if old.0 != state.0 { let _ = app.emit("system://caps-lock", state.0); }
            if old.1 != state.1 { let _ = app.emit("system://num-lock", state.1); }
        }
        previous = Some(state);
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}

/// 启动全部系统事件监听线程
fn start_system_monitors(app: AppHandle) {
    let keyboard_app = app.clone();
    std::thread::spawn(move || keyboard_monitor(keyboard_app));
    let ime_app = app.clone();
    std::thread::spawn(move || ime_monitor(ime_app));
    let net_app = app.clone();
    std::thread::spawn(move || network_monitor(net_app));
    let bat_app = app.clone();
    std::thread::spawn(move || battery_monitor(bat_app));
    let vol_app = app.clone();
    std::thread::spawn(move || volume_monitor(vol_app));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    ensure_single_instance();
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(AppState {
            updating: AtomicBool::new(false),
            downloaded_update: std::sync::Mutex::new(None),
            clipboard_started: AtomicBool::new(false),
            clipboard_enabled: AtomicBool::new(false),
            backup_busy: AtomicBool::new(false),
            system: std::sync::Mutex::new(sysinfo::System::new()),
            restore_hotkey: AtomicBool::new(false),
            islands_manually_hidden: AtomicBool::new(false),
            hotkeys: std::sync::Mutex::new(Vec::new()),
            hotkey_status: std::sync::Mutex::new(std::collections::HashMap::new()),
            hotkey_thread: std::sync::atomic::AtomicU32::new(0),
            net: std::sync::Mutex::new((
                sysinfo::Networks::new(),
                std::time::Instant::now(),
                0,
                0,
                false,
            )),
        })
        .invoke_handler(tauri::generate_handler![
            check_update,
            install_downloaded_update,
            list_system_fonts,
            set_island_state,
            finish_drag,
            open_settings,
            get_data_dir,
            get_screen_size,
            list_island_monitors,
            select_island_monitor,
            sync_island_displays,
            apply_island_layout,
            get_media_thumbnail,
            get_netease_lyrics,
            quit_app,
            set_island_visible,
            set_all_islands_visible,
            islands_manually_hidden,
            restore_hotkey_available,
            set_global_hotkeys,
            get_hotkey_status,
            is_foreground_fullscreen,
            media_seek,
            get_window_display_context,
            get_media_state,
            media_control,
            start_clipboard_monitor,
            set_clipboard_monitor_enabled,
            write_clipboard,
            load_preferences,
            save_preferences,
            load_counters,
            save_counters,
            load_transfer,
            save_transfer,
            inspect_transfer_paths,
            start_files_drag,
            copy_transfer_files,
            get_system_stats,
            get_network_speed,
            get_network_connection,
            get_power_state,
            get_output_devices,
            set_output_device,
            get_output_volume,
            set_output_volume,
            get_disks,
            get_system_info,
            load_panel_data,
            save_panel_data,
            launch_path,
            lock_workstation,
            get_gpu_info,
            pick_screen_color,
            get_launch_icon,
            choose_gallery_images,
            choose_quickstart_file,
            default_gallery_images,
            read_gallery_image,
            read_gallery_thumbnails,
            choose_import_file,
            choose_save_path,
            inspect_import_file,
            export_user_data,
            import_user_data,
            reset_island_position,
            restart_app,
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // 主窗口：按偏好停靠（默认顶部居中）
            let window = app
                .get_webview_window("main")
                .expect("main window must exist");
            mark_fixed_webview(&window)?;
            let mut edge = "top".to_string();
            let mut offset = f64::MAX;
            let mut edge_attached = false;
            if let Ok(Some(raw)) = read_json(&setting_file()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    edge = v["islandEdge"].as_str().unwrap_or("top").to_string();
                    offset = v["islandOffset"].as_f64().unwrap_or(f64::MAX);
                    edge_attached = v["compactStyle"].as_str() == Some("notch") || v["edgeAttached"].as_bool().unwrap_or(false);
                }
            }
            let initial_gap = if edge_attached { 0.0 } else { EDGE_MARGIN };
            let initial_offset = if offset == f64::MAX {
                let (sw, _, _) = screen_metrics(&window).unwrap_or((1280.0, 800.0, 1.0));
                sw / 2.0
            } else {
                offset
            };
            apply_layout(&window, &edge, false, initial_offset, None, None, None, initial_gap)?;

            // 启动系统事件监听（输入法/网络/电池，通知中心数据源）
            start_system_monitors(app.handle().clone());
            start_hotkey_service(app.handle().clone());
            // 显示器异常看门狗（断连/分辨率/DPI 变化/唤醒后回退主屏）
            start_display_watchdog(app.handle().clone());

            // 系统托盘：提供退出入口（无边框窗口没有标题栏关闭按钮）
            let quit = MenuItem::with_id(app, "quit", "退出 Islet 灵岛", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "显示灵动岛", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "打开设置", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &settings, &quit])?;
            TrayIconBuilder::new()
                .icon(
                    app.default_window_icon()
                        .expect("default window icon must exist")
                        .clone(),
                )
                .tooltip("Islet 灵岛")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| {
                    if event.id() == "quit" {
                        app.exit(0);
                    } else if event.id() == "show" {
                        set_all_islands_visible(app.clone(), true);
                    } else if event.id() == "settings" {
                        let _ = open_settings(app.clone());
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            // 设置窗口点关闭时隐藏到托盘，不销毁
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "settings" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
