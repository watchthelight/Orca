// <wtl> project: orca | file: crates/players/src/win/raw/routes.rs | author: watchthelight </wtl>
//! Active render and Discord capture sessions only. No stream is initialized or started.
use super::{ComScope, exe_name, plays_for};
use orca_protocol::ProviderKind;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{Interface, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Bluetooth,
    Stereo,
    HandsFree,
    Usb,
    HdAudio,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output {
    pub transport: Transport,
    /// Current Windows engine processing interval, not headphone delay.
    pub period_us: Option<u32>,
}

impl Output {
    /// Bluetooth component only. PipeWire's fallback for conventional A2DP
    /// and HFP codecs. No codec or wireless latency can be inferred from USB.
    pub fn bluetooth_ms(self) -> Option<u16> {
        match self.transport {
            Transport::Stereo => Some(125),
            Transport::HandsFree => Some(20),
            Transport::Usb | Transport::HdAudio => Some(0),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outputs {
    pub music: Option<Output>,
    pub discord: Option<Output>,
    /// A unique active Discord capture endpoint. No audio samples are read.
    pub mic: Option<Output>,
    pub shared: bool,
}

impl Outputs {
    pub fn listener_ms(self) -> i16 {
        if self.shared {
            return 0;
        }
        match (
            self.music.and_then(Output::bluetooth_ms),
            self.discord.and_then(Output::bluetooth_ms),
        ) {
            (Some(m), Some(d)) => d as i16 - m as i16,
            _ => 0,
        }
    }
}

fn transport(parent: &str, channels: u16) -> Option<Transport> {
    let id = parent.to_ascii_uppercase();
    let bus = id.split('\\').next()?;
    Some(match bus {
        "BTHENUM"
            if id.starts_with("BTHENUM\\{0000110B-0000-1000-8000-00805F9B34FB}")
                && channels == 2 =>
        {
            Transport::Stereo
        }
        "BTHHFENUM" if channels == 1 => Transport::HandsFree,
        "BTHENUM" | "BTHHFENUM" | "BTHLEDEVICE" | "BTHLE" | "BTH" | "BTHLEAUDIO" => {
            Transport::Bluetooth
        }
        "USB" => Transport::Usb,
        "HDAUDIO" | "INTELAUDIO" => Transport::HdAudio,
        _ => return None,
    })
}

fn hardware(device: &IMMDevice, channels: u16) -> Option<Transport> {
    // SAFETY: copy the COM string before release. CM takes a terminated
    // instance path and fills a bounded buffer for each present ancestor.
    unsafe {
        let id = device.GetId().ok()?;
        let text = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        let path = format!("SWD\\MMDEVAPI\\{}\0", text.ok()?).encode_utf16().collect::<Vec<_>>();
        let mut node = 0;
        if CM_Locate_DevNodeW(&mut node, PCWSTR(path.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
            != CR_SUCCESS
        {
            return None;
        }
        for _ in 0..6 {
            let mut parent = 0;
            let mut buf = [0; MAX_DEVICE_ID_LEN as usize];
            if CM_Get_Parent(&mut parent, node, 0) != CR_SUCCESS
                || CM_Get_Device_IDW(parent, &mut buf, 0) != CR_SUCCESS
            {
                break;
            }
            let end = buf.iter().position(|c| *c == 0)?;
            if let Some(bus) = transport(&String::from_utf16_lossy(&buf[..end]), channels) {
                return Some(bus);
            }
            node = parent;
        }
    }
    None
}

fn period(device: &IMMDevice) -> Option<(u16, u32)> {
    // SAFETY: the engine allocates the format. Copy the packed scalar fields
    // before freeing it. Querying the period needs no client initialization.
    unsafe {
        let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None).ok()?;
        let mut format = std::ptr::null_mut();
        let mut frames = 0;
        client.GetCurrentSharedModeEnginePeriod(&mut format, &mut frames).ok()?;
        let wave = format.as_ref()?;
        let (channels, rate) = (wave.nChannels, wave.nSamplesPerSec);
        CoTaskMemFree(Some(format.cast()));
        let us = (u64::from(frames) * 1_000_000).checked_div(u64::from(rate))?;
        Some((channels, u32::try_from(us).ok()?))
    }
}

fn describe(device: &IMMDevice) -> Output {
    let timing = period(device);
    Output {
        transport: hardware(device, timing.map_or(0, |v| v.0)).unwrap_or(Transport::Unknown),
        period_us: timing.map(|v| v.1),
    }
}

// A browser name is shared with unrelated windows. Only follow a process
// tree Orca launched, and check creation time in case Windows recycled the PID.
static WEB: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<ProviderKind, (u32, u64)>>,
> = std::sync::LazyLock::new(Default::default);

fn created(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let [mut birth, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: each output is separate. Close the process handle on both paths.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = GetProcessTimes(handle, &mut birth, &mut exit, &mut kernel, &mut user);
        let _ = CloseHandle(handle);
        result.ok()?;
    }
    Some((u64::from(birth.dwHighDateTime) << 32) | u64::from(birth.dwLowDateTime))
}

pub(in crate::win) fn web_started(provider: ProviderKind, pid: u32) {
    if let Ok(mut web) = WEB.lock() {
        web.remove(&provider);
        if let Some(at) = created(pid) {
            web.insert(provider, (pid, at));
        }
    }
}

fn web_processes(provider: ProviderKind) -> Option<Vec<u32>> {
    let (pid, at) = *WEB.lock().ok()?.get(&provider)?;
    (created(pid) == Some(at)).then(|| super::process_tree(pid))
}

fn owners(
    device: &IMMDevice,
    program: Option<&str>,
    web: &[u32],
) -> windows::core::Result<(bool, bool)> {
    let (mut music, mut discord) = (false, false);
    // SAFETY: COM stays on the enumerating thread. A process or session can
    // disappear between calls. Never use the default endpoint as a proxy.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        for index in 0..list.GetCount()? {
            let Ok(control) = list.GetSession(index) else { continue };
            if control.GetState().ok() != Some(AudioSessionStateActive) {
                continue;
            }
            let Ok(control) = control.cast::<IAudioSessionControl2>() else { continue };
            let Ok(pid) = control.GetProcessId() else { continue };
            if pid == 0 {
                continue;
            }
            let Some(name) = exe_name(pid) else { continue };
            music |= program.is_some_and(|p| plays_for(p, &name)) || web.contains(&pid);
            discord |= super::is_discord(&name);
        }
    }
    Ok((music, discord))
}

fn resolve(found: &[(bool, bool, Output)]) -> Outputs {
    let unique = |music: bool| {
        let mut matches = found.iter().enumerate().filter(|(_, r)| if music { r.0 } else { r.1 });
        let (index, entry) = matches.next()?;
        matches.next().is_none().then_some((index, entry.2))
    };
    let (m, d) = (unique(true), unique(false));
    Outputs {
        shared: m.zip(d).is_some_and(|(a, b)| a.0 == b.0),
        music: m.map(|v| v.1),
        discord: d.map(|v| v.1),
        mic: None,
    }
}

fn scan(provider: ProviderKind, inspect: bool) -> windows::core::Result<Vec<(bool, bool, Output)>> {
    let _com = ComScope::enter();
    let program = super::super::program(provider);
    let web = web_processes(provider).unwrap_or_default();
    let mut found = Vec::new();
    // SAFETY: each COM interface is local and drops before the apartment.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let device = list.Item(i)?;
            let (music, discord) = owners(&device, program, &web)?;
            if music || discord || inspect {
                found.push((music, discord, describe(&device)));
            }
        }
    }
    Ok(found)
}

fn discord_input() -> windows::core::Result<Option<Output>> {
    let _com = ComScope::enter();
    let mut mic = None;
    // SAFETY: local COM objects only. Inspect the sessions Discord already has
    // open, including non-default inputs. Do not open a capture stream.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let device = list.Item(i)?;
            if owners(&device, None, &[])?.1 {
                if mic.is_some() {
                    return Ok(None);
                }
                mic = Some(describe(&device));
            }
        }
    }
    Ok(mic)
}

