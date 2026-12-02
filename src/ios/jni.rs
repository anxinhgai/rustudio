//! Small UIKit bridges used by the shared mobile code. The name is kept
//! from the Android module so the editor's `crate::android::...` calls stay
//! platform-neutral; nothing here is JNI.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_foundation::{NSRect, NSString};
use objc2_ui_kit::UIEdgeInsets;

pub type Result<T> = std::result::Result<T, String>;
pub type KeyboardAnswer = Arc<Mutex<Option<Result<i32>>>>;
pub type ClipboardAnswer = Arc<Mutex<Option<Result<Option<String>>>>>;

/// Last keyboard height in physical pixels, updated by the UIKit
/// notification observer installed in [`install`].
static KEYBOARD_PX: AtomicI32 = AtomicI32::new(0);
static SAFE_AREA_PX: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
static SAFE_AREA_READY: AtomicBool = AtomicBool::new(false);
static SAFE_AREA_REQUESTED: AtomicBool = AtomicBool::new(false);
static URL_ERROR: Mutex<Option<String>> = Mutex::new(None);

fn cls(name: &std::ffi::CStr) -> &'static AnyClass {
    AnyClass::get(name).unwrap_or_else(|| panic!("Objective-C class {:?} is unavailable", name))
}

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

type MainJob = Box<dyn FnOnce() + Send + 'static>;

extern "C" fn call_main_job(context: *mut c_void) {
    // SAFETY: `run_on_main` transferred one boxed job to this callback.
    let job = unsafe { Box::from_raw(context.cast::<MainJob>()) };
    run_main_job(*job);
}

fn run_main_job(job: MainJob) {
    // Neither a Rust panic nor an NSException may unwind through
    // UIKit/libdispatch: either terminates the process. In particular a
    // failed openURL request must leave the sign-in code and document open.
    let result = objc2::exception::catch(std::panic::AssertUnwindSafe(|| {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)).is_err() {
            log::error!("iOS: a UIKit bridge operation panicked; the editor stays open");
        }
    }));
    if result.is_err() {
        note_url_error("UIKit raised an exception; the editor stays open and the sign-in code is still valid".into());
    }
}

