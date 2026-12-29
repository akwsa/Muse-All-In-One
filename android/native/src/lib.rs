//! The door between Kotlin and Rust: one function that takes a method
//! name and JSON, and gives JSON back.

mod phone;

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[no_mangle]
pub extern "system" fn Java_app_museallinone_android_core_Native_call<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    method: JString<'a>,
    json: JString<'a>,
) -> jstring {
    let mut text = |value: &JString| env.get_string(value).map(String::from).unwrap_or_default();
    let (method, json) = (text(&method), text(&json));
    // A panic must not take the app down with it.
    let answer = catch_unwind(AssertUnwindSafe(|| phone::call(&method, &json)))
        .unwrap_or_else(|_| r#"{"error":"Ada yang gagal di dalam aplikasi. Coba lagi."}"#.into());
    env.new_string(answer)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}
