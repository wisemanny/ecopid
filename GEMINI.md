# EcoPID - Windows Eco Mode CLI

A Rust-based command-line tool that enables **Eco Mode** (also known as Efficiency Mode) for a specific process on Windows using the Win32 QoS and Power Throttling APIs.

## Architecture & Implementation

### Core Mechanisms
To match the behavior of Windows Task Manager's "Eco Mode," this tool performs two primary actions on a target process handle:

1.  **Power Throttling Policy:**
    - Uses `SetProcessInformation` with the `ProcessPowerThrottling` information class.
    - Sets both `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` and `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION`.
    - This instructs the Windows scheduler to prioritize energy efficiency for the threads in the process, often by running them on efficiency cores (E-cores) if available.

2.  **Priority Class Adjustment:**
    - Uses `SetPriorityClass` to set the process to `IDLE_PRIORITY_CLASS`.
    - Task Manager typically requires this priority shift to display the "Eco mode" leaf icon in the status column.

### API Requirements
- **Permissions:** The tool requests `PROCESS_SET_INFORMATION | PROCESS_SET_QUOTA` when opening the process handle via `OpenProcess`.
- **Crate:** Utilizes the `windows` crate with `Win32_System_Threading`, `Win32_Foundation`, and `Win32_Security` features.

## Prerequisites
- Windows 10 (version 1709) or higher (required for Power Throttling APIs).
- Rust toolchain (stable).

## Usage

### Build
```powershell
cargo build --release
```

### Run
Enable Eco Mode for a process:
```powershell
./target/release/ecopid.exe -p <PID>
```

Enable Eco Mode for processes matching a regex:
```powershell
./target/release/ecopid.exe -n "chrome.*"
```

Query if Eco Mode is enabled:
```powershell
./target/release/ecopid.exe --query <PID>
```

## Verification
After running the tool, you can verify the status in **Windows Task Manager**:
1. Open Task Manager (`Ctrl + Shift + Esc`).
2. Go to the **Details** or **Processes** tab.
3. Look for the "Status" column. The target process should now show the "Eco mode" or "Efficiency mode" leaf icon.
