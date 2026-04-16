# EcoPID

Fully vibe-coded

**EcoPID** is a lightweight Rust-based command-line tool designed to enable **Eco Mode** (also known as Efficiency Mode) for specific processes on Windows. It replicates the behavior of Windows Task Manager's "Efficiency Mode" using the Win32 QoS and Power Throttling APIs.

## Key Features

- **Enable Eco Mode:** Lower process priority and enable power throttling for any running PID.
- **Query Status:** Check if a process is currently running in Efficiency Mode.
- **Privilege Escalation:** Automatically attempts to enable `SeDebugPrivilege` to manage processes across different user sessions (when run as Administrator).
- **Smart Fallbacks:** Dynamically handles process handles to apply as much throttling as possible even when full access is restricted.

## How it Works

EcoPID performs two primary actions to match Task Manager's "Eco Mode" behavior:

1.  **Power Throttling Policy:** Uses `SetProcessInformation` with `ProcessPowerThrottling`. This instructs the Windows scheduler to prioritize energy efficiency (e.g., scheduling threads on E-cores).
2.  **Priority Class Adjustment:** Sets the process to `IDLE_PRIORITY_CLASS`. This is required for the "Eco mode" leaf icon to appear in Task Manager.

## Prerequisites

- **OS:** Windows 10 (version 1709) or higher.
- **Toolchain:** [Rust](https://www.rust-lang.org/tools/install) (stable).

## Installation & Build

Clone the repository and build the release binary:

```powershell
git clone https://github.com/yourusername/ecopid.git
cd ecopid
cargo build --release
```

The executable will be located at `target/release/ecopid.exe`.

## Usage

### Enable Eco Mode
Provide the PID of the target process:
```powershell
./ecopid.exe <PID>
```

### Query Eco Mode Status
Check if a process is already throttled:
```powershell
./ecopid.exe --query <PID>
```

> **Note:** For system processes or processes owned by other users, you must run your terminal as **Administrator**.

## Verification

After running the tool, you can verify the status in **Windows Task Manager**:
1. Open Task Manager (`Ctrl + Shift + Esc`).
2. Go to the **Details** tab.
3. Look for the **Status** column. The target process should show the green leaf icon 🍃 and the status **"Efficiency mode"**.

## License

This project is licensed under the MIT License
