use flapigen::{JavaConfig, LanguageConfig};
use std::{env, path::{Path, PathBuf}};

fn main() {
    env_logger::init();

    let android = env::var_os("CARGO_FEATURE_ANDROID").is_some();
    let jvm = env::var_os("CARGO_FEATURE_JVM").is_some();
    if android && jvm {
        panic!("The `android` and `jvm` features are mutually exclusive");
    }

    let out_dir = env::var("OUT_DIR").unwrap();
    let in_src = Path::new("src").join("java_glue.rs.in");
    let out_src = Path::new(&out_dir).join("java_glue.rs");

    let (java_module, annotation_pkg): (PathBuf, &str) = if jvm {
        (PathBuf::from("client-jvm"), "com.etebase.client.annotation")
    } else {
        (PathBuf::from("client"), "androidx.annotation")
    };

    let java_out = java_module
        .join("src")
        .join("main")
        .join("java")
        .join("com")
        .join("etebase")
        .join("client");

    let swig_gen = flapigen::Generator::new(LanguageConfig::JavaConfig(
        JavaConfig::new(java_out, "com.etebase.client".into())
            .use_null_annotation_from_package(annotation_pkg.into()),
    ))
    .merge_type_map("typemaps", include_str!("src/jni_typemaps.rs"))
    .remove_not_generated_files_from_output_directory(true)
    .rustfmt_bindings(true);
    swig_gen.expand("etebase jni bindings", &in_src, &out_src);
    utf16_strings(&out_src);
    println!("cargo:rerun-if-changed={}", in_src.display());
}

/// Strings cross JNI as UTF-16 (NewString / GetStringRegion, see `jni_string_from_rust` and
/// `jni_string_to_rust` in lib.rs) instead of flapigen's NewStringUTF / GetStringUTFChars. Those take
/// and give *modified* UTF-8, which differs from UTF-8 for characters outside the BMP (emoji) and for
/// NUL: HotSpot (desktop JVMs) read the UTF-8 of an emoji as four characters ("\u{1F374}Menu" became
/// "\u{f0}\u{9f}\u{8d}\u{b4}M") and gave one to Rust as a surrogate pair, which `to_str().unwrap()`
/// turned into a panic. Android's ART accepts and gives UTF-8 there, so only desktop JVMs were wrong.
/// Exception messages (ThrowNew takes modified UTF-8) are converted with `jni_modified_utf8`.
fn utf16_strings(path: &Path) {
    let mut code = std::fs::read_to_string(path).unwrap();
    replace_item(&mut code, "pub struct JavaString {", "pub struct JavaString { string: String }");
    replace_item(
        &mut code,
        "impl JavaString {",
        "impl JavaString { \
         pub fn new(env: *mut JNIEnv, js: jstring) -> JavaString { \
         JavaString { string: unsafe { crate::jni_string_to_rust(env, js) } } } \
         pub fn to_str(&self) -> &str { &self.string } }",
    );
    replace_item(&mut code, "impl Drop for JavaString {", "");
    replace_item(
        &mut code,
        "fn from_std_string_jstring(x: String, env: *mut JNIEnv) -> jstring {",
        "fn from_std_string_jstring(x: String, env: *mut JNIEnv) -> jstring { crate::jni_string_from_rust(env, &x) }",
    );
    replace_item(
        &mut code,
        "impl<'a> SwigFrom<&'a str> for jstring {",
        "impl<'a> SwigFrom<&'a str> for jstring { \
         fn swig_from(x: &'a str, env: *mut JNIEnv) -> Self { crate::jni_string_from_rust(env, x) } }",
    );
    replace_tokens(
        &mut code,
        "let c_message = ::std::ffi::CString::new(message).unwrap();",
        "let c_message = crate::jni_modified_utf8(message);",
    );
    for old in ["NewStringUTF", "GetStringUTFChars", "ReleaseStringUTFChars", "CString :: new", "CString::new"] {
        assert!(!code.contains(old), "{} still used in the generated JNI glue", old);
    }
    std::fs::write(path, code).unwrap();
}

/// Where `pattern` is in `code`, whitespace not counted (flapigen's output is not formatted). Exactly once.
fn find_tokens(code: &str, pattern: &str) -> (usize, usize) {
    let pat: Vec<char> = pattern.chars().filter(|c| !c.is_whitespace()).collect();
    let mut found = Vec::new();
    for (start, _) in code.char_indices().filter(|(_, c)| *c == pat[0]) {
        let mut chars = code[start..].char_indices().filter(|(_, c)| !c.is_whitespace());
        let mut end = start;
        if pat.iter().all(|p| match chars.next() {
            Some((i, c)) if c == *p => { end = start + i + c.len_utf8(); true }
            _ => false,
        }) {
            found.push((start, end));
        }
    }
    assert_eq!(found.len(), 1, "`{}` found {} times in the generated JNI glue", pattern, found.len());
    found[0]
}

fn replace_tokens(code: &mut String, pattern: &str, replacement: &str) {
    let (start, end) = find_tokens(code, pattern);
    code.replace_range(start..end, replacement);
}

/// Replaces the item that starts with `head` (up to its closing brace) with `replacement`.
fn replace_item(code: &mut String, head: &str, replacement: &str) {
    let (start, head_end) = find_tokens(code, head);
    let end = matching(code, head_end - 1, '{', '}');
    code.replace_range(start..=end, replacement);
}

/// Index of the bracket that closes the one at `open_at`, skipping string literals.
fn matching(code: &str, open_at: usize, open: char, close: char) -> usize {
    let mut depth = 0;
    let mut in_string = false;
    let mut escaped = false;
    for (i, c) in code[open_at..].char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
        } else if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return open_at + i;
            }
        }
    }
    panic!("unbalanced {} in generated code", open);
}
