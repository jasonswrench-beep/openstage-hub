// SPDX-License-Identifier: Apache-2.0
//! On a Mac: one GET with the Mac's own HTTPS code (NSURLSession), with the same rules as on Windows. A session of its own that keeps nothing
//! (no cookies, no cache, no saved passwords), and a delegate that refuses every redirect, so that each one comes back here to be checked
//! (net.rs) before it is followed.

use super::NetError;
use block2::{DynBlock, RcBlock};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AnyThread};
use objc2_foundation::{
    NSError, NSHTTPURLResponse, NSMutableURLRequest, NSObject, NSObjectProtocol, NSString, NSURLRequest, NSURLRequestCachePolicy, NSURLResponse, NSURLSession,
    NSURLSessionConfiguration, NSURLSessionDelegate, NSURLSessionTask, NSURLSessionTaskDelegate, NSURL,
};
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub enum Outcome {
    Done,
    Redirect(String),
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this class has no Drop.
    #[unsafe(super(NSObject))]
    #[name = "SuiteHubRefuseRedirects"]
    #[ivars = ()]
    struct RefuseRedirects;

    unsafe impl NSObjectProtocol for RefuseRedirects {}

    unsafe impl NSURLSessionDelegate for RefuseRedirects {}

    unsafe impl NSURLSessionTaskDelegate for RefuseRedirects {
        /// Every redirect is refused here (the answer is nothing), so the task ends with the redirect itself, whose address the hub checks.
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn refuse_redirect(
            &self,
            _session: &NSURLSession,
            _task: &NSURLSessionTask,
            _response: &NSHTTPURLResponse,
            _request: &NSURLRequest,
            completion_handler: &DynBlock<dyn Fn(*mut NSURLRequest)>,
        ) {
            completion_handler.call((std::ptr::null_mut(),));
        }
    }
);

impl RefuseRedirects {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

/// How the task ended, as the completion handler saw it.
enum Ended {
    Failed { cancelled: bool },
    Answer { status: i64, location: Option<String>, file: Option<PathBuf>, length: i64 },
}

/// Where the body of one answer is kept until it is read: the hub's own download folder.
fn body_path() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    crate::state::downloads_dir().join(format!("answer-{}-{n}.part", std::process::id()))
}

