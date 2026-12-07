use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use anyhow::{bail, Result};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::types::{AppSettings, CloseProcessesResult, ProcessCheckResult, SurfaceProcessInfo};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const DETACHED_PROCESS: u32 = 0x00000008;
#[cfg(target_os = "windows")]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x00000200;

const MAX_CORRUPT_STATE_BYTES: u64 = 64 * 1024;

pub struct DetectedInstallations {
    pub app_path: Option<PathBuf>,
    pub ide_path: Option<PathBuf>,
    pub cli_path: Option<PathBuf>,
}

pub fn detect_installations(settings: &AppSettings) -> DetectedInstallations {
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let program_files = std::env::var_os("PROGRAMFILES").map(PathBuf::from);
    let home = crate::auth::storage::get_home_dir().ok();

    let app_path = settings
        .custom_app_path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let mut candidates = Vec::new();
            if let Some(ref l) = local_app_data {
                candidates.push(l.join("Programs").join("antigravity").join("Antigravity.exe"));
                candidates.push(l.join("Programs").join("Antigravity").join("Antigravity.exe"));
            }
            if let Some(ref pf) = program_files {
                candidates.push(pf.join("Antigravity").join("Antigravity.exe"));
            }
            candidates.into_iter().find(|p| p.is_file())
        });

    let ide_path = settings
        .custom_ide_path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let mut candidates = Vec::new();
            if let Some(ref l) = local_app_data {
                candidates.push(
                    l.join("Programs")
                        .join("Antigravity IDE")
                        .join("Antigravity IDE.exe"),
                );
            }
            if let Some(ref pf) = program_files {
                candidates.push(pf.join("Antigravity IDE").join("Antigravity IDE.exe"));
            }
            candidates.into_iter().find(|p| p.is_file())
        });

    let cli_path = find_in_path(&["agy.exe", "agy.cmd", "agy"]).or_else(|| {
        home.as_ref().and_then(|h| {
            [
                h.join(".gemini").join("bin").join("agy.exe"),
                h.join(".gemini").join("bin").join("agy.cmd"),
            ]
            .into_iter()
            .find(|p| p.is_file())
        })
    });

    DetectedInstallations {
        app_path,
        ide_path,
        cli_path,
    }
}

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn check_running_processes() -> ProcessCheckResult {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_user(UpdateKind::Always),
    );

    let current_user = system
        .process(Pid::from_u32(std::process::id()))
        .and_then(|p| p.user_id().cloned());

    let mut processes = Vec::new();
    for (pid, proc_info) in system.processes() {
        if let Some(ref me) = current_user {
            if proc_info.user_id() != Some(me) {
                continue;
            }
        }
        let name = proc_info.name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        let exe = proc_info
            .exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let exe_lower = exe.to_ascii_lowercase();

        let kind = if lower == "antigravity.exe" || exe_lower.ends_with("\\antigravity.exe") {
            Some("app")
        } else if lower == "antigravity ide.exe"
            || exe_lower.ends_with("\\antigravity ide.exe")
        {
            Some("ide")
        } else if lower == "agy.exe" {
            Some("cli")
        } else if (lower == "language_server.exe"
            || lower == "language_server_windows_x64.exe"
            || lower == "antigravity-language-server.exe")
            && (exe_lower.contains("antigravity") || exe_lower.contains(".gemini"))
        {
            Some("language_server")
        } else {
            None
        };

        if let Some(kind) = kind {
            processes.push(SurfaceProcessInfo {
                pid: pid.as_u32(),
                name,
                executable: exe,
                kind: kind.to_string(),
            });
        }
    }

    ProcessCheckResult {
        running: !processes.is_empty(),
        count: processes.len(),
        processes,
    }
}

#[cfg(target_os = "windows")]
mod win_graceful {
    use std::collections::HashSet;
    use std::ffi::c_void;