/// Blocking. Browser sessions cannot be identified by the shared Edge name.
pub fn render_outputs(provider: ProviderKind) -> Outputs {
    let mut routes = resolve(&scan(provider, false).unwrap_or_default());
    routes.mic = discord_input().ok().flatten();
    routes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_shared_missing_and_ambiguous_routes() {
        let out = |transport| Output { transport, period_us: Some(10000) };
        let bt = out(Transport::Stereo);
        let usb = out(Transport::Usb);
        assert_eq!(resolve(&[(true, true, bt)]).listener_ms(), 0);
        assert_eq!(resolve(&[(true, false, bt), (false, true, usb)]).listener_ms(), -125);
        assert_eq!(resolve(&[(true, false, usb), (false, true, bt)]).listener_ms(), 125);
        assert_eq!(resolve(&[(true, false, bt)]).listener_ms(), 0);
        assert_eq!(resolve(&[(true, true, bt), (true, false, usb)]).music, None);
        assert!(!resolve(&[(true, false, usb), (false, true, usb)]).shared);
        assert_eq!(transport("USB\\BT HEADSET", 2), Some(Transport::Usb));
        let stereo = "BTHENUM\\{0000110B-0000-1000-8000-00805F9B34FB}_VID";
        assert_eq!(transport(stereo, 2), Some(Transport::Stereo));
        assert_eq!(transport(stereo, 1), Some(Transport::Bluetooth));
        assert_eq!(transport("BTHHFENUM\\BTHHFPAUDIO", 1), Some(Transport::HandsFree));
        assert_eq!(out(Transport::Bluetooth).bluetooth_ms(), None);
    }

    #[test]
    #[ignore = "read-only Windows render endpoint inventory"]
    fn live_render_routes() {
        let entries = scan(ProviderKind::Spotify, true).expect("render endpoints");
        println!("(Spotify, Discord, Windows output) {entries:?}");
        println!("Active routes {:?}", resolve(&entries));
    }
}
