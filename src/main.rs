use std::env;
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
        // Note: Removing PROCESS_SET_QUOTA as it's often not needed and more restrictive.
        if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            return Ok(h);
        }

        // 2. Fallback to LIMITED (Only SetProcessInformation works, SetPriorityClass will fail)
        if let Ok(h) = OpenProcess(PROCESS_SET_LIMITED_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            return Ok(h);
        }

        // 3. Final attempt with just LIMITED info if even the above failed (e.g. some protected processes)
        if let Ok(h) = OpenProcess(PROCESS_SET_LIMITED_INFORMATION, false, pid) {
            return Ok(h);
        }

        Err(format!("Failed to open process PID: {} (Access Denied). Try running as Administrator.", pid).into())
    }
}


fn enable_eco_mode(handle: HANDLE) -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        // 1. Set Power Throttling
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

        // 2. Set Priority Class to IDLE (This might fail if we only have LIMITED_INFORMATION)
        if let Err(_) = SetPriorityClass(handle, IDLE_PRIORITY_CLASS) {
            eprintln!("Note: Applied Power Throttling but could not lower priority class (Access Denied). Process will still show Efficiency Mode in some contexts.");
        }
    }
    Ok(())
}

fn is_eco_mode_enabled(handle: HANDLE) -> Result<bool, Box<dyn std::error::Error>> {
    unsafe {
        // 1. Check Power Throttling State
        let mut power_throttling = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: 0,
            StateMask: 0,
        };

        // Note: GetProcessInformation might not support ProcessPowerThrottling on all versions
        // but it is the documented way to query it if supported.
        if let Err(_) = GetProcessInformation(
            handle,
            ProcessPowerThrottling,
            &mut power_throttling as *mut _ as *mut _,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        ) {
            // If we can't query throttling, fallback to priority class check
            let priority = GetPriorityClass(handle);
            return Ok(priority == IDLE_PRIORITY_CLASS.0);
        }

        let is_throttled = (power_throttling.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0;

        // 2. Check Priority Class
        let priority = GetPriorityClass(handle);
        let is_idle_priority = priority == IDLE_PRIORITY_CLASS.0;

        // "Efficiency Mode" in Task Manager usually implies both, but we report true if throttled
        Ok(is_throttled || is_idle_priority)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    enable_debug_privilege();
    
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 2 {
        eprintln!("Usage: {} <pid> OR {} --query <pid>", args[0], args[0]);
        std::process::exit(1);
    }

    let (query_mode, pid_str) = if args[1] == "--query" {
        if args.len() < 3 {
            eprintln!("Usage: {} --query <pid>", args[0]);
            std::process::exit(1);
        }
        (true, &args[2])
    } else {
        (false, &args[1])
    };

    let pid: u32 = pid_str.parse().expect("Invalid PID");

    let handle = open_process_with_fallback(pid, query_mode)?;

    if query_mode {
        let enabled = is_eco_mode_enabled(handle)?;
        if enabled {
            println!("Eco Mode (Efficiency Mode) is ENABLED for PID: {}", pid);
        } else {
            println!("Eco Mode (Efficiency Mode) is DISABLED for PID: {}", pid);
        }
    } else {
        enable_eco_mode(handle)?;
        println!("Eco Mode (Efficiency Mode) enabled for PID: {}", pid);
    }

    unsafe { CloseHandle(handle)? };

    Ok(())
}
