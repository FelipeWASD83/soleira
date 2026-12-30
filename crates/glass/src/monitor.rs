//! The monitors: where they are, how big their pixels are, which graphics card draws them and how bright white is.

use crate::gpu::{factory, text16};
use std::mem::size_of;
use windows::core::Interface;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LUID, POINT, RECT};
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter1, IDXGIOutput6};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

#[derive(Clone)]
pub struct Monitor {
    pub handle: HMONITOR,
    /// the place it has now ("\\\\.\\DISPLAY1"), which changes when monitors come and go
    pub name: String,
    /// who it is: the path of the device, the same after it is unplugged and plugged back in the same port
    pub id: String,
    /// maker and product, the same in any port; two equal monitors have the same
    pub model: u32,
    /// what people call it
    pub label: String,
    pub main: bool,
    pub rect: RECT,
    /// without the taskbar
    pub work: RECT,
    /// 1.0 = 96 dpi
    pub scale: f32,
    pub hertz: f32,
    /// the card this monitor is plugged into: the glass is drawn there, so nothing crosses from one card to another
    pub adapter: Option<IDXGIAdapter1>,
    pub luid: LUID,
    /// HDR is on: the desktop is mixed in linear light and its white is `white` times 80 nits
    pub hdr: bool,
    pub white: f32,
    /// brightest the panel says it can show, in nits (0 = unknown)
    pub peak: f32,
}

// HMONITOR is a number, and the adapter is free-threaded
unsafe impl Send for Monitor {}

impl std::fmt::Debug for Monitor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let r = &self.rect;
        write!(f, "{} {}x{} at ({}, {}) x{:.2} {:.0} Hz{}", self.name, r.right - r.left, r.bottom - r.top, r.left, r.top, self.scale, self.hertz, if self.hdr { format!(" HDR white {:.0} nits, peak {:.0}", self.white * 80.0, self.peak) } else { String::new() })
    }
}

/// What Windows knows about each display that is on.
#[derive(Default, Clone)]
struct Known {
    name: String,
    hertz: f32,
    /// white of the desktop in units of 80 nits
    white: f32,
    id: String,
    model: u32,
    label: String,
}

fn known() -> Vec<Known> {
    let mut out = Vec::new();
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return out;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return out;
        }
        for p in &paths[..np as usize] {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: p.sourceInfo.adapterId,
                id: p.sourceInfo.id,
            };
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 {
                continue;
            }
            let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                    size: size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                    adapterId: p.targetInfo.adapterId,
                    id: p.targetInfo.id,
                },
                SDRWhiteLevel: 1000,
            };
            let level = if DisplayConfigGetDeviceInfo(&mut white.header) == 0 { white.SDRWhiteLevel as f32 / 1000.0 } else { 1.0 };
            let r = p.targetInfo.refreshRate;
            let mut who = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: p.targetInfo.adapterId,
                    id: p.targetInfo.id,
                },
                ..Default::default()
            };
            let told = DisplayConfigGetDeviceInfo(&mut who.header) == 0;
            out.push(Known {
                name: text16(&source.viewGdiDeviceName),
                hertz: r.Numerator as f32 / r.Denominator.max(1) as f32,
                white: level.clamp(0.5, 20.0),
                id: if told { text16(&who.monitorDevicePath) } else { String::new() },
                model: if told { (who.edidManufactureId as u32) << 16 | who.edidProductCodeId as u32 } else { 0 },
                label: if told { text16(&who.monitorFriendlyDeviceName) } else { String::new() },
            });
        }
    }
    out
}

pub fn all() -> Vec<Monitor> {
    let mut list = Vec::new();
    let Ok(f) = factory() else { return list };
    let known = known();
    for i in 0.. {
        let Ok(adapter) = (unsafe { f.EnumAdapters1(i) }) else { break };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        for o in 0.. {
            let Ok(output) = (unsafe { adapter.EnumOutputs(o) }) else { break };
            let Ok(d) = output.cast::<IDXGIOutput6>().and_then(|o| unsafe { o.GetDesc1() }) else { continue };
            if !d.AttachedToDesktop.as_bool() {
                continue;
            }
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            unsafe {
                if !GetMonitorInfoW(d.Monitor, &mut info).as_bool() {
                    continue;
                }
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = unsafe { GetDpiForMonitor(d.Monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
            let name = text16(&d.DeviceName);
            let who = known.iter().find(|k| k.name == name).cloned().unwrap_or(Known { hertz: 60.0, white: 1.0, ..Default::default() });
            let hdr = d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
            list.push(Monitor {
                handle: d.Monitor,
                id: if who.id.is_empty() { name.clone() } else { who.id },
                name,
                model: who.model,
                label: who.label,
                main: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                rect: info.rcMonitor,
                work: info.rcWork,
                scale: dx as f32 / 96.0,
                hertz: who.hertz,
                adapter: Some(adapter.clone()),
                luid: desc.AdapterLuid,
                hdr,
                white: if hdr { who.white } else { 1.0 },
                peak: d.MaxLuminance,
            });
        }
    }
    list
}

fn of(handle: HMONITOR) -> Option<Monitor> {
    let list = all();
    list.iter().find(|m| m.handle == handle).or(list.first()).cloned()
}

pub fn at_point(x: i32, y: i32) -> Option<Monitor> {
    of(unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) })
}

pub fn of_window(hwnd: HWND) -> Option<Monitor> {
    of(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) })
}