/// Runs UIKit work on the main thread without making a worker wait for it.
/// On the main thread the work is immediate, so browser errors are reported
/// in the same frame where possible.
fn run_on_main(job: MainJob) {
    unsafe extern "C" {
        fn pthread_main_np() -> i32;
        // dispatch_get_main_queue() is an inline C helper, not an exported
        // function. Its exported storage is the main queue itself.
        static _dispatch_main_q: c_void;
        fn dispatch_async_f(queue: *mut c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
    }
    // SAFETY: these libSystem functions have no Rust aliasing requirements.
    if unsafe { pthread_main_np() } != 0 {
        run_main_job(job);
        return;
    }
    let context = Box::into_raw(Box::new(job)).cast::<c_void>();
    unsafe { dispatch_async_f(std::ptr::addr_of!(_dispatch_main_q).cast_mut(), context, call_main_job) };
}

fn note_url_error(message: String) {
    log::warn!("browser: {message}");
    *URL_ERROR.lock().unwrap_or_else(|e| e.into_inner()) = Some(message);
}

pub fn take_url_error() -> Option<String> {
    URL_ERROR.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Resigns the current text responder on UIKit's main thread. This is the
/// native counterpart of `ViewportCommand::IMEAllowed(false)`: sending both
/// avoids a keyboard left visible when a field already surrendered focus.
pub fn hide_keyboard() {
    run_on_main(Box::new(|| {
        unsafe {
            let app: *mut AnyObject = msg_send![cls(c"UIApplication"), sharedApplication];
            if app.is_null() {
                return;
            }
            let window: *mut AnyObject = msg_send![app, keyWindow];
            if !window.is_null() {
                let _: Bool = msg_send![window, endEditing: true];
            }
        }
    }));
}

/// Installs the keyboard and memory-warning observers. Safe to call once at start.
pub fn install() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(install_observers);
}

fn install_observers() {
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
            // The notification's frame is in screen coordinates. Its height
            // alone also counts an off-screen keyboard during dismissal (and
            // a floating keyboard), leaving a phantom inset over the view.
            let bounds: NSRect = if screen.is_null() { rect } else { msg_send![screen, bounds] };
            let overlap = if screen.is_null() {
                rect.size.height
            } else {
                (bounds.origin.y + bounds.size.height - rect.origin.y)
                    .clamp(0.0, bounds.size.height)
            };
            let px = (overlap * scale).round() as i32;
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

    let warning_name = ns("UIApplicationDidReceiveMemoryWarningNotification");
    let warning = RcBlock::new(|_note: *mut AnyObject| {
        super::lifecycle::note_low_memory();
    });
    unsafe {
        let _: *mut AnyObject = msg_send![
            &*center,
            addObserverForName: &*warning_name,
            object: std::ptr::null::<AnyObject>(),
            queue: std::ptr::null::<AnyObject>(),
            usingBlock: RcBlock::as_ptr(&warning)
        ];
    }
    std::mem::forget(warning);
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
    use block2::RcBlock;
    if url.trim().is_empty() {
        return Err("the browser URL is empty".into());
    }
    let owned = url.to_string();
    // `openURL:` is the deprecated synchronous API and is only legal on
    // the main thread. In particular, never let egui-winit repeat the call
    // after this bridge has handled it: winit's iOS backend can't present a
    // second browser request and older builds terminated on that path.
    run_on_main(Box::new(move || unsafe {
        let app: *mut AnyObject = msg_send![cls(c"UIApplication"), sharedApplication];
        if app.is_null() {
            note_url_error("UIApplication is unavailable; the sign-in code is still kept".into());
            return;
        }
        // Foundation objects are created on the thread that uses them;
        // Retained<NSString> is deliberately not Send across the dispatcher.
        let string = ns(&owned);
        let url_obj: Option<Retained<AnyObject>> = msg_send![cls(c"NSURL"), URLWithString: &*string];
        let Some(url_obj) = url_obj else {
            note_url_error(format!("invalid browser URL {owned}"));
            return;
        };
        let options: *mut AnyObject = msg_send![cls(c"NSDictionary"), dictionary];
        let failed = owned.clone();
        let completion = RcBlock::new(move |success: Bool| {
            let result = objc2::exception::catch(std::panic::AssertUnwindSafe(|| {
                if !success.as_bool() {
                    note_url_error(format!("iOS couldn't open {failed}. Return to RusTudio and try again; your sign-in code is still valid."));
                }
            }));
            if result.is_err() {
                note_url_error("UIKit's browser completion raised an exception; the editor stays open".into());
            }
        });
        let _: () = msg_send![
            app,
            openURL: &*url_obj,
            options: options,
            completionHandler: RcBlock::as_ptr(&completion)
        ];
    }));
    Ok(())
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

/// Asks UIKit for the key window's safe area on the main thread and returns
/// the last completed reading in physical pixels, left/top/right/bottom.
/// `None` means the window hasn't answered yet (not that its insets are 0).
pub fn safe_area_px() -> Option<[i32; 4]> {
    if !SAFE_AREA_REQUESTED.swap(true, Ordering::AcqRel) {
        run_on_main(Box::new(|| unsafe {
            let app: *mut AnyObject = msg_send![cls(c"UIApplication"), sharedApplication];
            let mut window: *mut AnyObject = if app.is_null() {
                std::ptr::null_mut()
            } else {
                msg_send![app, keyWindow]
            };
            if window.is_null() && !app.is_null() {
                let windows: *mut AnyObject = msg_send![app, windows];
                if !windows.is_null() {
                    window = msg_send![windows, firstObject];
                }
            }
            if !window.is_null() {
                let controller: *mut AnyObject = msg_send![window, rootViewController];
                let view: *mut AnyObject = if controller.is_null() {
                    std::ptr::null_mut()
                } else {
                    msg_send![controller, view]
                };
                if !view.is_null() {
                    let insets: UIEdgeInsets = msg_send![view, safeAreaInsets];
                    let screen: *mut AnyObject = msg_send![cls(c"UIScreen"), mainScreen];
                    let scale: f64 = if screen.is_null() { 1.0 } else { msg_send![screen, scale] };
                    let px = [insets.left, insets.top, insets.right, insets.bottom]
                        .map(|v| (v.max(0.0) * scale).round().clamp(0.0, i32::MAX as f64) as i32);
                    for (slot, value) in SAFE_AREA_PX.iter().zip(px) {
                        slot.store(value, Ordering::Relaxed);
                    }
                    SAFE_AREA_READY.store(true, Ordering::Release);
                }
            }
            SAFE_AREA_REQUESTED.store(false, Ordering::Release);
        }));
    }
    SAFE_AREA_READY.load(Ordering::Acquire).then(|| {
        [
            SAFE_AREA_PX[0].load(Ordering::Relaxed),
            SAFE_AREA_PX[1].load(Ordering::Relaxed),
            SAFE_AREA_PX[2].load(Ordering::Relaxed),
            SAFE_AREA_PX[3].load(Ordering::Relaxed),
        ]
    })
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

/// Kept for source compatibility with the shared Android bridge.
#[allow(dead_code)]
pub type CutoutAnswer = Arc<Mutex<Option<Result<[i32; 4]>>>>;
