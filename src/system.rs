//! Everything that is different on Linux, macOS and Windows, and what this computer has.

use crate::ollama::bytes;
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf, process::Command};

/// Memory that stays free for the system and other apps. Windows and macOS use more than Linux.
const RESERVE: u64 = if cfg!(any(windows, target_os = "macos")) {
    4_000_000_000
} else {
    3_000_000_000
};

/// Graphics chips with less memory than this are part of the processor and don't help much.
const SMALLEST_VRAM: u64 = 2_500_000_000;

/// Graphics memory that the screen and other apps use.
const VRAM_RESERVE: u64 = 700_000_000;

/// From this much usable graphics memory on, good models fit into the card.
const GOOD_VRAM: u64 = 7_000_000_000;

/// A model that uses more normal RAM than this is slow, because the processor has to go through
/// all of it for every word.
const SLOW: u64 = 12_000_000_000;

/// The key that shortcuts are pressed with, as the app calls it.
pub const SHORTCUT_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// This computer's RAM, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ram {
    pub total: u64,
    /// What programs can still use.
    pub free: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    /// Its own memory in bytes, if the system says how much it has.
    pub vram: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cpu {
    pub name: String,
    /// How many things it can do at the same time.
    pub threads: usize,
}

/// What was found in this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Computer {
    pub cpu: Option<Cpu>,
    pub gpu: Option<Gpu>,
    /// Free space on the disk with the user's files.
    pub disk: Option<u64>,
}

impl Computer {
    /// Looks at the hardware. This can take a second, because it may start other programs.
    pub fn look() -> Self {
        Computer {
            cpu: os::cpu().map(|name| Cpu {
                name: tidy(&name),
                threads: std::thread::available_parallelism().map_or(1, usize::from),
            }),
            // The one with the most memory is the one that runs models.
            gpu: os::gpus()
                .into_iter()
                .map(|gpu| Gpu {
                    name: tidy(&gpu.name),
                    ..gpu
                })
                .max_by_key(|gpu| gpu.vram),
            disk: os::free_disk(),
        }
    }
}

/// Removes what only matters for lawyers from names of chips.
fn tidy(name: &str) -> String {
    let mut name = name.to_owned();
    for noise in [
        "(R)",
        "(TM)",
        "(r)",
        "(tm)",
        "®",
        "™",
        " CPU",
        " Processor",
        " Corporation",
    ] {
        name = name.replace(noise, "");
    }
    let name = name.split(" @ ").next().unwrap_or_default();
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the user typed in, because the app could not find it out or got it wrong.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Correction {
    pub ram_gb: Option<f64>,
    pub vram_gb: Option<f64>,
}

/// Reads what people type for an amount of memory, like `16`, `7,5` or `8 GB`.
pub fn parse_gb(text: &str) -> Option<f64> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let number = text.trim_end_matches("gb").trim_end_matches('g').trim();
    number.parse().ok().filter(|gb| (0.0..=4096.0).contains(gb))
}

/// The memory that models can use, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Room {
    pub ram: u64,
    pub vram: u64,
    /// How much bigger than usual a model in the RAM can be before it is slow.
    pub quick_ram: u64,
}

impl Room {
    /// `None` if nobody knows how much RAM there is.
    pub fn new(
        ram: Option<Ram>,
        computer: Option<&Computer>,
        correction: Correction,
    ) -> Option<Self> {
        let typed = |gb: Option<f64>| gb.map(|gb| (gb.max(0.0) * 1e9) as u64);
        let found = computer
            .and_then(|c| c.gpu.as_ref()?.vram)
            .unwrap_or_default();
        let chip = computer.and_then(|c| c.cpu.as_ref()).map(|c| &*c.name);
        let apple = chip.filter(|name| name.starts_with("Apple "));
        Some(Room {
            ram: typed(correction.ram_gb).or(ram.map(|r| r.total))?,
            // Apple's chips use the RAM for graphics too, so it must not be counted twice.
            vram: if apple.is_some() {
                0
            } else {
                typed(correction.vram_gb).unwrap_or(found)
            },
            quick_ram: apple.map_or(0, quick_ram),
        })
    }

    /// The part of the graphics memory that a model can use.
    pub fn usable_vram(self) -> u64 {
        if self.vram < SMALLEST_VRAM {
            0
        } else {
            self.vram - VRAM_RESERVE
        }
    }

