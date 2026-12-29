//! Use the NVIDIA tray owners and Explorer's cached artwork until the driver sends a live icon.
//! Activation goes through the Windows notification area's own accessible buttons.
use super::*;
use crate::util::{reg_bytes, reg_keys, reg_text, reg_u32};
use std::time::Duration;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Registry::HKEY_CURRENT_USER as HKCU;
use windows::Win32::UI::Accessibility::*;

const ROOT: &str = r"Control Panel\NotifyIconSettings";
const SETTINGS: &str = "nvidia:settings";
const GPU: &str = "nvidia:gpu";
const DISPLAY: &str = "nvidia:display";

pub(super) fn snapshot(windows: &[isize]) -> Vec<Icon> {
    let mut owners = HashMap::new();
    for &w in windows {
        let key = match crate::wins::class(hwnd(w)).as_str() {
            "OptimusIconWindowClass" => GPU,
            "NotificationIconWindowClass" => SETTINGS,
            c if c.starts_with("ACEIconWindowClass-") => DISPLAY,
            _ => continue,
        };
        owners.insert(key, w);
    }
    if owners.is_empty() {
        return vec![];
    }
    let mut icons = vec![];
    for entry in reg_keys(HKCU, ROOT) {
        let path = format!(r"{ROOT}\{entry}");
        let exe = reg_text(HKCU, &path, "ExecutablePath").unwrap_or_default().to_ascii_lowercase();
        if !exe.ends_with(r"\nvcontainer.exe") && !exe.ends_with(r"\nvdisplay.container.exe") {
            continue;
        }
        let guid = reg_text(HKCU, &path, "IconGuid").unwrap_or_default().to_ascii_uppercase();
        let (key, tip) = match guid.as_str() {
            "{D36B22A6-995E-4340-8339-3DE08C6840DF}" => (GPU, "NVIDIA GPU Activity"),
            "{7120A42D-CB02-4A51-B3B5-58E36E8B14E1}" => (DISPLAY, "Manage Display mode"),
            _ if reg_u32(HKCU, &path, "UID") == Some(1051) && exe.ends_with(r"\nvdisplay.container.exe") => (SETTINGS, "NVIDIA Settings"),
            _ => continue,
        };
        let Some(&owner) = owners.get(key) else { continue };
        let Some(bytes) = reg_bytes(HKCU, &path, "IconSnapshot") else { continue };
        let Ok(pic) = image::decode(&bytes, 32) else { continue };
        owners.remove(key);
        icons.push(Icon { hwnd: owner, pin_key: key.into(), tip: tip.into(), image: Some(pic.into()), ..Default::default() });
    }
    icons.sort_by_key(|i| i.pin_key.clone());
    icons
}

fn label(s: &str) -> Option<&'static str> {
    if s == "NVIDIA Settings" || s == "NVIDIA App" {
        Some(SETTINGS)
    } else if s == "Manage Display mode" {
        Some(DISPLAY)
    } else if s.starts_with("NVIDIA ") && s.contains("GPU") {
        Some(GPU)
    } else {
        None
    }
}

type Button = IUIAutomationInvokePattern;
unsafe fn read_buttons(ui: &IUIAutomation, w: HWND, map: &mut HashMap<String, Button>) -> Result<Option<Button>> {
    let tree = ui.ElementFromHandle(w)?.FindAll(TreeScope_Descendants, &ui.CreateTrueCondition()?)?;
    let mut more = None;
    for n in 0..tree.Length()? {
        let Ok(el) = tree.GetElement(n) else { continue };
        if el.CurrentClassName().unwrap_or_default().to_string() != "SystemTray.NormalButton" {
            continue;
        }
        let name = el.CurrentName().unwrap_or_default().to_string();
        let Ok(button) = el.GetCurrentPatternAs::<Button>(UIA_InvokePatternId) else { continue };
        if let Some(key) = label(&name) {
            map.insert(key.into(), button);
        } else if name.eq_ignore_ascii_case("Show hidden icons") {
            more = Some(button);
        }
    }
    Ok(more)
}

unsafe fn discover(map: &mut HashMap<String, Button>, key: &str) -> Result<()> {
    let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
    let bar = explorer().ok_or_else(|| Error::from(E_FAIL))?;
    let panel = FindWindowExW(Some(bar), None, w!("Windows.UI.Composition.DesktopWindowContentBridge"), None).unwrap_or(bar);
    let more = read_buttons(&ui, panel, map)?;
    if map.contains_key(key) {
        return Ok(());
    }
    let popup = || FindWindowW(w!("TopLevelWindowForOverflowXamlIsland"), None).ok().filter(|h| crate::wins::pid(*h) == crate::wins::pid(bar) && IsWindowVisible(*h).as_bool());
    let opened = popup().is_none();
    if opened {
        more.as_ref().ok_or_else(|| Error::from(E_FAIL))?.Invoke()?;
    }
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(50));
        if let Some(w) = popup() {
            let _ = read_buttons(&ui, w, map);
            if map.contains_key(key) {
                break;
            }
        }
    }
    if opened && popup().is_some() {
        if let Some(b) = more {
            let _ = b.Invoke();
        }
    }
    Ok(())
}

pub(super) fn activate(key: String) {
    static WORKER: OnceLock<std::sync::mpsc::Sender<String>> = OnceLock::new();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        crate::util::thread("nvidia tray", move || unsafe {
            let mut map = HashMap::<String, Button>::new();
            for key in rx {
                if map.get(&key).is_some_and(|b| b.Invoke().is_ok()) {
                    continue;
                }
                map.clear();
                let _ = discover(&mut map, &key);
                if let Some(button) = map.get(&key) {
                    std::thread::sleep(Duration::from_millis(160));
                    let _ = button.Invoke();
                }
            }
        });
        tx
    });
    let _ = tx.send(key);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels() {
        assert_eq!(label("NVIDIA Settings"), Some(SETTINGS));
        assert_eq!(label("Manage Display mode"), Some(DISPLAY));
        assert_eq!(label("NVIDIA GeForce RTX 5060 Laptop GPU (Inactive)"), Some(GPU));
        assert_eq!(label("Other GPU utility"), None);
    }
    #[test]
    #[ignore = "Requires an interactive Windows desktop with NVIDIA icons"]
    fn live_controls() {
        unsafe {
            use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let mut map = HashMap::new();
            discover(&mut map, DISPLAY).unwrap();
            for name in [SETTINGS, DISPLAY, GPU] {
                assert!(map.contains_key(name), "{name}");
            }
        }
    }
}