    const WM_CLOSE: u32 = 0x0010;

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            lp_enum_func: extern "system" fn(*mut c_void, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
        fn PostMessageW(hwnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
    }

    struct EnumCtx {
        target_pids: HashSet<u32>,
        posted: usize,
    }

    extern "system" fn enum_callback(hwnd: *mut c_void, l_param: isize) -> i32 {
        unsafe {
            let ctx = &mut *(l_param as *mut EnumCtx);
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if ctx.target_pids.contains(&pid) {
                if PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 {
                    ctx.posted += 1;
                }
            }
        }
        1
    }

    pub fn send_wm_close_to_pids(pids: &HashSet<u32>) -> usize {
        if pids.is_empty() {
            return 0;
        }
        let mut ctx = EnumCtx {
            target_pids: pids.clone(),
            posted: 0,
        };
        unsafe {
            EnumWindows(enum_callback, (&mut ctx as *mut EnumCtx) as isize);
        }
        ctx.posted
    }
}

/// Closes running Antigravity processes gracefully first via WM_CLOSE, waiting up to 4s,
/// then force-terminates remaining stragglers only if needed or if `force == true`.
pub fn close_running_processes(force: bool) -> Result<CloseProcessesResult> {
    let snapshot = check_running_processes();
    if !snapshot.running {
        return Ok(CloseProcessesResult {
            closed_count: 0,
            closed_executables: Vec::new(),
            failed_pids: Vec::new(),
        });
    }

    let mut reopen_exes = Vec::new();
    for p in &snapshot.processes {
        if (p.kind == "app" || p.kind == "ide")
            && !p.executable.is_empty()
            && !reopen_exes.contains(&p.executable)
        {
            reopen_exes.push(p.executable.clone());
        }
    }

    let initial_pids: HashSet<u32> = snapshot.processes.iter().map(|p| p.pid).collect();

    if !force {
        #[cfg(target_os = "windows")]
        {
            let app_pids: HashSet<u32> = snapshot
                .processes
                .iter()
                .filter(|p| p.kind == "app" || p.kind == "ide")
                .map(|p| p.pid)
                .collect();
            let _ = win_graceful::send_wm_close_to_pids(&app_pids);
            // Wait up to 4 seconds for Antigravity and its language server to flush & exit cleanly
            for _ in 0..20 {
                thread::sleep(Duration::from_millis(200));
                if !check_running_processes().running {
                    return Ok(CloseProcessesResult {
                        closed_count: initial_pids.len(),
                        closed_executables: reopen_exes,
                        failed_pids: Vec::new(),
                    });
                }
            }
        }
    }

    // Escalate to terminate any remaining processes cleanly
    let remaining = check_running_processes();
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());

    let mut failed_pids = Vec::new();
    let mut ordered = remaining.processes;
    ordered.sort_by_key(|p| match p.kind.as_str() {
        "app" | "ide" => 0,
        "cli" => 1,
        _ => 2,
    });

    for proc_entry in ordered {
        let pid = Pid::from_u32(proc_entry.pid);
        if let Some(proc_ref) = system.process(pid) {
            if !proc_ref.kill() {
                failed_pids.push(proc_entry.pid);
            }
        }
    }

    for _ in 0..10 {
        if !check_running_processes().running {
            break;
        }
        thread::sleep(Duration::from_millis(150));
    }

    let still_alive: HashSet<u32> = check_running_processes()
        .processes
        .into_iter()
        .map(|p| p.pid)
        .collect();
    let closed_count = initial_pids.difference(&still_alive).count();

    Ok(CloseProcessesResult {
        closed_count,
        closed_executables: reopen_exes,
        failed_pids,
    })
}

/// Checks `~/.gemini/antigravity/antigravity_state.pbtxt` for zero-filled corruption left
/// after abrupt crashes. Safely moves corrupt files to a timestamped `.corrupt.bak` copy.
pub fn recover_corrupt_antigravity_state(home: &Path) -> Result<Option<PathBuf>> {
    let state_path = home
        .join(".gemini")
        .join("antigravity")
        .join("antigravity_state.pbtxt");

    let meta = match fs::symlink_metadata(&state_path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };

    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Ok(None);
    }
    let len = meta.len();
    if len == 0 || len > MAX_CORRUPT_STATE_BYTES {
        return Ok(None);
    }

    let bytes = fs::read(&state_path)?;
    if bytes.is_empty() || !bytes.iter().all(|&b| b == 0) {
        return Ok(None);
    }

    let backup = state_path.with_file_name(format!(
        "antigravity_state.pbtxt.corrupt-{}.bak",
        chrono::Utc::now().timestamp()
    ));
    if !backup.exists() {
        fs::rename(&state_path, &backup)?;
        return Ok(Some(backup));
    }
    Ok(None)
}

pub fn launch_executable(path: &Path) -> Result<()> {
    if !path.is_file() {
        bail!("Executable not found: {}", path.display());
    }
    let mut cmd = Command::new(path);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn()?;
    Ok(())
}

pub fn reopen_executables(executables: &[String]) -> Vec<String> {
    let mut reopened = Vec::new();
    for exe in executables {
        let path = Path::new(exe);
        if path.is_file() && launch_executable(path).is_ok() {
            reopened.push(exe.clone());
        }
    }
    reopened
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_zero_filled_state_and_ignores_valid_files() {
        let dir = std::env::temp_dir().join(format!("agysw_state_{}", uuid::Uuid::new_v4()));
        let state_dir = dir.join(".gemini").join("antigravity");
        fs::create_dir_all(&state_dir).unwrap();
        let state_path = state_dir.join("antigravity_state.pbtxt");

        // Valid state is untouched
        fs::write(&state_path, b"state: 1\n").unwrap();
        assert!(recover_corrupt_antigravity_state(&dir).unwrap().is_none());
        assert_eq!(fs::read(&state_path).unwrap(), b"state: 1\n");

        // All-zero state is quarantined cleanly
        fs::write(&state_path, vec![0u8; 512]).unwrap();
        let backup = recover_corrupt_antigravity_state(&dir).unwrap().unwrap();
        assert!(!state_path.exists());
        assert_eq!(fs::read(backup).unwrap().len(), 512);

        let _ = fs::remove_dir_all(&dir);
    }
}
