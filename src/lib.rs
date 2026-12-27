mod java_glue;
pub use crate::java_glue::*;

use std::sync::Arc;
use std::cell::RefCell;

use etebase::{
    Client,
    http_custom_client::{
        ClientImplementation,
        Response as EtebaseResponse,
    },

    error::{
        Error,
        Result,
    },
};

pub struct Response {
    inner: Arc<RefCell<EtebaseResponse>>,
}

impl Response {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RefCell::new(EtebaseResponse::new_err(Error::ProgrammingError("Got a generic response error")))),
        }
    }

    pub fn reset_ok(&mut self, bytes: Vec<u8>, status: u16) {
        self.inner.borrow_mut().reset_ok(bytes, status)
    }

    pub fn reset_err(&mut self, err: String) {
        self.inner.borrow_mut().reset_err(Error::Connection(err))
    }

    pub fn inner_copy(&self) -> Arc<RefCell<EtebaseResponse>> {
        Arc::clone(&self.inner)
    }
}

pub trait HttpClient {
    fn get(&self, url: &str, auth_token: Option<&str>, response: Response);
    fn post(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>, response: Response);
    fn put(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>, response: Response);
    fn patch(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>, response: Response);
    fn delete(&self, url: &str, auth_token: Option<&str>, response: Response);
}

struct JavaHttpClient {
    imp: Arc<Box<dyn HttpClient>>,
}

impl JavaHttpClient {
    pub fn new(imp: Box<dyn HttpClient>) -> Self {
        Self {
            imp: Arc::new(imp),
        }
    }
}

impl ClientImplementation for JavaHttpClient {
    fn get(&self, url: &str, auth_token: Option<&str>) -> EtebaseResponse {
        let response = Response::new();
        let inner = response.inner_copy();
        self.imp.get(url, auth_token, response);
        let inner = inner.borrow();
        inner.clone()
    }

    fn post(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>) -> EtebaseResponse {
        let response = Response::new();
        let inner = response.inner_copy();
        self.imp.post(url, auth_token, body, response);
        let inner = inner.borrow();
        inner.clone()
    }
    fn put(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>) -> EtebaseResponse {
        let response = Response::new();
        let inner = response.inner_copy();
        self.imp.put(url, auth_token, body, response);
        let inner = inner.borrow();
        inner.clone()
    }
    fn patch(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>) -> EtebaseResponse {
        let response = Response::new();
        let inner = response.inner_copy();
        self.imp.patch(url, auth_token, body, response);
        let inner = inner.borrow();
        inner.clone()
    }
    fn delete(&self, url: &str, auth_token: Option<&str>) -> EtebaseResponse {
        let response = Response::new();
        let inner = response.inner_copy();
        self.imp.delete(url, auth_token, response);
        let inner = inner.borrow();
        inner.clone()
    }
}

pub fn client_new_with_impl(server_url: Option<&str>, imp: Box<dyn HttpClient>) -> Result<Client> {
    let imp = Box::new(JavaHttpClient::new(imp));
    Client::new_with_impl(server_url.unwrap_or(etebase::DEFAULT_SERVER_URL), imp)
}

pub struct FetchOptions {
    limit: Option<usize>,
    stoken: Option<String>,
    iterator: Option<String>,
    prefetch: Option<etebase::PrefetchOption>,
    with_collection: Option<bool>,
}

impl FetchOptions {
    pub fn new() -> Self {
        Self {
            limit: None,
            stoken: None,
            iterator: None,
            prefetch: None,
            with_collection: None,
        }
    }

    pub fn limit(&mut self, limit: usize) {
        self.limit = Some(limit);
    }

    pub fn prefetch(&mut self, prefetch: etebase::PrefetchOption) {
        self.prefetch = Some(prefetch);
    }

    pub fn with_collection(&mut self, with_collection: bool) {
        self.with_collection = Some(with_collection);
    }

