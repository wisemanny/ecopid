use std::env;
use regex::Regex;
use windows::Win32::System::Threading::{
    OpenProcess, SetProcessInformation, GetProcessInformation, ProcessPowerThrottling,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_SET_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_LIMITED_INFORMATION,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    SetPriorityClass, GetPriorityClass, IDLE_PRIORITY_CLASS,
    GetCurrentProcess, OpenProcessToken,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::core::w;

fn enable_debug_privilege() {
    unsafe {
        let mut token_handle = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token_handle).is_ok() {
            let mut luid = LUID::default();
            if LookupPrivilegeValueW(None, w!("SeDebugPrivilege"), &mut luid).is_ok() {
                let tp = TOKEN_PRIVILEGES {
                    PrivilegeCount: 1,
                    Privileges: [LUID_AND_ATTRIBUTES {
                        Luid: luid,
                        Attributes: SE_PRIVILEGE_ENABLED,
                    }],
                };
                let _ = AdjustTokenPrivileges(token_handle, false, Some(&tp), 0, None, None);
            }
            let _ = CloseHandle(token_handle);
        }
    }
}

fn open_process_with_fallback(pid: u32, query_mode: bool) -> Result<HANDLE, Box<dyn std::error::Error>> {
    unsafe {
        if query_mode {
            return Ok(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?);
        }

        // 1. Try with PROCESS_SET_INFORMATION (Required for SetPriorityClass)
        if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            return Ok(h);
        }

        // 2. Fallback to LIMITED (Only SetProcessInformation works, SetPriorityClass will fail)
        if let Ok(h) = OpenProcess(PROCESS_SET_LIMITED_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            return Ok(h);
        }

        // 3. Final attempt with just LIMITED info if even the above failed
        if let Ok(h) = OpenProcess(PROCESS_SET_LIMITED_INFORMATION, false, pid) {
            return Ok(h);
        }

        Err(format!("Failed to open process PID: {} (Access Denied). Try running as Administrator.", pid).into())
    }
}


fn enable_eco_mode(handle: HANDLE) -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let power_throttling = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        };

        SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            &power_throttling as *const _ as *const _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )?;

        if let Err(_) = SetPriorityClass(handle, IDLE_PRIORITY_CLASS) {
            // Priority Class shift is helpful but not strictly required for throttling.
        }
    }
    Ok(())
}

fn is_eco_mode_enabled(handle: HANDLE) -> Result<bool, Box<dyn std::error::Error>> {
    unsafe {
        let mut power_throttling = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: 0,
            StateMask: 0,
        };

        if let Err(_) = GetProcessInformation(
            handle,
            ProcessPowerThrottling,
            &mut power_throttling as *mut _ as *mut _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        ) {
            let priority = GetPriorityClass(handle);
            return Ok(priority == IDLE_PRIORITY_CLASS.0);
        }

        let is_throttled = (power_throttling.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0;
        let priority = GetPriorityClass(handle);
        let is_idle_priority = priority == IDLE_PRIORITY_CLASS.0;

        Ok(is_throttled || is_idle_priority)
    }
}

fn get_pids_by_name(regex: &Regex) -> Result<Vec<(u32, String)>, Box<dyn std::error::Error>> {
    let mut results = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let name = String::from_utf16_lossy(&entry.szExeFile);
                let name = name.trim_matches('\0');
                if regex.is_match(name) {
                    results.push((entry.th32ProcessID, name.to_string()));
                }
                if !Process32NextW(snapshot, &mut entry).is_ok() {
                    break;
                }
            }
        }
        CloseHandle(snapshot)?;
    }
    Ok(results)
}

fn print_usage(program_name: &str) {
    eprintln!("Usage:");
    eprintln!("  {} -p <PID>         Enable Eco Mode for specific process", program_name);
    eprintln!("  {} --query <PID>    Check if Eco Mode is enabled", program_name);
    eprintln!("  {} -n <REGEX>       Enable Eco Mode for processes matching name", program_name);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    enable_debug_privilege();
    
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 2 {
        print_usage(&args[0]);
        std::process::exit(1);
    }

    match args[1].as_str() {
        "--query" => {
            if args.len() < 3 {
                print_usage(&args[0]);
                std::process::exit(1);
            }
            let pid: u32 = args[2].parse().expect("Invalid PID");
            let handle = open_process_with_fallback(pid, true)?;
            let enabled = is_eco_mode_enabled(handle)?;
            println!("Eco Mode (Efficiency Mode) is {} for PID: {}", if enabled { "ENABLED" } else { "DISABLED" }, pid);
            unsafe { CloseHandle(handle)? };
        }
        "-p" => {
            if args.len() < 3 {
                print_usage(&args[0]);
                std::process::exit(1);
            }
            let pid: u32 = args[2].parse().expect("Invalid PID");
            let handle = open_process_with_fallback(pid, false)?;
            enable_eco_mode(handle)?;
            println!("Eco Mode (Efficiency Mode) enabled for PID: {}", pid);
            unsafe { CloseHandle(handle)? };
        }
        "-n" => {
            let re = Regex::new(&args[2])?;
            let pids = get_pids_by_name(&re)?;
            if pids.is_empty() {
                println!("No processes found matching: {}", args[2]);
                return Ok(());
            }
            for (pid, name) in pids {
                match open_process_with_fallback(pid, false) {
                    Ok(handle) => {
                        if let Err(e) = enable_eco_mode(handle) {
                            eprintln!("Failed to enable Eco Mode for {} (PID: {}): {}", name, pid, e);
                        } else {
                            println!("Eco Mode enabled for {} (PID: {})", name, pid);
                        }
                        unsafe { CloseHandle(handle)? };
                    }
                    Err(e) => {
                        eprintln!("Failed to open {} (PID: {}): {}", name, pid, e);
                    }
                }
            }
        }
        _ => {
            print_usage(&args[0]);
            std::process::exit(1);
        }
    }

    Ok(())
}
