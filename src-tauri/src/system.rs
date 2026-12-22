use crate::error::{AppError, AppResult};

/// Executes the platform shutdown command with a delay so the user gets an
/// OS-level cancel window (`shutdown /a` on Windows, `shutdown -c` on Linux).
pub fn system_shutdown(delay_secs: u64) -> AppResult<String> {
    let delay = delay_secs.clamp(0, 600);
    #[cfg(windows)]
    {
        let output = std::process::Command::new("shutdown")
            .args(["/s", "/t", &delay.to_string()])
            .output()
            .map_err(|e| AppError::msg(format!("Could not invoke shutdown: {e}")))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(AppError::msg(if err.is_empty() {
                "Windows rejected the shutdown request".to_string()
            } else {
                err
            }));
        }
        Ok(format!("Windows will shut down in {delay} seconds. Run 'shutdown /a' to abort."))
    }
    #[cfg(target_os = "macos")]
    {
        let script = if delay > 0 {
            format!("sleep {delay}; osascript -e 'tell application \"System Events\" to shut down'")
        } else {
            "osascript -e 'tell application \"System Events\" to shut down'".to_string()
        };
        std::process::Command::new("sh")
            .args(["-c", &script])
            .spawn()
            .map_err(|e| AppError::msg(format!("Could not schedule shutdown: {e}")))?;
        Ok(format!("macOS will shut down in {delay} seconds."))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let when = if delay == 0 { "now".to_string() } else { format!("+{}", (delay + 59) / 60) };
        let output = std::process::Command::new("shutdown")
            .args(["-h", &when])
            .output()
            .map_err(|e| AppError::msg(format!("Could not invoke shutdown: {e}")))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(AppError::msg(if err.is_empty() { "shutdown failed".to_string() } else { err }));
        }
        Ok(format!("System will shut down ({when}). Run 'shutdown -c' to abort."))
    }
}

pub fn cancel_shutdown() -> AppResult<String> {
    #[cfg(windows)]
    {
        let output = std::process::Command::new("shutdown")
            .arg("/a")
            .output()
            .map_err(|e| AppError::msg(format!("Could not cancel shutdown: {e}")))?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(AppError::msg(if err.is_empty() {
                "No pending shutdown to cancel".to_string()
            } else {
                err
            }));
        }
        Ok("Shutdown cancelled".into())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let output = std::process::Command::new("shutdown")
            .arg("-c")
            .output()
            .map_err(|e| AppError::msg(format!("Could not cancel shutdown: {e}")))?;
        if !output.status.success() {
            return Err(AppError::msg("No pending shutdown to cancel"));
        }
        Ok("Shutdown cancelled".into())
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pkill")
            .args(["-f", "System Events\" to shut down"])
            .output();
        Ok("Shutdown task cancelled".into())
    }
}

/// Registers or removes FastManager from the per-user startup list.
pub fn apply_autostart(enabled: bool) -> AppResult<()> {
    let exe = std::env::current_exe().map_err(|e| AppError::msg(format!("Cannot locate executable: {e}")))?;
    let exe_str = exe.to_string_lossy().to_string();
    #[cfg(windows)]
    {
        if enabled {
            let status = std::process::Command::new("reg")
                .args([
                    "add",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "FastManager",
                    "/t",
                    "REG_SZ",
                    "/d",
                    &format!("\"{exe_str}\" --minimized"),
                    "/f",
                ])
                .status()
                .map_err(|e| AppError::msg(format!("Could not update startup registry key: {e}")))?;
            if !status.success() {
                return Err(AppError::msg("reg add failed while enabling autostart"));
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args([
                    "delete",
                    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                    "/v",
                    "FastManager",
                    "/f",
                ])
                .status();
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let home = dirs::home_dir().ok_or_else(|| AppError::msg("No home directory"))?;
        let dir = home.join(".config/autostart");
        let file = dir.join("fastmanager.desktop");
        if enabled {
            std::fs::create_dir_all(&dir)?;
            let content = format!(
                "[Desktop Entry]\nType=Application\nName=FastManager\nExec=\"{exe_str}\" --minimized\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
            );
            std::fs::write(file, content)?;
        } else if file.exists() {
            std::fs::remove_file(file)?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or_else(|| AppError::msg("No home directory"))?;
        let dir = home.join("Library/LaunchAgents");
        let file = dir.join("com.fastmanager.desktop.plist");
        if enabled {
            std::fs::create_dir_all(&dir)?;
            let content = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>com.fastmanager.desktop</string>\n<key>ProgramArguments</key><array><string>{exe_str}</string><string>--minimized</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n"
            );
            std::fs::write(file, content)?;
        } else if file.exists() {
            std::fs::remove_file(file)?;
        }
    }
    Ok(())
}
