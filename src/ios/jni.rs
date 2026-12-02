//! Small UIKit bridges used by the shared mobile code. The name is kept
//! from the Android module so the editor's `crate::android::...` calls stay
//! platform-neutral; nothing here is JNI.

use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

pub type Result<T> = std::result::Result<T, String>;
pub type KeyboardAnswer = Arc<Mutex<Option<Result<i32>>>>;
pub type ClipboardAnswer = Arc<Mutex<Option<Result<Option<String>>>>>;

/// Last keyboard height in physical pixels, updated by the UIKit
/// notification observer installed in [`install`].
static KEYBOARD_PX: AtomicI32 = AtomicI32::new(0);

fn cls(name: &std::ffi::CStr) -> &'static AnyClass {
    AnyClass::get(name).unwrap_or_else(|| panic!("Objective-C class {:?} is unavailable", name))
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

/// Installs the keyboard frame observer. Safe to call once at start.
pub fn install() {
    use block2::RcBlock;
    use objc2_foundation::NSNotificationCenter;
    let center = NSNotificationCenter::defaultCenter();
    let name = ns("UIKeyboardWillChangeFrameNotification");
    let block = RcBlock::new(move |note: *mut AnyObject| {
        if note.is_null() {
            return;
        }
        unsafe {
            let info: *mut AnyObject = msg_send![note, userInfo];
            if info.is_null() {
                return;
            }
            let key = ns("UIKeyboardFrameEndUserInfoKey");
            let value: *mut AnyObject = msg_send![info, objectForKey: &*key];
            if value.is_null() {
                return;
            }
            let rect: NSRect = msg_send![value, CGRectValue];
            let screen: *mut AnyObject = msg_send![cls(c"UIScreen"), mainScreen];
            let scale: f64 = if screen.is_null() { 1.0 } else { msg_send![screen, scale] };
            let px = (rect.size.height * scale).round() as i32;
            KEYBOARD_PX.store(px.max(0), Ordering::Relaxed);
        }
    });
    unsafe {
        let _: *mut AnyObject = msg_send![
            &*center,
            addObserverForName: &*name,
            object: std::ptr::null::<AnyObject>(),
            queue: std::ptr::null::<AnyObject>(),
            usingBlock: RcBlock::as_ptr(&block)
        ];
    }
    // The notification center copies the block; keep our RcBlock alive too.
    std::mem::forget(block);
}

pub fn keyboard_height_later() -> KeyboardAnswer {
    let slot: KeyboardAnswer = Arc::new(Mutex::new(None));
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ok(KEYBOARD_PX.load(Ordering::Relaxed)));
    slot
}

pub fn clipboard_set(text: &str) -> Result<()> {
    unsafe {
        let pb: *mut AnyObject = msg_send![cls(c"UIPasteboard"), generalPasteboard];
        if pb.is_null() {
            return Err("UIPasteboard is unavailable".into());
        }
        let value = ns(text);
        let _: () = msg_send![pb, setString: &*value];
        Ok(())
    }
}

pub fn clipboard_get_now() -> Result<Option<String>> {
    unsafe {
        let pb: *mut AnyObject = msg_send![cls(c"UIPasteboard"), generalPasteboard];
        if pb.is_null() {
            return Err("UIPasteboard is unavailable".into());
        }
        let value: Option<Retained<NSString>> = msg_send![pb, string];
        Ok(value.map(|s| s.to_string()))
    }
}

pub fn clipboard_get_later() -> ClipboardAnswer {
    let slot: ClipboardAnswer = Arc::new(Mutex::new(None));
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(clipboard_get_now());
    slot
}

pub fn open_url(url: &str) -> Result<()> {
    unsafe {
        let app: *mut AnyObject = msg_send![cls(c"UIApplication"), sharedApplication];
        if app.is_null() {
            return Err("UIApplication is unavailable".into());
        }
        let string = ns(url);
        let url_obj: Option<Retained<AnyObject>> = msg_send![cls(c"NSURL"), URLWithString: &*string];
        let Some(url_obj) = url_obj else {
            return Err(format!("invalid URL {url}"));
        };
        let ok: bool = msg_send![app, openURL: &*url_obj];
        if ok { Ok(()) } else { Err(format!("iOS refused to open {url}")) }
    }
}

pub fn display_refresh_rate() -> Result<f32> {
    unsafe {
        let screen: *mut AnyObject = msg_send![cls(c"UIScreen"), mainScreen];
        if screen.is_null() {
            return Err("UIScreen is unavailable".into());
        }
        let hz: i64 = msg_send![screen, maximumFramesPerSecond];
        Ok(hz as f32)
    }
}

pub fn network_available() -> Result<bool> {
    // The content download retries on its own; a false negative here would
    // only delay it. Reachability is added by the app delegate when needed.
    Ok(true)
}

pub fn has_storage_access() -> bool {
    true
}

pub fn request_storage_access() -> Result<()> {
    Ok(())
}

pub fn sdk_int() -> i32 {
    0
}

/// Exports a file to Documents/Exports, where the Files app can see it.
pub fn export_download(name: &str, _mime: &str, bytes: &[u8]) -> Result<String> {
    let dir = super::data_dir().join("Exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(name);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

pub fn relaunch() -> Result<()> {
    Err("iOS apps are restarted by the user, not relaunched by the app".into())
}

/// Unused on iOS: the safe area comes from `UIView.safeAreaInsets`.
pub type CutoutAnswer = Arc<Mutex<Option<Result<[i32; 4]>>>>;

#[allow(dead_code)]
fn _keep_c_void(_: *mut c_void) {}
#[allow(dead_code)]
fn _keep_point_size(p: NSPoint, s: NSSize) -> (NSPoint, NSSize) {
    (p, s)
}
