//! Read-only NetEase 3.x timeline compatibility adapter.
//! Pattern and structure offsets adapted from AF-Media-Bar (MIT), see LICENSE-AF-MEDIA-BAR.
use std::{ffi::c_void, path::PathBuf, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    fn ReadProcessMemory(process: *mut c_void, address: *const c_void, buffer: *mut c_void, size: usize, read: *mut usize) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}
#[repr(C)]
struct ModuleInfo { base: *mut c_void, size: u32, entry: *mut c_void }
#[link(name = "psapi")]
unsafe extern "system" {
    fn EnumProcessModulesEx(process: *mut c_void, modules: *mut *mut c_void, size: u32, needed: *mut u32, filter: u32) -> i32;
    fn GetModuleBaseNameW(process: *mut c_void, module: *mut c_void, name: *mut u16, size: u32) -> u32;
    fn GetModuleInformation(process: *mut c_void, module: *mut c_void, info: *mut ModuleInfo, size: u32) -> i32;
}
struct Process(*mut c_void);
impl Drop for Process { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
impl Process {
    fn open(pid: u32) -> Option<Self> { let h = unsafe { OpenProcess(0x410, 0, pid) }; (!h.is_null()).then_some(Self(h)) }
    fn read(&self, addr: usize, len: usize) -> Option<Vec<u8>> {
        let mut bytes = vec![0u8; len]; let mut read = 0;
        let ok = unsafe { ReadProcessMemory(self.0, addr as *const c_void, bytes.as_mut_ptr().cast(), len, &mut read) };
        (ok != 0 && read == len).then_some(bytes)
    }
    fn u64(&self, addr: usize) -> Option<u64> { Some(u64::from_le_bytes(self.read(addr, 8)?.try_into().ok()?)) }
    fn i32(&self, addr: usize) -> Option<i32> { Some(i32::from_le_bytes(self.read(addr, 4)?.try_into().ok()?)) }
    fn f64(&self, addr: usize) -> Option<f64> { Some(f64::from_le_bytes(self.read(addr, 8)?.try_into().ok()?)) }
    fn module(&self) -> Option<(usize, usize)> {
        let mut modules = [std::ptr::null_mut(); 1024]; let mut needed = 0;
        if unsafe { EnumProcessModulesEx(self.0, modules.as_mut_ptr(), std::mem::size_of_val(&modules) as u32, &mut needed, 3) } == 0 { return None }
        for module in modules.iter().take((needed as usize / std::mem::size_of::<*mut c_void>()).min(modules.len())) {
            let mut name = [0u16; 260]; let len = unsafe { GetModuleBaseNameW(self.0, *module, name.as_mut_ptr(), name.len() as u32) } as usize;
            if !String::from_utf16_lossy(&name[..len]).eq_ignore_ascii_case("cloudmusic.dll") { continue }
            let mut info = ModuleInfo { base: std::ptr::null_mut(), size: 0, entry: std::ptr::null_mut() };
            if unsafe { GetModuleInformation(self.0, *module, &mut info, std::mem::size_of::<ModuleInfo>() as u32) } != 0 && info.size <= 64 * 1024 * 1024 { return Some((info.base as usize, info.size as usize)) }
        }
        None
    }
    fn song_id(&self, player: usize) -> Option<String> {
        let info = self.u64(player + 0x50)? as usize; if info == 0 { return None }
        let header = self.read(info.checked_add(0x10)?, 32)?;
        let len = u64::from_le_bytes(header[16..24].try_into().ok()?) as usize;
        let cap = u64::from_le_bytes(header[24..32].try_into().ok()?) as usize;
        if len == 0 || len > 256 || cap < len { return None }
        let bytes = if len <= 15 { header[..len].to_vec() } else { self.read(u64::from_le_bytes(header[..8].try_into().ok()?) as usize, len)? };
        let value = std::str::from_utf8(&bytes).ok()?; let id = value.split('_').next()?;
        (!id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_digit())).then(|| id.to_string())
    }
}
#[derive(Clone, Copy)] struct Addresses { pid: u32, player: usize, schedule: usize }
struct Cache { addresses: Option<Addresses>, next_scan: Instant }
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
const PLAYER: &str = "48 8D 0D ? ? ? ? E8 ? ? ? ? 48 8D 0D ? ? ? ? E8 ? ? ? ? 90 48 8D 0D ? ? ? ? E8 ? ? ? ? 48 8D 05 ? ? ? ? 48 8D A5 ? ? ? ? 5F 5D C3 CC CC CC CC CC 48 89 4C 24 ? 55 57 48 81 EC ? ? ? ? 48 8D 6C 24 ? 48 8D 7C 24";
const SCHEDULE: &str = "66 0F 2E 0D ? ? ? ? 7A ? 75 ? 66 0F 2E 15";
fn pattern(text: &str) -> Vec<Option<u8>> { text.split_whitespace().map(|x| u8::from_str_radix(x, 16).ok()).collect() }
fn scan(process: &Process, base: usize, size: usize, pat: &[Option<u8>]) -> Option<usize> {
    let mut found = None; const CHUNK: usize = 1024 * 1024;
    for off in (0..size).step_by(CHUNK) {
        let len = (CHUNK + pat.len()).min(size - off); let Some(bytes) = process.read(base + off, len) else { continue };
        for i in 0..CHUNK.min(len.saturating_sub(pat.len()) + 1) {
            if pat.iter().enumerate().all(|(j, p)| p.is_none_or(|v| bytes[i+j] == v)) {
                if found.is_some() { return None } found = Some(base + off + i);
            }
        }
    }
    found
}
fn find() -> Option<Addresses> {
    let mut system = System::new(); system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    for (pid, p) in system.processes() {
        if !p.name().to_string_lossy().eq_ignore_ascii_case("cloudmusic.exe") { continue }
        let pid = pid.as_u32(); let Some(process) = Process::open(pid) else { continue }; let Some((base, size)) = process.module() else { continue };
        let Some(player_match) = scan(&process, base, size, &pattern(PLAYER)) else { continue };
        let Some(schedule_match) = scan(&process, base, size, &pattern(SCHEDULE)) else { continue };
        let resolve = |address: usize, off: usize| -> Option<usize> { let p = address + off; p.checked_add(4)?.checked_add_signed(process.i32(p)? as isize) };
        let Some(player) = resolve(player_match, 3) else { continue };
        let Some(schedule) = resolve(schedule_match, 4) else { continue };
        let status = process.i32(player + 0x60);
        let duration = process.f64(player + 0xa8);
        let position = process.f64(schedule);
        if process.song_id(player).is_none() || !matches!(status, Some(1 | 2)) || !duration.is_some_and(|v| v.is_finite() && v > 0.0 && v <= 86400.0) || !position.is_some_and(|v| v.is_finite() && v >= 0.0) { continue }
        return Some(Addresses { pid, player, schedule });
    }
    None
}
fn title_matches(id: &str, title: &str) -> bool {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return false };
    let root = PathBuf::from(local).join("Netease/CloudMusic/WebData/file");
    ["playingList", "fmPlay"].iter().any(|file| {
        let Ok(bytes) = std::fs::read(root.join(file)) else { return false }; if bytes.len() > 8 * 1024 * 1024 { return false }
        let Ok(data) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return false };
        fn search(v: &serde_json::Value, id: &str, title: &str, depth: usize) -> bool {
            if depth > 8 { return false }
            match v {
                serde_json::Value::Object(m) => {
                    let track = m.get("track").unwrap_or(v);
                    let track_id = track.get("id").or_else(|| m.get("id"));
                    let id_match = track_id.is_some_and(|x| x.as_str() == Some(id) || x.as_u64().is_some_and(|n| n.to_string() == id));
                    let name_match = track.get("name").and_then(|v| v.as_str()).is_some_and(|n| n.trim() == title.trim());
                    (id_match && name_match) || m.values().any(|child| search(child, id, title, depth + 1))
                },
                serde_json::Value::Array(a) => a.iter().any(|child| search(child, id, title, depth + 1)), _ => false,
            }
        }
        search(&data, id, title, 0)
    })
}
/// Values are accepted only when process, song id, player state and SMTC title agree.
pub fn timeline(title: &str, playing: bool) -> Option<(f64, f64, String)> {
    let mut cache = CACHE.get_or_init(|| Mutex::new(Cache { addresses: None, next_scan: Instant::now() })).lock().ok()?;
    if cache.addresses.is_none() && Instant::now() >= cache.next_scan { cache.next_scan = Instant::now() + Duration::from_secs(30); cache.addresses = find(); }
    let addr = cache.addresses?; let Some(process) = Process::open(addr.pid) else { cache.addresses = None; return None };
    let read = || -> Option<(String, i32, f64, f64)> { Some((process.song_id(addr.player)?, process.i32(addr.player + 0x60)?, process.f64(addr.schedule)?, process.f64(addr.player + 0xa8)?)) };
    let Some(first) = read() else { cache.addresses = None; return None }; std::thread::sleep(Duration::from_millis(30)); let second = read()?;
    if first.0 != second.0 || first.1 != second.1 || (first.2 - second.2).abs() > 0.3 || (first.3 - second.3).abs() > 1.0 || !matches!(second.1, 1 | 2) || (second.1 == 1) != playing || !second.2.is_finite() || !second.3.is_finite() || second.2 < 0.0 || second.3 <= 0.0 || second.3 > 86400.0 || second.2 > second.3 + 2.0 || !title_matches(&second.0, title) { return None }
    Some((second.2.min(second.3), second.3, second.0))
}