    pub fn iterator(&mut self, iterator: Option<&str>) {
        self.iterator = iterator.map(str::to_string);
    }

    pub fn stoken(&mut self, stoken: Option<&str>) {
        self.stoken = stoken.map(str::to_string);
    }

    pub fn to_fetch_options<'a>(&'a self) -> etebase::FetchOptions<'a> {
        let mut ret = etebase::FetchOptions::new();
        if let Some(limit) = self.limit {
            ret = ret.limit(limit);
        }
        if let Some(prefetch) = &self.prefetch {
            ret = ret.prefetch(prefetch);
        }
        if let Some(with_collection) = self.with_collection {
            ret = ret.with_collection(with_collection);
        }
        ret = ret.iterator(self.iterator.as_deref());
        ret = ret.stoken(self.stoken.as_deref());
        ret
    }
}

/// A Java string as a Rust one, through UTF-16, on any JVM (not GetStringUTFChars: modified UTF-8). Null
/// gives "", a lone surrogate (not valid text) U+FFFD.
///
/// # Safety
/// `env` must be the JNIEnv of this thread and `js` null or a valid local or global reference.
pub unsafe fn jni_string_to_rust(env: *mut jni_sys::JNIEnv, js: jni_sys::jstring) -> String {
    if js.is_null() {
        return String::new();
    }
    let len = (**env).GetStringLength.unwrap()(env, js);
    if len <= 0 {
        return String::new();
    }
    let mut utf16: Vec<jni_sys::jchar> = vec![0; len as usize];
    (**env).GetStringRegion.unwrap()(env, js, 0, len, utf16.as_mut_ptr());
    if (**env).ExceptionCheck.unwrap()(env) != 0 {
        panic!("GetStringRegion failed");
    }
    String::from_utf16_lossy(&utf16)
}

/// A Rust string as a new Java string, through UTF-16 (not NewStringUTF: modified UTF-8, which HotSpot
/// reads wrongly for characters outside the BMP and for NUL).
pub fn jni_string_from_rust(env: *mut jni_sys::JNIEnv, s: &str) -> jni_sys::jstring {
    let utf16: Vec<jni_sys::jchar> = s.encode_utf16().collect();
    let len = <jni_sys::jsize as std::convert::TryFrom<usize>>::try_from(utf16.len()).expect("string too long for Java");
    let js = unsafe { (**env).NewString.unwrap()(env, utf16.as_ptr(), len) };
    assert!(!js.is_null(), "NewString failed");
    js
}

/// `s` in modified UTF-8, for the JNI functions that only take that (ThrowNew): NUL as C0 80, a
/// character outside the BMP as its two UTF-16 surrogates of three bytes each.
pub fn jni_modified_utf8(s: &str) -> std::ffi::CString {
    let mut out = Vec::with_capacity(s.len() + 8);
    for c in s.chars() {
        let code = c as u32;
        if code == 0 {
            out.extend_from_slice(&[0xC0, 0x80]);
        } else if code >= 0x10000 {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units).iter() {
                let u = *unit as u32;
                out.extend_from_slice(&[(0xE0 | (u >> 12)) as u8, (0x80 | ((u >> 6) & 0x3F)) as u8, (0x80 | (u & 0x3F)) as u8]);
            }
        } else {
            let mut bytes = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut bytes).as_bytes());
        }
    }
    std::ffi::CString::new(out).expect("no NUL byte is left")
}

#[cfg(test)]
mod tests {
    use super::jni_modified_utf8;

    #[test]
    fn modified_utf8() {
        assert_eq!(jni_modified_utf8("Café").as_bytes(), "Café".as_bytes());
        assert_eq!(jni_modified_utf8("a\0b").as_bytes(), &[b'a', 0xC0, 0x80, b'b']);
        // U+1F374: surrogates D83C DF74
        assert_eq!(jni_modified_utf8("\u{1F374}").as_bytes(), &[0xED, 0xA0, 0xBC, 0xED, 0xBD, 0xB4]);
    }
}