/// One GET https://host/path with redirects not followed. A redirect comes back as its Location; a 200 answer is passed to `sink`.
pub fn request(
    host: &str,
    path: &str,
    most: u64,
    cancel: &AtomicBool,
    sink: &mut dyn FnMut(&[u8]) -> Result<(), NetError>,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Outcome, NetError> {
    let ended = autoreleasepool(|_| fetch_to_file(host, path, most, cancel, progress))?;
    match ended {
        Ended::Failed { cancelled: true } if cancel.load(Ordering::Relaxed) => Err(NetError::Cancelled),
        Ended::Failed { cancelled: true } => Err(NetError::TooLarge),
        Ended::Failed { .. } => Err(NetError::Offline),
        Ended::Answer { status, location, file, length } => {
            // Whatever happens next, the body kept on disk goes.
            struct Gone(Option<PathBuf>);
            impl Drop for Gone {
                fn drop(&mut self) {
                    if let Some(p) = &self.0 {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
            let gone = Gone(file);
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                return location.map(Outcome::Redirect).ok_or(NetError::Broken);
            }
            if status != 200 {
                return Err(NetError::Status(status.clamp(0, u32::MAX as i64) as u32));
            }
            let file = gone.0.as_ref().ok_or(NetError::Broken)?;
            let size = std::fs::metadata(file).map_err(|_| NetError::Broken)?.len();
            if size > most {
                return Err(NetError::TooLarge);
            }
            if length > 0 && size != length as u64 {
                return Err(NetError::Broken);
            }
            let mut reader = File::open(file).map_err(|_| NetError::Broken)?;
            let mut chunk = vec![0u8; 256 * 1024];
            loop {
                let read = reader.read(&mut chunk).map_err(|_| NetError::Broken)?;
                if read == 0 {
                    break;
                }
                sink(&chunk[..read])?;
            }
            Ok(Outcome::Done)
        }
    }
}

/// Runs the download task, reporting progress and watching Cancel and the size limit, until its completion handler has run.
fn fetch_to_file(host: &str, path: &str, most: u64, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<Ended, NetError> {
    std::fs::create_dir_all(crate::state::downloads_dir()).map_err(|e| NetError::Disk(e.kind().to_string()))?;
    let address = NSString::from_str(&format!("https://{host}{path}"));
    let url = NSURL::URLWithString(&address).ok_or(NetError::Refused(host.to_string()))?;

    let config = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    config.setHTTPShouldSetCookies(false);
    config.setURLCache(None);
    config.setRequestCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
    // Each wait for more of the answer: 30 seconds. The whole of one file: an hour.
    config.setTimeoutIntervalForRequest(30.0);
    config.setTimeoutIntervalForResource(3600.0);
    let delegate = RefuseRedirects::new();
    let session = unsafe { NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&config, Some(ProtocolObject::from_ref(&*delegate)), None) };

    let request = NSMutableURLRequest::requestWithURL(&url);
    request.setHTTPShouldHandleCookies(false);
    request.setValue_forHTTPHeaderField(Some(&NSString::from_str(&super::user_agent())), &NSString::from_str("User-Agent"));

    let ended: Arc<Mutex<Option<Ended>>> = Arc::new(Mutex::new(None));
    let keep = body_path();
    let handler = {
        let ended = ended.clone();
        let keep = keep.clone();
        RcBlock::new(move |location: *mut NSURL, response: *mut NSURLResponse, error: *mut NSError| {
            let outcome = if let Some(error) = unsafe { error.as_ref() } {
                // NSURLErrorCancelled: the hub cancelled it (Cancel, or more than the catalog said).
                Ended::Failed { cancelled: error.code() == -999 }
            } else {
                let http = unsafe { response.as_ref() }.and_then(|r| r.downcast_ref::<NSHTTPURLResponse>());
                match http {
                    None => Ended::Failed { cancelled: false },
                    Some(http) => {
                        let header = |name: &str| http.valueForHTTPHeaderField(&NSString::from_str(name)).map(|v| v.to_string());
                        // The file NSURLSession wrote is deleted when this handler returns, so it is moved to the hub's own folder now.
                        let file = unsafe { location.as_ref() }.and_then(|l| l.path()).map(|p| PathBuf::from(p.to_string())).and_then(|from| {
                            std::fs::rename(&from, &keep).or_else(|_| std::fs::copy(&from, &keep).map(|_| ())).ok().map(|_| keep.clone())
                        });
                        Ended::Answer {
                            status: http.statusCode() as i64,
                            location: header("Location"),
                            file,
                            length: http.expectedContentLength(),
                        }
                    }
                }
            };
            *ended.lock().unwrap() = Some(outcome);
        })
    };
    let task = unsafe { session.downloadTaskWithRequest_completionHandler(&request, &handler) };
    task.resume();

    let mut too_large = false;
    let mut last = 0u64;
    loop {
        if ended.lock().unwrap().is_some() {
            break;
        }
        let received = task.countOfBytesReceived().max(0) as u64;
        let expected = task.countOfBytesExpectedToReceive();
        if (cancel.load(Ordering::Relaxed) || received > most || (expected > 0 && expected as u64 > most)) && !too_large {
            too_large = true;
            task.cancel();
        }
        if received != last {
            last = received;
            progress(received, if expected > 0 { expected as u64 } else { most });
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    session.finishTasksAndInvalidate();
    let outcome = ended.lock().unwrap().take().unwrap_or(Ended::Failed { cancelled: false });
    if let Ended::Answer { status: 200, .. } = &outcome {
        progress(last, last);
    }
    Ok(outcome)
}