    /// How many tokens models should keep in mind here. More is better for documents and long
    /// chats, but it needs memory.
    pub fn context(self) -> u32 {
        let vram = self.usable_vram();
        if self.ram >= 30_000_000_000 || vram >= 15_000_000_000 {
            16384
        } else if self.ram >= 14_000_000_000 || vram >= 7_000_000_000 {
            8192
        } else {
            4096
        }
    }

    /// Whether a model is as quick as people with a good graphics card expect. If much of it has
    /// to stay outside the card, it is not faster than on a computer without one.
    pub fn is_quick(self, needed: u64) -> bool {
        let vram = self.usable_vram();
        vram < GOOD_VRAM || needed.saturating_sub(vram) <= needed / 4
    }

    pub fn fit(self, needed: u64) -> Fit {
        let vram = self.usable_vram();
        if needed <= vram {
            return Fit::Fast;
        }
        let rest = needed - vram;
        match self.ram.checked_sub(rest) {
            None => Fit::TooBig,
            Some(left) if left < RESERVE => Fit::Tight(left),
            Some(_) if rest > SLOW + self.quick_ram => Fit::Slow,
            Some(_) => Fit::Good,
        }
    }
}

/// The RAM of Apple's bigger chips is about two, four and eight times as fast as usual, so models
/// can be that much bigger before they are slow.
fn quick_ram(chip: &str) -> u64 {
    let times = match chip.rsplit(' ').next() {
        Some("Pro") => 2,
        Some("Max") => 4,
        Some("Ultra") => 8,
        _ => 1,
    };
    SLOW * (times - 1)
}

/// How well a model suits this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// It fits into the graphics card completely.
    Fast,
    /// It fits, and some or all of it runs on the processor.
    Good,
    /// It fits, but it is so big that every word takes a while.
    Slow,
    /// It would leave only this much for everything else.
    Tight(u64),
    /// It needs more than there is.
    TooBig,
}

impl Fit {
    pub fn is_fine(self) -> bool {
        matches!(self, Fit::Fast | Fit::Good)
    }

    pub fn label(self) -> &'static str {
        match self {
            Fit::Fast => "Fast",
            Fit::Good => "Runs well",
            Fit::Slow => "Slow",
            Fit::Tight(_) => "Tight",
            Fit::TooBig => "Too big",
        }
    }

    pub fn explain(self) -> String {
        match self {
            Fit::Fast => "Fits into your graphics card, so answers come quickly.".into(),
            Fit::Good => "Fits into your memory and leaves room for other apps.".into(),
            Fit::Slow => "It fits, but it is big, so each word takes a while.".into(),
            Fit::Tight(left) => format!(
                "Leaves only {} for everything else. Close other apps first.",
                bytes(left)
            ),
            Fit::TooBig => "Needs more memory than this computer has.".into(),
        }
    }
}

/// Runs a small program and returns what it printed.
fn output(program: &str, arguments: &[&str]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(arguments);
    os::hide_window(&mut command);
    let result = command.output().ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).into_owned())
}

/// Reads the answer of `nvidia-smi`: a name and the memory in MiB on each line.
#[cfg(any(test, not(target_os = "macos")))]
fn parse_nvidia(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|line| {
            let (name, mib) = line.rsplit_once(',')?;
            Some(Gpu {
                name: name.trim().to_owned(),
                vram: mib.trim().parse::<u64>().ok().map(|m| m * 1024 * 1024),
            })
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn nvidia() -> Vec<Gpu> {
    let arguments = [
        "--query-gpu=name,memory.total",
        "--format=csv,noheader,nounits",
    ];
    output("nvidia-smi", &arguments).map_or_else(Vec::new, |text| parse_nvidia(&text))
}

/// Opens a page in the user's own browser. Only web links are allowed.
pub fn open_link(url: &str) -> io::Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(io::Error::other("Only web links can be opened."));
    }
    os::open(url)
}

pub use os::{
    Leash, ask_to_stop, create_private_dir, data_dir, hide_window, is_admin, is_program,
    local_hour, prepare, ram,
};

#[cfg(unix)]
mod os {
    pub use super::machine::{cpu, gpus, ram};
    use super::output;
    #[cfg(not(target_os = "linux"))]
    use std::process::Stdio;
    use std::{
        fs, io,
        os::unix::{fs::DirBuilderExt, process::CommandExt},
        path::{Path, PathBuf},
        process::{Child, Command},
    };

    /// The program that opens links.
    const OPENER: &str = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };

    fn home() -> PathBuf {
        std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from)
    }

    /// The folder in which apps keep their data.
    pub fn data_dir() -> PathBuf {
        home().join(if cfg!(target_os = "macos") {
            "Library/Application Support"
        } else {
            ".local/share"
        })
    }

    /// Chats are personal, so only the user may open the folder.
    pub fn create_private_dir(dir: &Path) -> io::Result<()> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }

    /// The hour on the user's clock.
    pub fn local_hour() -> u32 {
        // SAFETY: both pointers are valid, and `localtime_r` only writes to the second one.
        let hour = unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut local: libc::tm = std::mem::zeroed();
            libc::localtime_r(&raw const now, &raw mut local);
            local.tm_hour
        };
        hour.unsigned_abs()
    }

    pub fn open(url: &str) -> io::Result<()> {
        let mut opener = Command::new(OPENER).arg(url).spawn()?;
        std::thread::spawn(move || opener.wait());
        Ok(())
    }

    /// Programs have no window of their own here.
    pub fn hide_window(_: &mut Command) {}

    pub fn free_disk() -> Option<u64> {
        let text = output("df", &["-Pk", home().to_str()?])?;
        let line = text.lines().nth(1)?;
        let kib: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
        Some(kib * 1024)
    }

    /// Makes sure that `command` ends together with this app.
    #[cfg(target_os = "linux")]
    pub fn prepare(command: &mut Command) {
        // SAFETY: `prctl` with these arguments only sets a flag of the new process, and it may be
        // called between fork and exec.
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
    }

    /// Only Linux can do this before the program starts. The others need a `Leash`.
    #[cfg(not(target_os = "linux"))]
    pub fn prepare(_: &mut Command) {}

    /// Linux needs nothing else to end the program with the app.
    #[cfg(target_os = "linux")]
    pub struct Leash;

    #[cfg(target_os = "linux")]
    impl Leash {
        pub fn new(_: &Child) -> io::Result<Self> {
            Ok(Leash)
        }
    }

    /// A tiny script that waits for the end of this app, however it ends, and then stops the
    /// program. It notices the end because nobody holds the other side of its input any more.
    #[cfg(not(target_os = "linux"))]
    pub struct Leash(Child);

    #[cfg(not(target_os = "linux"))]
    impl Leash {
        pub fn new(child: &Child) -> io::Result<Self> {
            Command::new("/bin/sh")
                .args(["-c", "read -r _; kill -TERM \"$0\""])
                .arg(child.id().to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                // What ends the app in a terminal must not end the script before it did its work.
                .process_group(0)
                .spawn()
                .map(Leash)
        }
    }

    /// The app is still there and stops the program itself, so the script is not needed.
    #[cfg(not(target_os = "linux"))]
    impl Drop for Leash {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Returns whether the program was asked, so that it is worth waiting for it.
    pub fn ask_to_stop(child: &Child) -> bool {
        libc::pid_t::try_from(child.id()).is_ok_and(|pid| {
            // SAFETY: the process was not waited for yet, so the id still belongs to it.
            unsafe { libc::kill(pid, libc::SIGTERM) == 0 }
        })
    }

    pub fn is_admin() -> bool {
        // SAFETY: this only returns a number and can't fail.
        unsafe { libc::geteuid() == 0 }
    }

    pub fn is_program(file: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    #[cfg(all(test, not(target_os = "linux")))]
    mod tests {
        use super::*;
        use std::os::unix::process::ExitStatusExt;

        #[test]
        fn a_program_ends_when_the_app_is_gone() {
            let mut program = Command::new("sleep").arg("60").spawn().unwrap();
            let mut leash = Leash::new(&program).unwrap();
            // The system does the same when the app crashes.
            drop(leash.0.stdin.take());
            assert_eq!(program.wait().unwrap().signal(), Some(libc::SIGTERM));
        }
    }
}

/// What a Linux computer has.
#[cfg(all(unix, not(target_os = "macos")))]
mod machine {
    use super::{Gpu, Ram, output};
    use std::fs;

    pub fn ram() -> Option<Ram> {
        parse_ram(&fs::read_to_string("/proc/meminfo").ok()?)
    }

    fn parse_ram(meminfo: &str) -> Option<Ram> {
        let get = |name: &str| -> Option<u64> {
            let line = meminfo.lines().find(|l| l.starts_with(name))?;
            let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
            Some(kib * 1024)
        };
        Some(Ram {
            total: get("MemTotal:")?,
            free: get("MemAvailable:")?,
        })
    }

    pub fn cpu() -> Option<String> {
        let info = fs::read_to_string("/proc/cpuinfo").ok()?;
        let line = info.lines().find(|l| l.starts_with("model name"))?;
        Some(line.split_once(':')?.1.trim().to_owned())
    }

    pub fn gpus() -> Vec<Gpu> {
        let mut found = super::nvidia();
        let names = output("lspci", &["-mm"]).unwrap_or_default();
        for entry in fs::read_dir("/sys/class/drm")
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_card = name
                .strip_prefix("card")
                .is_some_and(|n| n.parse::<u32>().is_ok());
            if !is_card {
                continue;
            }
            let device = entry.path().join("device");
            let read = |file: &str| fs::read_to_string(device.join(file)).unwrap_or_default();
            let maker = match read("vendor").trim() {
                // Already found, unless its own driver is missing.
                "0x10de" if !found.is_empty() => continue,
                "0x10de" => "NVIDIA",
                "0x1002" => "AMD",
                "0x8086" => "Intel",
                _ => continue,
            };
            let slot = fs::canonicalize(&device).ok();
            let slot = slot.as_ref().and_then(|p| p.file_name()?.to_str());
            found.push(Gpu {
                name: slot
                    .and_then(|slot| pci_name(&names, slot))
                    .unwrap_or_else(|| format!("{maker} graphics")),
                vram: read("mem_info_vram_total").trim().parse().ok(),
            });
        }
        found
    }

    /// Finds a card in the list of `lspci -mm`, like
    /// `03:00.0 "VGA compatible controller" "Advanced Micro Devices, Inc. [AMD/ATI]" "Navi 23 [Radeon RX 6600]"`
    fn pci_name(list: &str, slot: &str) -> Option<String> {
        let slot = slot.strip_prefix("0000:").unwrap_or(slot);
        let line = list.lines().find(|l| l.starts_with(slot))?;
        let mut parts = line.split('"').skip(1).step_by(2).skip(1);
        let (maker, model) = (parts.next()?, parts.next()?);
        let maker = ["NVIDIA", "AMD", "Intel"]
            .into_iter()
            .find(|m| maker.contains(m))
            .unwrap_or(maker);
        // The name in the shop is in brackets.
        let model = model
            .rsplit_once('[')
            .and_then(|(_, m)| m.strip_suffix(']'))
            .unwrap_or(model);
        Some(format!("{maker} {model}"))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn ram_is_read() {
            let read = parse_ram("MemTotal:  8000 kB\nMemFree: 1 kB\nMemAvailable:   1000 kB\n");
            let expected = Ram {
                total: 8_192_000,
                free: 1_024_000,
            };
            assert_eq!(read, Some(expected));
        }

        #[test]
        fn graphics_cards_get_the_name_from_the_shop() {
            let list = "00:02.0 \"VGA compatible controller\" \"Intel Corporation\" \"Alder Lake-P GT2 [Iris Xe Graphics]\" -r0c \"Dell\" \"Device 0b00\"\n\
                        03:00.0 \"VGA compatible controller\" \"Advanced Micro Devices, Inc. [AMD/ATI]\" \"Navi 23 [Radeon RX 6600]\" -rc7 \"X\" \"Y\"\n";
            assert_eq!(
                pci_name(list, "0000:03:00.0").unwrap(),
                "AMD Radeon RX 6600"
            );
            assert_eq!(
                pci_name(list, "0000:00:02.0").unwrap(),
                "Intel Iris Xe Graphics"
            );
            assert_eq!(pci_name(list, "0000:09:00.0"), None);
        }
    }
}

/// What a Mac has.
#[cfg(target_os = "macos")]
mod machine {
    use super::{Gpu, Ram, output};

    fn sysctl(name: &str) -> Option<String> {
        let text = output("sysctl", &["-n", name])?;
        Some(text.trim().to_owned()).filter(|t| !t.is_empty())
    }

    pub fn ram() -> Option<Ram> {
        let total = sysctl("hw.memsize")?.parse().ok()?;
        parse_ram(total, &output("vm_stat", &[])?)
    }

    /// Counts like the Activity Monitor: files that are only kept to open them faster are free.
    fn parse_ram(total: u64, vm_stat: &str) -> Option<Ram> {
        let page: u64 = vm_stat
            .split_once("page size of ")?
            .1
            .split_whitespace()
            .next()?
            .parse()
            .ok()?;
        let get = |name: &str| -> Option<u64> {
            let line = vm_stat.lines().find(|l| l.starts_with(name))?;
            let pages = line.rsplit_once(':')?.1.trim().trim_end_matches('.');
            Some(pages.parse::<u64>().ok()? * page)
        };
        let apps = get("Anonymous pages:")?.saturating_sub(get("Pages purgeable:")?);
        let used = apps + get("Pages wired down:")? + get("Pages occupied by compressor:")?;
        Some(Ram {
            total,
            free: total.saturating_sub(used),
        })
    }

    pub fn cpu() -> Option<String> {
        sysctl("machdep.cpu.brand_string")
    }

    /// Apple's own chips have the graphics inside and share the RAM with it. On Macs with an Intel
    /// processor, Ollama doesn't use the graphics card, so it would not help to show one.
    pub fn gpus() -> Vec<Gpu> {
        cpu()
            .filter(|name| name.starts_with("Apple "))
            .map(|name| Gpu { name, vram: None })
            .into_iter()
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn ram_is_read() {
            let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
                        Pages free:                                    6866.\n\
                        Pages wired down:                                20.\n\
                        Pages purgeable:                                  5.\n\
                        \"Translation faults\":                    31111895901.\n\
                        Anonymous pages:                                 25.\n\
                        Pages stored in compressor:                     999.\n\
                        Pages occupied by compressor:                    10.\n";
            let expected = Ram {
                total: 100 * 16384,
                free: 50 * 16384,
            };
            assert_eq!(parse_ram(100 * 16384, text), Some(expected));
            assert_eq!(parse_ram(100, "something else"), None);
        }

        #[test]
        fn this_mac_is_known() {
            assert!(cpu().is_some());
            assert_eq!(gpus().len(), usize::from(cfg!(target_arch = "aarch64")));
        }
    }
}

#[cfg(windows)]
mod os {
    use super::{Gpu, Ram};
    use std::{
        ffi::OsStr,
        fs, io,
        os::windows::{ffi::OsStrExt, io::AsRawHandle, process::CommandExt},
        path::{Path, PathBuf},
        process::{Child, Command},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE},
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
                SetInformationJobObject,
            },
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_ANY, RegGetValueW},
            SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };

    /// Programs would open a black window without this.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    /// The folder in which apps keep their data.
    pub fn data_dir() -> PathBuf {
        std::env::var_os("LOCALAPPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from)
    }

    /// The user's own folder is private already.
    pub fn create_private_dir(dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)
    }

    /// The hour on the user's clock.
    pub fn local_hour() -> u32 {
        // SAFETY: the pointer is valid, and the function only writes to it.
        let time = unsafe {
            let mut time = std::mem::zeroed();
            GetLocalTime(&raw mut time);
            time
        };
        time.wHour.into()
    }

    pub fn open(url: &str) -> io::Result<()> {
        let (verb, url) = (wide("open"), wide(url));
        // SAFETY: both texts end with a zero and live until the call is over.
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                url.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        // Numbers up to 32 are errors.
        if result as usize > 32 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn hide_window(command: &mut Command) {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    pub fn ram() -> Option<Ram> {
        // SAFETY: the structure says how big it is, as the function needs.
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            (GlobalMemoryStatusEx(&raw mut status) != 0).then_some(Ram {
                total: status.ullTotalPhys,
                free: status.ullAvailPhys,
            })
        }
    }

    /// Reads a value of any kind from the registry.
    fn registry(key: &str, name: &str) -> Option<Vec<u8>> {
        let (key, name) = (wide(key), wide(name));
        let mut data = vec![0u8; 1024];
        let mut size = data.len() as u32;
        // SAFETY: the texts end with a zero, and `size` is the size of `data`.
        let result = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_ANY,
                null_mut(),
                data.as_mut_ptr().cast(),
                &raw mut size,
            )
        };
        (result == ERROR_SUCCESS).then(|| {
            data.truncate(size as usize);
            data
        })
    }

    fn registry_text(key: &str, name: &str) -> Option<String> {
        let data = registry(key, name)?;
        let units: Vec<u16> = data
            .as_chunks()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|u| *u != 0)
            .collect();
        let text = String::from_utf16_lossy(&units).trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    pub fn cpu() -> Option<String> {
        registry_text(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        )
    }

    /// Every graphics driver writes its name and its memory here.
    pub fn gpus() -> Vec<Gpu> {
        let found = super::nvidia();
        if !found.is_empty() {
            return found;
        }
        let class =
            r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        (0..16)
            .filter_map(|n| {
                let key = format!(r"{class}\{n:04}");
                let name = registry_text(&key, "DriverDesc")?;
                let vram = registry(&key, "HardwareInformation.qwMemorySize")
                    .and_then(|d| Some(u64::from_le_bytes(d.get(..8)?.try_into().ok()?)));
                // The driver that Windows uses when there is no real one.
                (!name.contains("Basic Display")).then_some(Gpu { name, vram })
            })
            .collect()
    }

    pub fn free_disk() -> Option<u64> {
        let dir = wide(data_dir());
        let mut free = 0;
        // SAFETY: the text ends with a zero, and only `free` is written to.
        let done =
            unsafe { GetDiskFreeSpaceExW(dir.as_ptr(), &raw mut free, null_mut(), null_mut()) };
        (done != 0).then_some(free)
    }

    /// Makes sure that `command` has no window of its own.
    pub fn prepare(command: &mut Command) {
        hide_window(command);
    }

    /// Ends a program, and everything that it started, when it is dropped or when this app ends.
    pub struct Leash(HANDLE);

    // SAFETY: a handle is only a number, and it is used by one thread at a time.
    unsafe impl Send for Leash {}

    impl Leash {
        pub fn new(child: &Child) -> io::Result<Self> {
            // SAFETY: the job was just made, the structure has the size that is given, and the
            // child's handle is valid as long as `child` is.
            unsafe {
                let job = CreateJobObjectW(null(), null());
                if job.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let leash = Leash(job);
                let mut limit: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let done = SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    (&raw const limit).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                ) != 0
                    && AssignProcessToJobObject(job, child.as_raw_handle()) != 0;
                if done {
                    Ok(leash)
                } else {
                    Err(io::Error::last_os_error())
                }
            }
        }
    }

    impl Drop for Leash {
        fn drop(&mut self) {
            // SAFETY: the handle is valid and is not used again.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Windows can't ask a program without a window to stop. It is ended instead, which is safe,
    /// because Ollama writes its files completely before it uses them.
    pub fn ask_to_stop(_: &Child) -> bool {
        false
    }

    /// Nothing here needs it on Windows.
    pub fn is_admin() -> bool {
        false
    }

    pub fn is_program(file: &Path) -> bool {
        file.is_file()
    }
}

/// Where Ollama can be when the PATH doesn't include it.
pub fn ollama_places() -> Vec<PathBuf> {
    let from = |name: &str, rest: &str| std::env::var_os(name).map(|v| PathBuf::from(v).join(rest));
    if cfg!(windows) {
        [
            from("LOCALAPPDATA", r"Programs\Ollama"),
            from("ProgramFiles", "Ollama"),
        ]
        .into_iter()
        .flatten()
        .collect()
    } else {
        let mac = "Applications/Ollama.app/Contents/Resources";
        [
            "/usr/local/bin",
            "/usr/bin",
            "/opt/ollama/bin",
            "/snap/bin",
            // Homebrew on a Mac. Apps that are not opened in a terminal don't have it in the PATH.
            "/opt/homebrew/bin",
        ]
        .into_iter()
        .map(PathBuf::from)
        .chain(from("HOME", ".local/bin"))
        .chain([PathBuf::from("/").join(mac)])
        .chain(from("HOME", mac))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    #[test]
    fn this_computer_is_known() {
        assert!(ram().is_some_and(|r| r.total > r.free && r.free > 0));
        assert!(local_hour() < 24);
        let computer = Computer::look();
        assert!(
            computer
                .cpu
                .is_none_or(|c| c.threads > 0 && !c.name.is_empty())
        );
    }

    #[test]
    fn a_graphics_card_makes_models_fast() {
        let laptop = Room {
            ram: 8 * GB,
            vram: 0,
            ..Room::default()
        };
        assert_eq!(laptop.fit(2 * GB), Fit::Good);
        assert_eq!(laptop.fit(9 * GB), Fit::TooBig);
        assert!(matches!(laptop.fit(6 * GB), Fit::Tight(left) if left == 2 * GB));

        assert_eq!(laptop.context(), 4096);

        let gaming = Room {
            ram: 16 * GB,
            vram: 8 * GB,
            ..Room::default()
        };
        assert_eq!(gaming.context(), 8192);
        assert_eq!(gaming.fit(6 * GB), Fit::Fast);
        assert_eq!(gaming.fit(12 * GB), Fit::Good, "both share the work");
        let big = Room {
            ram: 64 * GB,
            vram: 0,
            ..Room::default()
        };
        assert_eq!(big.fit(45 * GB), Fit::Slow);
        // The little memory of a chip inside the processor doesn't count.
        assert_eq!(
            Room {
                ram: 8 * GB,
                vram: GB,
                ..Room::default()
            }
            .usable_vram(),
            0
        );
    }

    #[test]
    fn what_the_user_types_wins() {
        let ram = Some(Ram {
            total: 8 * GB,
            free: GB,
        });
        let computer = Computer {
            gpu: Some(Gpu {
                name: "X".into(),
                vram: Some(4 * GB),
            }),
            ..Computer::default()
        };
        let room = |correction| Room::new(ram, Some(&computer), correction).unwrap();
        assert_eq!(room(Correction::default()).vram, 4 * GB);
        let typed = Correction {
            ram_gb: Some(32.0),
            vram_gb: Some(12.0),
        };
        assert_eq!(
            room(typed),
            Room {
                ram: 32 * GB,
                vram: 12 * GB,
                ..Room::default()
            }
        );
        assert_eq!(Room::new(None, None, Correction::default()), None);
        assert!(Room::new(None, None, typed).is_some());
    }

    #[test]
    fn apple_chips_share_the_ram() {
        let room = |chip: &str, ram, correction| {
            let computer = Computer {
                cpu: Some(Cpu {
                    name: chip.into(),
                    threads: 8,
                }),
                ..Computer::default()
            };
            let ram = Ram {
                total: ram * GB,
                free: GB,
            };
            Room::new(Some(ram), Some(&computer), correction).unwrap()
        };
        let none = Correction::default();
        let typed = Correction {
            vram_gb: Some(16.0),
            ..none
        };
        assert_eq!(room("Apple M3", 16, typed).vram, 0, "it is the same memory");
        assert_eq!(room("Apple M3", 16, none).fit(9 * GB), Fit::Good);
        assert_eq!(room("Apple M3", 32, none).fit(20 * GB), Fit::Slow);
        assert_eq!(room("Apple M3 Pro", 36, none).fit(20 * GB), Fit::Good);
        assert_eq!(room("Apple M3 Max", 64, none).fit(45 * GB), Fit::Good);
        assert_eq!(
            room("Intel Core i7-9750H", 64, none).fit(45 * GB),
            Fit::Slow
        );
    }

    #[test]
    fn names_are_easy_to_read() {
        assert_eq!(
            tidy("11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz"),
            "11th Gen Intel Core i5-1135G7"
        );
        assert_eq!(
            tidy("AMD Ryzen 5 5600X 6-Core Processor "),
            "AMD Ryzen 5 5600X 6-Core"
        );
        let found = parse_nvidia("NVIDIA GeForce RTX 3060, 12288\nX, [N/A]\n\n");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].vram, Some(12 << 30));
        assert_eq!(found[1].vram, None);
    }

    #[test]
    fn only_web_links_are_opened() {
        assert!(open_link("file:///etc/passwd").is_err());
        assert!(open_link("--help").is_err());
    }
}
