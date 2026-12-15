#![cfg_attr(not(feature = "std"), no_std)]

#[cfg(not(feature = "std"))]
extern crate alloc;

// String / Vec live in `alloc` under no_std and are part of the prelude
// under std. Make them available at module level so helpers like
// `encode_args_json` (declared outside the per-section blocks that
// already do their own imports) compile against either.
#[cfg(not(feature = "std"))]
use alloc::string::String;

#[cfg(feature = "presentation")]
pub mod presentation;

// ---------------------------------------------------------------------------
// Bump allocator
//
// Serves two masters:
// 1. The host calls `ari_alloc` to stage input strings and write back
//    http_fetch / storage_get responses into our linear memory.
// 2. Rust's `alloc` crate (String, Vec, format!) goes through GlobalAlloc.
//
// Bump-only, never frees. Safe because the WASM store is fresh per call —
// the entire linear memory is discarded after each score/execute invocation.
//
// Only compiled for wasm32, so unit tests running on the host linker don't
// have to resolve `__heap_base` (which is a wasm-only linker-provided symbol).
// ---------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
mod bump {
    use core::alloc::{GlobalAlloc, Layout};

    extern "C" {
        static __heap_base: u8;
    }

    /// One WASM linear-memory page = 64 KiB.
    const PAGE_BYTES: u32 = 65_536;

    static mut BUMP: u32 = 0;

    /// Allocate `size` bytes aligned to `align` from the bump arena.
    /// Grows the WASM linear memory via `memory.grow` when the next
    /// allocation would run past the current end-of-memory; without
    /// this growth a long-running skill (or any skill that produces
    /// big format! / String buffers in a single call) would silently
    /// return a pointer outside addressable memory and the next write
    /// would trap.
    ///
    /// Never frees — bump-only by design. The whole arena is reset
    /// implicitly when the host re-instantiates the skill module.
    pub fn bump_alloc(size: u32, align: u32) -> *mut u8 {
        unsafe {
            if BUMP == 0 {
                BUMP = &__heap_base as *const u8 as u32;
            }
            let aligned = (BUMP + align - 1) & !(align - 1);
            let new_bump = aligned + size;

            // memory.size returns the current linear memory size in
            // pages (64 KiB each). If our allocation would land past
            // the end, grow by enough pages to cover it.
            #[cfg(target_arch = "wasm32")]
            {
                let current_bytes = (core::arch::wasm32::memory_size(0) as u32) * PAGE_BYTES;
                if new_bump > current_bytes {
                    let extra_bytes = new_bump - current_bytes;
                    let extra_pages = (extra_bytes + PAGE_BYTES - 1) / PAGE_BYTES;
                    // memory.grow returns -1 on failure. If it fails
                    // there's nothing reasonable we can do from a
                    // panic-handler-less no_std skill, so trap by
                    // returning a null pointer; the caller's write
                    // will trap with a clear out-of-bounds rather
                    // than silently corrupting memory.
                    let prev = core::arch::wasm32::memory_grow(0, extra_pages as usize);
                    if prev == usize::MAX {
                        return core::ptr::null_mut();
                    }
                }
            }

            BUMP = new_bump;
            aligned as *mut u8
        }
    }

    struct BumpAlloc;

    unsafe impl GlobalAlloc for BumpAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            bump_alloc(layout.size() as u32, layout.align() as u32)
        }
        unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
    }

    #[global_allocator]
    static ALLOC: BumpAlloc = BumpAlloc;
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn ari_alloc(size: i32) -> i32 {
    bump::bump_alloc(size as u32, 1) as i32
}


#[cfg(all(target_arch = "wasm32", not(feature = "std")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// ---------------------------------------------------------------------------
// Input / output marshalling
// ---------------------------------------------------------------------------

/// Read the UTF-8 input the host wrote at `(ptr, len)`.
///
/// # Safety
/// The caller must pass the exact `(ptr, len)` pair received from score() or
/// execute(). The host guarantees these point to valid UTF-8 in linear memory.
pub unsafe fn input(ptr: i32, len: i32) -> &'static str {
    let slice = core::slice::from_raw_parts(ptr as *const u8, len as usize);
    core::str::from_utf8_unchecked(slice)
}

pub const RESPONSE_TAG_TEXT: u8 = 0x00;
pub const RESPONSE_TAG_ACTION: u8 = 0x01;

/// Pack a text response for return from execute().
/// Copies the bytes into bump-allocated memory and returns the packed
/// `tag|ptr|len` value the host expects. The tag byte is 0x00 (implicit
/// via the zero top byte) so this is the same wire format the old
/// text-only ABI used — any existing skill that called the previous
/// `respond` continues to compile and behave identically.
///
/// Only defined for `wasm32` because the allocator and the "linear memory"
/// concept the host decodes against only exist there.
#[cfg(target_arch = "wasm32")]
pub fn respond_text(s: &str) -> i64 {
    pack_response(RESPONSE_TAG_TEXT, s.as_bytes())
}

/// Pack an action response (UTF-8 JSON) for return from execute().
/// The host decodes the payload into a `serde_json::Value` and wraps
/// it in `Response::Action`. See the host ABI docs for the expected
/// envelope shape (`{"action": "...", "speak": "...", ...}`).
#[cfg(target_arch = "wasm32")]
pub fn respond_action(json: &str) -> i64 {
    pack_response(RESPONSE_TAG_ACTION, json.as_bytes())
}

/// Deprecated: prefer `respond_text`. Kept so examples written before the
/// tagged ABI still compile. Will be removed after the first tagged-ABI
/// release cut.
#[cfg(target_arch = "wasm32")]
#[deprecated(note = "use respond_text")]
pub fn respond(s: &str) -> i64 {
    respond_text(s)
}

#[cfg(target_arch = "wasm32")]
fn pack_response(tag: u8, bytes: &[u8]) -> i64 {
    let ptr = ari_alloc(bytes.len() as i32);
    unsafe {
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr as *mut u8, bytes.len());
    }
    // Layout must match the host-side decoder in `ari-skill-loader`:
    //   bits 63..56 = tag, 55..32 = ptr (24-bit), 31..0 = len (32-bit)
    let tag = (tag as i64) << 56;
    let ptr = ((ptr as i64) & 0x00FF_FFFF) << 32;
    let len = (bytes.len() as i64) & 0xFFFF_FFFF;
    tag | ptr | len
}

/// Unpack a host-returned `(ptr << 32) | len` into a `&str`.
/// Returns `None` if the packed value is 0 (sentinel for "not found").
unsafe fn unpack(packed: i64) -> Option<&'static str> {
    if packed == 0 {
        return None;
    }
    let ptr = (packed >> 32) as i32;
    let len = (packed & 0xFFFF_FFFF) as i32;
    Some(input(ptr, len))
}

// ---------------------------------------------------------------------------
// Multi-turn reply helpers (not wasm-gated — usable in skill logic + tests)
// ---------------------------------------------------------------------------

// `serde_json` is available whenever any JSON-enabled feature is active.
// Gate under `presentation` (always on for skills that use await_reply) so
// the crate still compiles with `default-features = false` in lean text-only
// skills that opt out of JSON features entirely.
#[cfg(feature = "presentation")]
/// A user's spoken reply to a question the skill previously asked via
/// `Envelope::await_reply`. Delivered to the skill as the `execute` input
/// wrapped in `{"_ari_reply":{"context":…,"text":…}}`.
#[derive(Debug)]
pub struct Reply {
    pub context: String,
    pub text: String,
}

#[cfg(feature = "presentation")]
/// Detect and unwrap the multi-turn reply envelope. Returns `None` for any
/// ordinary input, so a skill can call this first in `execute` and fall
/// through to its normal parsing.
pub fn parse_reply(input: &str) -> Option<Reply> {
    #[cfg(not(feature = "std"))]
    use alloc::string::ToString;
    let trimmed = input.trim_start();
    if !trimmed.starts_with("{\"_ari_reply\"") {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    let inner = v.get("_ari_reply")?.as_object()?;
    let context = inner.get("context")?.as_str()?.to_string();
    let text = inner.get("text")?.as_str()?.to_string();
    Some(Reply { context, text })
}

// ---------------------------------------------------------------------------
// Logging
// ---------------------------------------------------------------------------

#[repr(i32)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

#[link(wasm_import_module = "ari")]
extern "C" {
    #[link_name = "log"]
    fn host_log(level: i32, ptr: i32, len: i32);

    #[link_name = "get_capability"]
    fn host_get_capability(name_ptr: i32, name_len: i32) -> i32;

    #[link_name = "now_ms"]
    fn host_now_ms() -> i64;

    #[link_name = "rand_u64"]
    fn host_rand_u64() -> i64;

    #[link_name = "setting_get"]
    fn host_setting_get(key_ptr: i32, key_len: i32) -> i64;

    #[link_name = "setting_set"]
    fn host_setting_set(key_ptr: i32, key_len: i32, val_ptr: i32, val_len: i32) -> i32;

    #[link_name = "args"]
    fn host_args() -> i64;

    #[link_name = "raw_input"]
    fn host_raw_input() -> i64;

    #[link_name = "get_locale"]
    fn host_get_locale() -> i64;

    #[link_name = "t"]
    fn host_t(key_ptr: i32, key_len: i32, args_ptr: i32, args_len: i32) -> i64;

    #[link_name = "format_date"]
    fn host_format_date(
        ts_ms: i64,
        locale_ptr: i32, locale_len: i32,
        style_ptr: i32, style_len: i32,
    ) -> i64;

    #[link_name = "format_number"]
    fn host_format_number(
        value: f64,
        locale_ptr: i32, locale_len: i32,
        style_ptr: i32, style_len: i32,
    ) -> i64;

    #[link_name = "format_currency"]
    fn host_format_currency(
        amount: f64,
        currency_ptr: i32, currency_len: i32,
        locale_ptr: i32, locale_len: i32,
    ) -> i64;
}

pub fn log(level: LogLevel, msg: &str) {
    let bytes = msg.as_bytes();
    unsafe { host_log(level as i32, bytes.as_ptr() as i32, bytes.len() as i32) }
}

/// Returns true if the named capability is both declared by this skill
/// and granted by the host.
pub fn has_capability(name: &str) -> bool {
    let bytes = name.as_bytes();
    unsafe { host_get_capability(bytes.as_ptr() as i32, bytes.len() as i32) == 1 }
}

/// Current Unix time in milliseconds, as seen by the host.
///
/// This is wall-clock time (not a monotonic clock) — the host reads
/// `SystemTime::now()` every call, so it reflects clock changes, DST, etc.
/// Good enough for timers, timestamps, and "when did the user last ask me
/// something"; not good enough for performance measurement.
pub fn now_ms() -> i64 {
    unsafe { host_now_ms() }
}

/// 64 bits of cryptographically-random entropy from the host.
///
/// Use for ids, tokens, and anything where predictability matters. The
/// caller does not need to seed or reset anything — each call is independent.
pub fn rand_u64() -> u64 {
    unsafe { host_rand_u64() as u64 }
}

/// Read one of this skill's user-configurable settings (as declared
/// in SKILL.md under `metadata.ari.settings`). Returns `None` if the
/// key hasn't been set by the user yet — skills should treat that as
/// "use your documented default".
///
/// Scoped to the calling skill's id — you can't read another skill's
/// settings. Always available (no capability declaration required).
pub fn setting_get(key: &str) -> Option<&'static str> {
    let bytes = key.as_bytes();
    let packed = unsafe { host_setting_get(bytes.as_ptr() as i32, bytes.len() as i32) };
    unsafe { unpack(packed) }
}

/// Persist one of this skill's own settings (same namespace `setting_get`
/// reads). The host writes it durably — encrypted for `secret` fields —
/// and updates the in-memory mirror. Returns `true` on success. Scoped to
/// the calling skill's id; always available (no capability declaration).
pub fn setting_set(key: &str, value: &str) -> bool {
    let kb = key.as_bytes();
    let vb = value.as_bytes();
    let rc = unsafe {
        host_setting_set(
            kb.as_ptr() as i32,
            kb.len() as i32,
            vb.as_ptr() as i32,
            vb.len() as i32,
        )
    };
    rc == 0
}

/// Typed JSON args extracted from the user's utterance before dispatch.
///
/// **Currently always `None`** — nothing in the engine extracts arguments
/// today, so parse what you need from the utterance yourself. The hook
/// remains because the phrase matcher knows which `{slot}` fills which
/// argument and may start supplying them again.
///
/// The JSON object's shape matches whatever the skill declared in
/// `parameters_schema()` (built-in skills) or inferred from
/// `metadata.ari.examples[].args` (community skills). For example, a
/// reminder might receive `{"title":"call mum","when":"tomorrow at 3pm"}`.
///
/// Skills using this should still keep their own input parser as a
/// fallback for keyword-scorer dispatches and for cases where the
/// model's extraction is missing fields. Self-report parse-confidence
/// `low` on the response envelope when the args look dodgy and Layer
/// C will consult the assistant for a better extraction.
///
/// Always available (no capability declaration required). Only
/// meaningful inside `execute()` — `score()` is invoked without args.
pub fn args() -> Option<&'static str> {
    let packed = unsafe { host_args() };
    unsafe { unpack(packed) }
}

/// The utterance as the user actually said it, before the engine
/// normalised it.
///
/// Normalisation lowercases, expands contractions and strips
/// punctuation, which is right for matching and wrong for anything you
/// hand to another person: "I'll be home soon" reaches `execute` as
/// "i will be home soon". Use this for a message body, a note, anything
/// quoted back — and the normalised input for everything you parse.
///
/// `None` during `score()`, which runs on normalised text by design, and
/// on hosts that predate the import. Fall back to the normalised input
/// rather than refusing to work.
///
/// Always available (no capability declaration required).
pub fn raw_input() -> Option<&'static str> {
    let packed = unsafe { host_raw_input() };
    unsafe { unpack(packed) }
}

// ---------------------------------------------------------------------------
// Locale + i18n
// ---------------------------------------------------------------------------

/// The user's currently-active language as an ISO 639-1 lowercase
/// code (`"en"`, `"it"`, …). Read fresh on every call from the host's
/// locale provider — skills that fork their behaviour on language
/// (different parsers, different default settings) should call this
/// once at the top of `execute()` and branch from there.
///
/// Always available, no capability declaration required.
pub fn get_locale() -> &'static str {
    let packed = unsafe { host_get_locale() };
    // The host always writes *something* (defaulting to "en" when no
    // provider is wired). A 0-packed return would mean the wasm
    // memory export is broken, which the SDK can't recover from
    // — fall through to "en" as a last-resort sentinel rather than
    // panicking.
    unsafe { unpack(packed) }.unwrap_or("en")
}

/// Look up a translation key in the skill's `strings/{locale}.json`
/// table for the user's active locale, falling back to English when
/// the requested locale doesn't have the key. Substitutes
/// `{placeholder}` slots from the `args` slice.
///
/// On a full miss (key absent in both the active locale and English),
/// the host returns the bare key as the resolved string — visible-
/// failure UX so a typo stays visible rather than rendering empty.
/// `None` only on the degenerate case where the host can't read this
/// skill's WASM memory at all (effectively unreachable from a
/// running skill); pair with `.unwrap_or(...)` to a fallback string
/// at the call site.
///
/// `args` is a slice of `(name, value)` string pairs. The SDK
/// serialises it to a flat JSON object before crossing the WASM
/// boundary; numeric placeholders should be stringified by the
/// caller (`{"count": "3"}`). Empty args is fine — many keys have no
/// placeholders.
///
/// Always available, no capability declaration required.
///
/// ```ignore
/// let greeting = ari::t("greet.hello", &[("name", "Keith")])
///     .unwrap_or("Hello!");
/// // → "Hi Keith!" in English, "Ciao Keith!" in Italian, …
/// ```
pub fn t(key: &str, args: &[(&str, &str)]) -> Option<&'static str> {
    let json = encode_args_json(args);
    let key_bytes = key.as_bytes();
    let json_bytes = json.as_bytes();
    let packed = unsafe {
        host_t(
            key_bytes.as_ptr() as i32,
            key_bytes.len() as i32,
            json_bytes.as_ptr() as i32,
            json_bytes.len() as i32,
        )
    };
    unsafe { unpack(packed) }
}

/// Format a Unix epoch millisecond timestamp as a date in the given
/// locale. Pass `""` for `locale` to use the user's currently-active
/// language. `style` is `"short"`, `"medium"`, `"long"`, or `"full"`;
/// unrecognised values default to `"medium"`.
///
/// ```ignore
/// // Italian user: "30 aprile 2026"; English user: "30 April 2026"
/// let when = ari::format_date(ari::now_ms(), "", "long")
///     .unwrap_or("today");
/// ```
///
/// Always available, no capability declaration required.
pub fn format_date(ts_ms: i64, locale: &str, style: &str) -> Option<&'static str> {
    let locale_bytes = locale.as_bytes();
    let style_bytes = style.as_bytes();
    let packed = unsafe {
        host_format_date(
            ts_ms,
            locale_bytes.as_ptr() as i32,
            locale_bytes.len() as i32,
            style_bytes.as_ptr() as i32,
            style_bytes.len() as i32,
        )
    };
    unsafe { unpack(packed) }
}

/// Format a number using the locale's decimal and group separators
/// (e.g. `1,234.56` in English, `1.234,56` in Italian). Pass `""` for
/// `locale` to use the active locale. `style` is reserved for future
/// distinctions (decimal vs percent vs scientific) — currently only
/// the decimal form is implemented and `style` is ignored.
///
/// Always available, no capability declaration required.
pub fn format_number(value: f64, locale: &str, style: &str) -> Option<&'static str> {
    let locale_bytes = locale.as_bytes();
    let style_bytes = style.as_bytes();
    let packed = unsafe {
        host_format_number(
            value,
            locale_bytes.as_ptr() as i32,
            locale_bytes.len() as i32,
            style_bytes.as_ptr() as i32,
            style_bytes.len() as i32,
        )
    };
    unsafe { unpack(packed) }
}

/// Format a monetary amount with a currency symbol or code, in the
/// locale's customary position (`$1,234.56` in en-USD, `1.234,56 €`
/// in it-EUR). `currency` is the ISO 4217 code; unknown codes pass
/// through verbatim instead of failing. Pass `""` for `locale` to use
/// the active locale.
///
/// Always available, no capability declaration required.
pub fn format_currency(amount: f64, currency: &str, locale: &str) -> Option<&'static str> {
    let currency_bytes = currency.as_bytes();
    let locale_bytes = locale.as_bytes();
    let packed = unsafe {
        host_format_currency(
            amount,
            currency_bytes.as_ptr() as i32,
            currency_bytes.len() as i32,
            locale_bytes.as_ptr() as i32,
            locale_bytes.len() as i32,
        )
    };
    unsafe { unpack(packed) }
}

/// Encode a slice of (name, value) pairs as a flat JSON object.
/// Hand-rolled to keep `t()` available without the `serde` features
/// — it's a core capability every skill might want, and forcing the
/// `serde_json` dep on every translation call would bloat lean text-
/// only skills.
fn encode_args_json(args: &[(&str, &str)]) -> String {
    if args.is_empty() {
        return String::new();
    }
    let mut s = String::with_capacity(args.len() * 32);
    s.push('{');
    for (i, (k, v)) in args.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        json_escape_into(&mut s, k);
        s.push(':');
        json_escape_into(&mut s, v);
    }
    s.push('}');
    s
}

fn json_escape_into(out: &mut String, val: &str) {
    out.push('"');
    for c in val.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // ASCII control chars get \uXXXX-escaped; everything
            // else (including all printable Unicode) goes through
            // verbatim — JSON allows raw UTF-8 for non-control chars.
            c if (c as u32) < 0x20 => {
                out.push_str("\\u00");
                let n = c as u32;
                out.push(hex_nibble((n >> 4) & 0xf));
                out.push(hex_nibble(n & 0xf));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn hex_nibble(n: u32) -> char {
    match n {
        0..=9 => (b'0' + n as u8) as char,
        10..=15 => (b'a' + (n - 10) as u8) as char,
        _ => '0',
    }
}

#[cfg(test)]
mod i18n_tests {
    use super::{encode_args_json, hex_nibble, json_escape_into};

    #[test]
    fn encode_args_empty_yields_empty_string() {
        // Convention: empty args → empty JSON, host treats this as
        // "no args" without a parse attempt.
        assert_eq!(encode_args_json(&[]), "");
    }

    #[test]
    fn encode_args_single_pair() {
        assert_eq!(
            encode_args_json(&[("name", "Keith")]),
            r#"{"name":"Keith"}"#
        );
    }

    #[test]
    fn encode_args_multiple_pairs() {
        assert_eq!(
            encode_args_json(&[("name", "Keith"), ("count", "3")]),
            r#"{"name":"Keith","count":"3"}"#
        );
    }

    #[test]
    fn encode_args_escapes_quotes_and_backslashes() {
        // Carefully constructed values — we want both quote and
        // backslash to be escaped properly so the host's
        // serde_json::from_str round-trips.
        let escaped = encode_args_json(&[("k", "she said \"hi\\there\"")]);
        assert_eq!(escaped, r#"{"k":"she said \"hi\\there\""}"#);
    }

    #[test]
    fn encode_args_escapes_control_characters() {
        let mut s = String::new();
        json_escape_into(&mut s, "a\x01b");
        assert_eq!(s, r#""a\u0001b""#);
    }

    #[test]
    fn encode_args_passes_unicode_verbatim() {
        // Italian "Ciao!" with non-ASCII characters should NOT be
        // \uXXXX-escaped — JSON allows raw UTF-8 in strings.
        let mut s = String::new();
        json_escape_into(&mut s, "Ciaò");
        assert_eq!(s, r#""Ciaò""#);
    }

    #[test]
    fn hex_nibble_covers_full_range() {
        assert_eq!(hex_nibble(0), '0');
        assert_eq!(hex_nibble(9), '9');
        assert_eq!(hex_nibble(10), 'a');
        assert_eq!(hex_nibble(15), 'f');
    }

    #[test]
    #[cfg(feature = "authorize")]
    fn oauth_redirect_uri_symbol_exists() {
        // The wrapper's body calls the wasm-only `oauth_redirect_uri` host
        // import, so taking its fn pointer would force that unresolved symbol
        // into the native test binary (link error) — the same reason the SDK's
        // other host-import wrappers (e.g. `authorize`) are never referenced by
        // native tests. So this is a compile-time check: the `use` proves the
        // public wrapper is exported under the feature (without retaining its
        // body) and the wasm32-gated fn-pointer assertion pins the signature on
        // the target that can actually link the import.
        #[allow(unused_imports)]
        use super::oauth_redirect_uri;
        #[cfg(target_arch = "wasm32")]
        let _f: fn() -> String = oauth_redirect_uri;
    }
}

// ---------------------------------------------------------------------------
// HTTP (feature = "http")
// ---------------------------------------------------------------------------

#[cfg(feature = "http")]
mod http_impl {
    #[cfg(not(feature = "std"))]
    use alloc::string::String;

    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "http_fetch"]
        fn host_http_fetch(url_ptr: i32, url_len: i32) -> i64;

        #[link_name = "http_request"]
        fn host_http_request(req_ptr: i32, req_len: i32) -> i64;
    }

    pub struct HttpResponse {
        pub status: u16,
        pub body: Option<String>,
        pub error: Option<String>,
    }

    /// Perform an HTTP GET. The host enforces scheme restrictions (default:
    /// HTTPS only) and body size limits.
    ///
    /// Returns an `HttpResponse` with the status code and body. On network
    /// errors, `status` is 0 and `error` contains the message.
    pub fn http_fetch(url: &str) -> HttpResponse {
        let bytes = url.as_bytes();
        let packed = unsafe { host_http_fetch(bytes.as_ptr() as i32, bytes.len() as i32) };
        let json = unsafe { super::unpack(packed) };
        match json {
            Some(s) => parse_http_response(s),
            None => HttpResponse { status: 0, body: None, error: None },
        }
    }

    /// Build the JSON request descriptor the host's `http_request` import
    /// decodes. Pure and dependency-free so it can be unit-tested natively.
    /// Header and body values are JSON-escaped; `None` body serialises as
    /// `null`. Header order is preserved (caller-defined).
    pub fn build_request_json(
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> String {
        let mut s = String::with_capacity(64 + url.len());
        s.push_str("{\"method\":");
        super::json_escape_into(&mut s, method);
        s.push_str(",\"url\":");
        super::json_escape_into(&mut s, url);
        s.push_str(",\"headers\":{");
        for (i, (k, v)) in headers.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            super::json_escape_into(&mut s, k);
            s.push(':');
            super::json_escape_into(&mut s, v);
        }
        s.push_str("},\"body\":");
        match body {
            Some(b) => super::json_escape_into(&mut s, b),
            None => s.push_str("null"),
        }
        s.push('}');
        s
    }

    /// Perform an arbitrary HTTP request (method + headers + optional body).
    /// The host enforces the same scheme/host and body-size policy as
    /// `http_fetch`. Returns status + body, or status 0 + error on failure.
    pub fn http_request(
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> HttpResponse {
        let req = build_request_json(method, url, headers, body);
        let bytes = req.as_bytes();
        let packed = unsafe { host_http_request(bytes.as_ptr() as i32, bytes.len() as i32) };
        let json = unsafe { super::unpack(packed) };
        match json {
            Some(s) => parse_http_response(s),
            None => HttpResponse { status: 0, body: None, error: None },
        }
    }

    // The host writes JSON: {"status":200,"body":"..."} or
    // {"status":0,"body":null,"error":"..."}
    // Hand-rolled because we're no_std with zero deps.
    //
    // The host JSON-escapes `body` and `error` (a body containing newlines or
    // quotes arrives as literal `\n`, `\"`, `\\`). We must JSON-UNESCAPE these
    // back to their real bytes before handing them to the skill, otherwise a
    // multi-line text body or a JSON-string body is mangled.
    pub(crate) fn parse_http_response(json: &str) -> HttpResponse {
        let status = parse_status(json);
        let body = extract_raw_json_string(json, "\"body\":").map(json_unescape);
        let error = extract_raw_json_string(json, "\"error\":").map(json_unescape);
        HttpResponse { status, body, error }
    }

    /// JSON-unescape the inner span of a JSON string (the bytes BETWEEN the
    /// surrounding quotes, escapes still intact) into an owned `String`.
    /// Lenient: unknown `\x` yields `x`; a lone/invalid `\u` surrogate yields
    /// U+FFFD rather than panicking.
    fn json_unescape(inner: &str) -> String {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('b') => out.push('\u{0008}'),
                Some('f') => out.push('\u{000C}'),
                Some('u') => {
                    match read_hex4(&mut chars) {
                        Some(hi) if (0xD800..=0xDBFF).contains(&hi) => {
                            // High surrogate: needs a following \uXXXX low surrogate.
                            let mut combined = None;
                            if chars.peek() == Some(&'\\') {
                                // Tentatively consume the backslash + 'u'.
                                let mut lookahead = chars.clone();
                                lookahead.next(); // '\\'
                                if lookahead.next() == Some('u') {
                                    if let Some(lo) = read_hex4(&mut lookahead) {
                                        if (0xDC00..=0xDFFF).contains(&lo) {
                                            let cp = 0x10000
                                                + (((hi - 0xD800) as u32) << 10)
                                                + (lo - 0xDC00) as u32;
                                            if let Some(ch) = char::from_u32(cp) {
                                                combined = Some(ch);
                                                chars = lookahead;
                                            }
                                        }
                                    }
                                }
                            }
                            match combined {
                                Some(ch) => out.push(ch),
                                None => out.push('\u{FFFD}'),
                            }
                        }
                        Some(cp) => {
                            // Low surrogate alone, or a BMP scalar value.
                            match char::from_u32(cp as u32) {
                                Some(ch) => out.push(ch),
                                None => out.push('\u{FFFD}'),
                            }
                        }
                        None => out.push('\u{FFFD}'),
                    }
                }
                Some(other) => out.push(other),
                None => {}
            }
        }
        out
    }

    /// Read exactly 4 hex digits from the iterator, returning the u16 value.
    /// Returns `None` if fewer than 4 hex digits are available.
    fn read_hex4(chars: &mut core::iter::Peekable<core::str::Chars<'_>>) -> Option<u16> {
        let mut v: u16 = 0;
        for _ in 0..4 {
            let d = chars.next()?.to_digit(16)?;
            v = (v << 4) | d as u16;
        }
        Some(v)
    }

    fn parse_status(json: &str) -> u16 {
        if let Some(pos) = json.find("\"status\":") {
            let rest = &json[pos + 9..];
            let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
            if let Ok(n) = u16::from_str(rest[..end].trim()) {
                return n;
            }
        }
        0
    }

    fn extract_raw_json_string<'a>(json: &'a str, key: &str) -> Option<&'a str> {
        let pos = json.find(key)?;
        let rest = &json[pos + key.len()..];
        let trimmed = rest.trim_start();
        if trimmed.starts_with("null") {
            return None;
        }
        if !trimmed.starts_with('"') {
            return None;
        }
        let inner = &trimmed[1..];
        // Find the closing quote (not preceded by backslash)
        let mut i = 0;
        let bytes = inner.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                return Some(&inner[..i]);
            }
            i += 1;
        }
        None
    }

    // core doesn't have u16::from_str, so we use a minimal version
    trait FromStrMinimal: Sized {
        fn from_str(s: &str) -> Result<Self, ()>;
    }

    impl FromStrMinimal for u16 {
        fn from_str(s: &str) -> Result<Self, ()> {
            let mut n: u16 = 0;
            for b in s.bytes() {
                if !b.is_ascii_digit() {
                    return Err(());
                }
                n = n.checked_mul(10).ok_or(())?.checked_add((b - b'0') as u16).ok_or(())?;
            }
            Ok(n)
        }
    }
}

#[cfg(feature = "http")]
pub use http_impl::{build_request_json, http_fetch, http_request, HttpResponse};

// ---------------------------------------------------------------------------
// Authorize (feature = "authorize")
// ---------------------------------------------------------------------------

#[cfg(feature = "authorize")]
mod authorize_impl {
    #[cfg(not(feature = "std"))]
    use alloc::{string::{String, ToString}, vec::Vec};

    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "authorize"]
        fn host_authorize(req_ptr: i32, req_len: i32) -> i64;
        #[link_name = "oauth_redirect_uri"]
        fn host_oauth_redirect_uri() -> i64;
    }

    /// The callback params the browser returned (e.g. `code`, `state`).
    pub struct AuthorizeResult {
        pub ok: bool,
        pub params: Vec<(String, String)>,
        pub error: Option<String>,
    }

    impl AuthorizeResult {
        /// Look a returned param up by key.
        pub fn get(&self, key: &str) -> Option<&str> {
            self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
        }
    }

    /// Build the `{auth_url,redirect_uri,timeout_ms}` request JSON the host
    /// decodes. Pure + native-testable. `auth_url`/`redirect_uri` are
    /// JSON-escaped.
    pub fn build_authorize_json(auth_url: &str, redirect_uri: &str, timeout_ms: u64) -> String {
        let mut s = String::with_capacity(64 + auth_url.len() + redirect_uri.len());
        s.push_str("{\"auth_url\":");
        super::json_escape_into(&mut s, auth_url);
        s.push_str(",\"redirect_uri\":");
        super::json_escape_into(&mut s, redirect_uri);
        s.push_str(",\"timeout_ms\":");
        // u64 has no escaping concerns; push decimal directly.
        push_u64(&mut s, timeout_ms);
        s.push('}');
        s
    }

    fn push_u64(out: &mut String, mut n: u64) {
        if n == 0 {
            out.push('0');
            return;
        }
        let mut buf = [0u8; 20];
        let mut i = buf.len();
        while n > 0 {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
        }
        out.push_str(core::str::from_utf8(&buf[i..]).unwrap());
    }

    /// Open `auth_url` in the system browser, wait up to `timeout_ms` for the
    /// redirect to `redirect_uri`, and return the callback params. On failure
    /// `ok` is false and `error` is one of `cancelled`/`timeout`/`no_browser`/
    /// `mismatch`/`bad_request`.
    pub fn authorize(auth_url: &str, redirect_uri: &str, timeout_ms: u64) -> AuthorizeResult {
        let req = build_authorize_json(auth_url, redirect_uri, timeout_ms);
        let bytes = req.as_bytes();
        let packed = unsafe { host_authorize(bytes.as_ptr() as i32, bytes.len() as i32) };
        match unsafe { super::unpack(packed) } {
            Some(s) => parse_authorize_result(s),
            None => AuthorizeResult { ok: false, params: Vec::new(), error: Some("no_browser".into()) },
        }
    }

    /// The host's canonical OAuth redirect URI (the App Link Ari intercepts).
    /// Build your authorization URL with this and pass it to `authorize`.
    pub fn oauth_redirect_uri() -> String {
        let packed = unsafe { host_oauth_redirect_uri() };
        match unsafe { super::unpack(packed) } {
            Some(s) => s.to_string(),
            None => String::new(),
        }
    }

    fn parse_authorize_result(json: &str) -> AuthorizeResult {
        // Host emits {"ok":bool,"params":{...},"error":null|".."}. Reuse the
        // SDK's serde (available under `alloc`) — authorize already implies a
        // skill big enough to carry it. Decode via serde_json::Value.
        let v: serde_json::Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return AuthorizeResult { ok: false, params: Vec::new(), error: Some("bad_response".into()) },
        };
        let ok = v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false);
        let error = v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string());
        let mut params = Vec::new();
        if let Some(obj) = v.get("params").and_then(|p| p.as_object()) {
            for (k, val) in obj {
                if let Some(sv) = val.as_str() {
                    params.push((k.clone(), sv.to_string()));
                }
            }
        }
        AuthorizeResult { ok, params, error }
    }
}

#[cfg(feature = "authorize")]
pub use authorize_impl::{authorize, build_authorize_json, oauth_redirect_uri, AuthorizeResult};

// ---------------------------------------------------------------------------
// Crypto (feature = "crypto")
// ---------------------------------------------------------------------------

#[cfg(feature = "crypto")]
pub mod crypto {
    #[cfg(not(feature = "std"))]
    use alloc::string::String;
    use sha2::{Digest, Sha256};

    /// SHA-256 digest of `data` (32 bytes).
    pub fn sha256(data: &[u8]) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(data);
        let out = h.finalize();
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&out);
        arr
    }

    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    /// base64url WITHOUT padding (RFC 4648 §5), as PKCE requires.
    pub fn base64url_nopad(data: &[u8]) -> String {
        let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
        for chunk in data.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            if chunk.len() > 1 {
                out.push(ALPHABET[((n >> 6) & 0x3f) as usize] as char);
            }
            if chunk.len() > 2 {
                out.push(ALPHABET[(n & 0x3f) as usize] as char);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Storage (feature = "storage")
// ---------------------------------------------------------------------------

#[cfg(feature = "storage")]
mod storage_impl {
    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "storage_get"]
        fn host_storage_get(key_ptr: i32, key_len: i32) -> i64;

        #[link_name = "storage_set"]
        fn host_storage_set(
            key_ptr: i32,
            key_len: i32,
            val_ptr: i32,
            val_len: i32,
        ) -> i32;
    }

    /// Read a value from this skill's key-value store.
    /// Returns `None` if the key doesn't exist.
    pub fn storage_get(key: &str) -> Option<&'static str> {
        let kb = key.as_bytes();
        let packed = unsafe { host_storage_get(kb.as_ptr() as i32, kb.len() as i32) };
        unsafe { super::unpack(packed) }
    }

    /// Write a value to this skill's key-value store.
    /// Returns `true` on success, `false` on any failure (key/value too
    /// large, total storage cap exceeded, I/O error).
    pub fn storage_set(key: &str, value: &str) -> bool {
        let kb = key.as_bytes();
        let vb = value.as_bytes();
        let rc = unsafe {
            host_storage_set(
                kb.as_ptr() as i32,
                kb.len() as i32,
                vb.as_ptr() as i32,
                vb.len() as i32,
            )
        };
        rc == 0
    }
}

#[cfg(feature = "storage")]
pub use storage_impl::{storage_get, storage_set};

// ---------------------------------------------------------------------------
// Platform tasks (feature = "tasks")
// ---------------------------------------------------------------------------

#[cfg(feature = "tasks")]
mod tasks_impl {
    #[cfg(not(feature = "std"))]
    use alloc::{string::String, vec::Vec};

    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "tasks_provider_installed"]
        fn host_tasks_provider_installed() -> i32;
        #[link_name = "tasks_list_lists"]
        fn host_tasks_list_lists() -> i64;
        #[link_name = "tasks_insert"]
        fn host_tasks_insert(params_ptr: i32, params_len: i32) -> i64;
        #[link_name = "tasks_delete"]
        fn host_tasks_delete(id: i64) -> i32;
        #[link_name = "tasks_query_in_range"]
        fn host_tasks_query_in_range(start_ms: i64, end_ms: i64, limit: i32) -> i64;
    }

    /// One writable task list the user can target. `id` is the stable
    /// provider-supplied identifier; `account_name` disambiguates when
    /// two lists share a display name (e.g. "Personal" across two
    /// CalDAV accounts). Empty string if the host has no such concept.
    #[derive(Debug, Clone, serde::Deserialize)]
    pub struct TaskList {
        pub id: u64,
        pub display_name: String,
        #[serde(default)]
        pub account_name: String,
    }

    /// Parameters for [`tasks_insert`]. Separate struct so adding
    /// fields later doesn't break the ABI.
    #[derive(Debug, Clone, serde::Serialize)]
    pub struct InsertTaskParams<'a> {
        pub list_id: u64,
        pub title: &'a str,
        /// UTC epoch ms. `None` for untimed tasks (shopping list etc).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub due_ms: Option<i64>,
        /// When true, `due_ms` is interpreted as a wall-clock date;
        /// the time portion is ignored by the provider.
        pub due_all_day: bool,
        /// IANA timezone id (`"Europe/London"`). Required by some
        /// providers when `due_ms` is a precise instant; ignored for
        /// all-day tasks. `None` if the skill doesn't know.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub tz_id: Option<&'a str>,
    }

    /// Is any task provider available on this host right now? Returns
    /// false on hosts that don't implement the capability at all, and
    /// on hosts whose backing provider isn't installed (e.g. Android
    /// without Tasks.org / OpenTasks). The skill should call this
    /// before list/insert/delete and degrade gracefully if false.
    pub fn tasks_provider_installed() -> bool {
        unsafe { host_tasks_provider_installed() == 1 }
    }

    /// All writable task lists the skill can target. Empty when the
    /// provider isn't installed or has no lists configured yet.
    pub fn tasks_list_lists() -> Vec<TaskList> {
        let packed = unsafe { host_tasks_list_lists() };
        let Some(json) = (unsafe { super::unpack(packed) }) else {
            return Vec::new();
        };
        serde_json::from_str(json).unwrap_or_default()
    }

    /// Insert a task. Returns the provider's row id on success;
    /// `None` on permission failure / invalid list / IO error. The
    /// host logs details via the log sink.
    pub fn tasks_insert(params: &InsertTaskParams<'_>) -> Option<u64> {
        let json = serde_json::to_string(params).ok()?;
        let bytes = json.as_bytes();
        let packed = unsafe { host_tasks_insert(bytes.as_ptr() as i32, bytes.len() as i32) };
        if packed == 0 {
            None
        } else {
            Some(packed as u64)
        }
    }

    /// Hard-delete a task by its provider row id. Returns true if the
    /// row existed and was removed; false on permission / IO failure
    /// or if the id doesn't exist.
    pub fn tasks_delete(id: u64) -> bool {
        unsafe { host_tasks_delete(id as i64) == 1 }
    }

    /// One row from [`tasks_query_in_range`]. Always-timed: untimed
    /// tasks (no `due` value) don't appear in range queries.
    #[derive(Debug, Clone, serde::Deserialize)]
    pub struct TaskRow {
        pub id: u64,
        pub title: String,
        /// UTC epoch ms for the task's due time.
        pub due_ms: i64,
        /// True when only the date portion of `due_ms` is meaningful
        /// (the provider stored it as an all-day task).
        pub due_all_day: bool,
        pub list_id: u64,
    }

    /// Tasks with due time in `[start_ms, end_ms)`, ordered by due
    /// ascending and capped at `limit`. Empty Vec when no provider
    /// is installed, the read permission is missing, or the range
    /// is empty.
    pub fn tasks_query_in_range(start_ms: i64, end_ms: i64, limit: u32) -> Vec<TaskRow> {
        let packed =
            unsafe { host_tasks_query_in_range(start_ms, end_ms, limit as i32) };
        let Some(json) = (unsafe { super::unpack(packed) }) else {
            return Vec::new();
        };
        serde_json::from_str(json).unwrap_or_default()
    }
}

#[cfg(feature = "tasks")]
pub use tasks_impl::{
    tasks_delete, tasks_insert, tasks_list_lists, tasks_provider_installed,
    tasks_query_in_range, InsertTaskParams, TaskList, TaskRow,
};

// ---------------------------------------------------------------------------
// Platform calendar (feature = "calendar")
// ---------------------------------------------------------------------------

#[cfg(feature = "calendar")]
mod calendar_impl {
    #[cfg(not(feature = "std"))]
    use alloc::{string::String, vec::Vec};

    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "calendar_has_write_permission"]
        fn host_calendar_has_write_permission() -> i32;
        #[link_name = "calendar_list_calendars"]
        fn host_calendar_list_calendars() -> i64;
        #[link_name = "calendar_insert"]
        fn host_calendar_insert(params_ptr: i32, params_len: i32) -> i64;
        #[link_name = "calendar_delete"]
        fn host_calendar_delete(id: i64) -> i32;
        #[link_name = "calendar_query_in_range"]
        fn host_calendar_query_in_range(start_ms: i64, end_ms: i64, limit: i32) -> i64;
    }

    /// One writable calendar the user can target.
    #[derive(Debug, Clone, serde::Deserialize)]
    pub struct Calendar {
        pub id: u64,
        pub display_name: String,
        #[serde(default)]
        pub account_name: String,
        /// ARGB colour (Android's native format); `None` if the host
        /// doesn't expose one.
        #[serde(default)]
        pub color_argb: Option<i32>,
    }

    /// Parameters for [`calendar_insert`].
    #[derive(Debug, Clone, serde::Serialize)]
    pub struct InsertCalendarEventParams<'a> {
        pub calendar_id: u64,
        pub title: &'a str,
        /// UTC epoch ms the event starts at.
        pub start_ms: i64,
        /// Event length. Most providers require non-zero.
        pub duration_minutes: u32,
        /// Reminder offset in minutes. 0 = no reminder.
        pub reminder_minutes_before: u32,
        /// IANA timezone id. Provider stores this in `EVENT_TIMEZONE`.
        pub tz_id: &'a str,
    }

    /// Does the host have write permission to at least one calendar?
    /// On Android this reflects the runtime `WRITE_CALENDAR` grant.
    pub fn calendar_has_write_permission() -> bool {
        unsafe { host_calendar_has_write_permission() == 1 }
    }

    pub fn calendar_list_calendars() -> Vec<Calendar> {
        let packed = unsafe { host_calendar_list_calendars() };
        let Some(json) = (unsafe { super::unpack(packed) }) else {
            return Vec::new();
        };
        serde_json::from_str(json).unwrap_or_default()
    }

    pub fn calendar_insert(params: &InsertCalendarEventParams<'_>) -> Option<u64> {
        let json = serde_json::to_string(params).ok()?;
        let bytes = json.as_bytes();
        let packed = unsafe { host_calendar_insert(bytes.as_ptr() as i32, bytes.len() as i32) };
        if packed == 0 {
            None
        } else {
            Some(packed as u64)
        }
    }

    pub fn calendar_delete(id: u64) -> bool {
        unsafe { host_calendar_delete(id as i64) == 1 }
    }

    /// One row from [`calendar_query_in_range`]. Recurring events
    /// expand to one row per concrete instance whose start lands in
    /// the queried window.
    #[derive(Debug, Clone, serde::Deserialize)]
    pub struct CalendarEventRow {
        pub id: u64,
        pub title: String,
        /// UTC epoch ms the instance starts at.
        pub start_ms: i64,
        /// UTC epoch ms the instance ends at. May equal `start_ms`
        /// when the provider doesn't store a duration.
        pub end_ms: i64,
        pub all_day: bool,
        pub calendar_id: u64,
    }

    /// Event instances starting in `[start_ms, end_ms)`, ordered by
    /// start ascending and capped at `limit`.
    pub fn calendar_query_in_range(
        start_ms: i64,
        end_ms: i64,
        limit: u32,
    ) -> Vec<CalendarEventRow> {
        let packed =
            unsafe { host_calendar_query_in_range(start_ms, end_ms, limit as i32) };
        let Some(json) = (unsafe { super::unpack(packed) }) else {
            return Vec::new();
        };
        serde_json::from_str(json).unwrap_or_default()
    }
}

#[cfg(feature = "calendar")]
pub use calendar_impl::{
    calendar_delete, calendar_has_write_permission, calendar_insert, calendar_list_calendars,
    calendar_query_in_range, CalendarEventRow,
    Calendar, InsertCalendarEventParams,
};

// ---------------------------------------------------------------------------
// Device location (feature = "location")
// ---------------------------------------------------------------------------

#[cfg(feature = "location")]
mod location_impl {
    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "location_current"]
        fn host_location_current(max_age_ms: i64, timeout_ms: i64) -> i64;
    }

    /// Outcome of a location request. Only `Ok` carries a real fix.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum LocationStatus {
        Ok,
        PermissionDenied,
        Unavailable,
        Timeout,
    }

    /// A coarse location fix, or the reason there isn't one.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Location {
        pub status: LocationStatus,
        /// Decimal degrees; valid only when `status == Ok`.
        pub lat: f64,
        pub lon: f64,
        /// Horizontal accuracy estimate, metres.
        pub accuracy_m: f64,
        /// UTC epoch ms the fix was taken. 0 unless `status == Ok`.
        pub timestamp_ms: i64,
    }

    impl Location {
        /// A coordinate-less `Location` carrying `status`. Used for every
        /// non-`Ok` outcome so the struct's "coords valid only when Ok"
        /// invariant holds regardless of what the host sent.
        fn with_status(status: LocationStatus) -> Self {
            Location {
                status,
                lat: 0.0,
                lon: 0.0,
                accuracy_m: 0.0,
                timestamp_ms: 0,
            }
        }

        fn unavailable() -> Self {
            Location::with_status(LocationStatus::Unavailable)
        }
    }

    /// Parse the host's result JSON. Any malformed input or unknown
    /// status degrades to `Unavailable` — a skill never panics on a
    /// bad fix. Split out so it's unit-testable off-wasm.
    pub(crate) fn parse_location_json(json: &str) -> Location {
        let v: serde_json::Value = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(_) => return Location::unavailable(),
        };
        let status = match v.get("status").and_then(|s| s.as_str()) {
            Some("ok") => LocationStatus::Ok,
            Some("permission_denied") => LocationStatus::PermissionDenied,
            Some("timeout") => LocationStatus::Timeout,
            Some("unavailable") => LocationStatus::Unavailable,
            _ => return Location::unavailable(),
        };
        // Coordinates are only meaningful on a real fix. For any non-`Ok`
        // status, ignore whatever the host put in the numeric fields and
        // return zeroed coords, upholding the struct's documented invariant.
        if status != LocationStatus::Ok {
            return Location::with_status(status);
        }
        Location {
            status,
            lat: v.get("lat").and_then(|x| x.as_f64()).unwrap_or(0.0),
            lon: v.get("lon").and_then(|x| x.as_f64()).unwrap_or(0.0),
            accuracy_m: v.get("accuracy_m").and_then(|x| x.as_f64()).unwrap_or(0.0),
            timestamp_ms: v.get("timestamp_ms").and_then(|x| x.as_i64()).unwrap_or(0),
        }
    }

    /// Coarse device location with default freshness/timeout (10 min / 5 s).
    pub fn location() -> Location {
        location_with(600_000, 5_000)
    }

    /// Coarse device location. `max_age_ms`: accept a cached fix at least
    /// this fresh; else request one. `timeout_ms`: give up on an active
    /// fix after this long (→ `Timeout`).
    pub fn location_with(max_age_ms: i64, timeout_ms: i64) -> Location {
        let packed = unsafe { host_location_current(max_age_ms, timeout_ms) };
        match unsafe { super::unpack(packed) } {
            Some(json) => parse_location_json(json),
            None => Location::unavailable(),
        }
    }
}

#[cfg(feature = "location")]
pub use location_impl::{location, location_with, Location, LocationStatus};

// ---------------------------------------------------------------------------
// Media services (feature = "media")
// ---------------------------------------------------------------------------

#[cfg(feature = "media")]
mod media_impl {
    extern crate alloc;
    use alloc::string::String;
    use alloc::vec::Vec;

    #[cfg(target_arch = "wasm32")]
    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "media_services"]
        fn host_media_services() -> i64;

        #[link_name = "media_service_details"]
        fn host_media_service_details() -> i64;
    }

    pub(crate) fn parse_ids_json(json: &str) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(json).unwrap_or_default()
    }

    /// A music service the host can play. `web` is true when it has no app
    /// for it and plays it in the browser instead, as Ari for Linux does for
    /// Tidal; the skill then opens the service's web player itself.
    #[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
    pub struct MediaService {
        pub id: String,
        #[serde(default)]
        pub web: bool,
    }

    pub(crate) fn parse_details_json(json: &str) -> Vec<MediaService> {
        serde_json::from_str::<Vec<MediaService>>(json).unwrap_or_default()
    }

    /// Every music service the host can play: the installed apps, then the
    /// ones it plays in the browser. Needs an engine with the
    /// `media_service_details` import; on an older one the skill won't load.
    pub fn media_service_details() -> Vec<MediaService> {
        #[cfg(target_arch = "wasm32")]
        {
            let packed = unsafe { host_media_service_details() };
            match unsafe { super::unpack(packed) } {
                Some(json) => parse_details_json(json),
                None => Vec::new(),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Vec::new()
        }
    }

    /// Canonical ids of the installed music services the host recognises.
    /// Empty when the host has no media implementation.
    pub fn media_services() -> Vec<String> {
        #[cfg(target_arch = "wasm32")]
        {
            let packed = unsafe { host_media_services() };
            match unsafe { super::unpack(packed) } {
                Some(json) => parse_ids_json(json),
                None => Vec::new(),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Vec::new()
        }
    }
}

#[cfg(feature = "media")]
pub use media_impl::{media_service_details, media_services, MediaService};

#[cfg(feature = "contacts")]
mod contacts_impl {
    extern crate alloc;
    use alloc::string::String;
    use alloc::vec::Vec;
    use serde::Deserialize;

    #[cfg(target_arch = "wasm32")]
    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "contacts_permission_granted"]
        fn host_contacts_permission_granted() -> i32;

        #[link_name = "contacts_lookup"]
        fn host_contacts_lookup(ptr: i32, len: i32) -> i64;
    }

    /// One way to reach a contact. `service` is a canonical id — "sms",
    /// "whatsapp", "telegram" — and `id` is what that service addresses them
    /// by. Treat `id` as opaque: hand it back to the host, don't parse it.
    #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
    pub struct ContactChannel {
        pub service: String,
        pub id: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
    pub struct Contact {
        pub display_name: String,
        pub channels: Vec<ContactChannel>,
    }

    pub(crate) fn parse_contacts_json(json: &str) -> Vec<Contact> {
        serde_json::from_str::<Vec<Contact>>(json).unwrap_or_default()
    }

    /// Whether the host currently holds the address-book permission.
    ///
    /// Check this in `score()` and decline rather than matching — a skill
    /// that wins the round and then can't look anything up has cost the user
    /// their answer. "I can't look" and "nobody by that name" are different
    /// answers and should sound different.
    pub fn contacts_permission_granted() -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            unsafe { host_contacts_permission_granted() != 0 }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            false
        }
    }

    /// Contacts whose name matches `query`.
    ///
    /// Lookup only — there is deliberately no way to list the address book.
    /// An empty or whitespace query returns nothing rather than everything.
    ///
    /// More than one result is the normal case, not an error: ask the user
    /// which one they meant with `await_reply`.
    pub fn contacts_lookup(query: &str) -> Vec<Contact> {
        #[cfg(target_arch = "wasm32")]
        {
            let bytes = query.as_bytes();
            let packed =
                unsafe { host_contacts_lookup(bytes.as_ptr() as i32, bytes.len() as i32) };
            match unsafe { super::unpack(packed) } {
                Some(json) => parse_contacts_json(json),
                None => Vec::new(),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = query;
            Vec::new()
        }
    }
}

#[cfg(feature = "contacts")]
pub use contacts_impl::{contacts_lookup, contacts_permission_granted, Contact, ContactChannel};

#[cfg(feature = "reply")]
mod reply_impl {
    extern crate alloc;
    use alloc::string::String;
    use alloc::vec::Vec;

    #[cfg(target_arch = "wasm32")]
    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "live_conversations"]
        fn host_live_conversations() -> i64;
    }

    pub(crate) fn parse_names_json(json: &str) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(json).unwrap_or_default()
    }

    /// Who the user has a live conversation with, newest first.
    ///
    /// A live conversation is one with a notification still showing, which is
    /// the only kind that can be replied into. Empty when there are none, when
    /// the host has no notification access, or on a host with no notifications
    /// at all — all of which mean the same thing to a skill: compose instead.
    ///
    /// Names only. The frontend reads notifications to know this; nothing it
    /// learns doing so reaches your skill.
    pub fn live_conversations() -> Vec<String> {
        #[cfg(target_arch = "wasm32")]
        {
            let packed = unsafe { host_live_conversations() };
            match unsafe { super::unpack(packed) } {
                Some(json) => parse_names_json(json),
                None => Vec::new(),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Vec::new()
        }
    }
}

#[cfg(feature = "reply")]
pub use reply_impl::live_conversations;

// ---------------------------------------------------------------------------
// Local clock (feature = "clock")
// ---------------------------------------------------------------------------

#[cfg(feature = "clock")]
mod clock_impl {
    #[cfg(not(feature = "std"))]
    use alloc::string::{String, ToString};

    #[link(wasm_import_module = "ari")]
    extern "C" {
        #[link_name = "local_now_components"]
        fn host_local_now_components() -> i64;
        #[link_name = "local_timezone_id"]
        fn host_local_timezone_id() -> i64;
    }

    /// Current datetime broken into local-timezone components. Returned
    /// by [`local_now_components`]. A skill uses these to interpret
    /// "today", "next Friday", "on the 27th" relative to the user's
    /// timezone — which the skill can't compute itself from
    /// [`now_ms`] alone because WASM has no TZ database.
    #[derive(Debug, Clone, serde::Deserialize)]
    pub struct LocalTimeComponents {
        pub year: i32,
        /// 1..=12
        pub month: u8,
        /// 1..=31
        pub day: u8,
        /// 0..=23
        pub hour: u8,
        /// 0..=59
        pub minute: u8,
        /// 0..=59
        pub second: u8,
        /// ISO weekday: 0=Monday..6=Sunday.
        pub weekday: u8,
        /// IANA timezone id, or `"UTC"` on hosts with no TZ database.
        pub tz_id: String,
    }

    /// Read the current datetime in the host's local timezone.
    /// Always available (no capability required). Returns an all-zero
    /// epoch-style fallback if the marshalling fails, which shouldn't
    /// happen on a correctly-implemented host.
    pub fn local_now_components() -> LocalTimeComponents {
        let packed = unsafe { host_local_now_components() };
        let Some(json) = (unsafe { super::unpack(packed) }) else {
            return LocalTimeComponents {
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
                weekday: 3, // 1970-01-01 was a Thursday
                tz_id: "UTC".into(),
            };
        };
        serde_json::from_str(json).unwrap_or(LocalTimeComponents {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            weekday: 3,
            tz_id: "UTC".into(),
        })
    }

    /// IANA timezone id for the host's current locale, or `"UTC"` on
    /// hosts without a TZ database.
    pub fn local_timezone_id() -> String {
        let packed = unsafe { host_local_timezone_id() };
        unsafe { super::unpack(packed) }
            .map(|s| s.to_string())
            .unwrap_or_else(|| "UTC".into())
    }
}

#[cfg(feature = "clock")]
pub use clock_impl::{local_now_components, local_timezone_id, LocalTimeComponents};

// ---------------------------------------------------------------------------
// Interactive settings (feature = "settings")
//
// A skill that declares a `settings_query` export is called by the host at
// settings-time with `{field, values}` JSON and must answer with
// `{ok, error?, options?, message?}` JSON. These helpers are PURE (no wasm
// ABI, no host imports) so skill authors get typed parse/build instead of
// hand-rolling that JSON — and so they're native-unit-testable.
// ---------------------------------------------------------------------------

#[cfg(feature = "settings")]
pub mod settings {
    #[cfg(not(feature = "std"))]
    use alloc::{string::{String, ToString}, vec::Vec, format};
    use serde::Deserialize;

    /// Parsed `{field, values}` input handed to the skill's `settings_query`.
    /// `field` is the settings field the host is asking about (e.g. the
    /// dropdown being populated); `values` carries the current value of every
    /// other field in the form so the query can use them (a base URL + token
    /// to go fetch the option list, say).
    #[derive(Deserialize)]
    pub struct SettingsQueryInput {
        pub field: String,
        #[serde(default)]
        pub values: alloc_map::Map,
    }

    impl SettingsQueryInput {
        /// The current value of sibling field `key`, or `None` if it isn't
        /// present in the form.
        pub fn value(&self, key: &str) -> Option<&str> {
            self.values.get(key)
        }
    }

    /// Parse the host's `{field, values}` payload. Returns `None` if the JSON
    /// is malformed or missing the `field` key.
    pub fn parse_query_input(json: &str) -> Option<SettingsQueryInput> {
        serde_json::from_str(json).ok()
    }

    /// Parsed `{action, values}` input handed to a skill's `settings_action`
    /// export. `action` is the field key of the button that was pressed.
    #[derive(Deserialize)]
    pub struct SettingsActionInput {
        pub action: String,
        #[serde(default)]
        pub values: alloc_map::Map,
    }

    impl SettingsActionInput {
        /// Current value of sibling field `key`, or `None`.
        pub fn value(&self, key: &str) -> Option<&str> {
            self.values.get(key)
        }
    }

    /// Parse the host's `{action, values}` payload. `None` if malformed.
    pub fn parse_action_input(json: &str) -> Option<SettingsActionInput> {
        serde_json::from_str(json).ok()
    }

    /// One dropdown option: the stored `value` and the human-facing `label`.
    pub struct SelectOpt {
        pub value: String,
        pub label: String,
    }

    /// Builder for the `{ok,error?,options?,message?,refresh?}` result the host
    /// decodes. Construct via [`SettingsResult::options`],
    /// [`SettingsResult::validated`], or [`SettingsResult::error`], optionally
    /// chain [`with_refresh`](Self::with_refresh), then call
    /// [`to_json`](Self::to_json).
    pub struct SettingsResult {
        ok: bool,
        error: Option<String>,
        options: Vec<SelectOpt>,
        message: Option<String>,
        refresh: bool,
    }

    impl SettingsResult {
        /// Success carrying a list of dropdown options to render.
        pub fn options(opts: Vec<SelectOpt>) -> Self {
            SettingsResult { ok: true, error: None, options: opts, message: None, refresh: false }
        }

        /// Success carrying a short confirmation message (e.g. "Connected").
        pub fn validated(message: &str) -> Self {
            SettingsResult {
                ok: true,
                error: None,
                options: Vec::new(),
                message: Some(message.to_string()),
                refresh: false,
            }
        }

        /// Failure carrying an error message for the user.
        pub fn error(message: &str) -> Self {
            SettingsResult {
                ok: false,
                error: Some(message.to_string()),
                options: Vec::new(),
                message: None,
                refresh: false,
            }
        }

        /// Mark the result so the host re-runs dependent settings queries
        /// (e.g. re-fetch a dynamic_select after this action minted creds).
        pub fn with_refresh(mut self) -> Self {
            self.refresh = true;
            self
        }

        /// Serialise to the wire JSON the host expects. `error`/`message` are
        /// only emitted when set; `options` only when non-empty; `refresh` only
        /// when true.
        pub fn to_json(&self) -> String {
            let mut s = String::from("{\"ok\":");
            s.push_str(if self.ok { "true" } else { "false" });
            if let Some(e) = &self.error {
                s.push_str(",\"error\":");
                s.push_str(&json_str(e));
            }
            if let Some(m) = &self.message {
                s.push_str(",\"message\":");
                s.push_str(&json_str(m));
            }
            if self.refresh {
                s.push_str(",\"refresh\":true");
            }
            if !self.options.is_empty() {
                s.push_str(",\"options\":[");
                for (i, o) in self.options.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    s.push_str(&format!(
                        "{{\"value\":{},\"label\":{}}}",
                        json_str(&o.value),
                        json_str(&o.label)
                    ));
                }
                s.push(']');
            }
            s.push('}');
            s
        }
    }

    /// JSON-encode `s` as a quoted, escaped string literal. Reuses
    /// `serde_json::Value` (available under `alloc`) so the escaping matches
    /// the rest of the SDK's serde-emitted JSON exactly.
    fn json_str(s: &str) -> String {
        serde_json::Value::String(s.to_string()).to_string()
    }

    /// Minimal string->string map deserialized from a JSON object, no_std-safe.
    /// Backs [`SettingsQueryInput::values`]; preserves nothing fancy, just
    /// enough to look sibling-field values up by key.
    pub mod alloc_map {
        #[cfg(not(feature = "std"))]
        use alloc::{string::String, vec::Vec, collections::BTreeMap};
        #[cfg(feature = "std")]
        use std::collections::BTreeMap;
        use serde::Deserialize;

        #[derive(Default)]
        pub struct Map(Vec<(String, String)>);

        impl Map {
            pub fn get(&self, k: &str) -> Option<&str> {
                self.0.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str())
            }
        }

        impl<'de> Deserialize<'de> for Map {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let m: BTreeMap<String, String> = Deserialize::deserialize(d)?;
                Ok(Map(m.into_iter().collect()))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests (host-side only — these cover pure pack/decode logic, not the
// wasm32 ABI, so they run under the std default feature).
// ---------------------------------------------------------------------------

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    fn decode_packed(packed: i64) -> (u8, i32, i32) {
        let tag = ((packed as u64) >> 56) as u8;
        let ptr = (((packed as u64) >> 32) & 0x00FF_FFFF) as i32;
        let len = (packed as u64 & 0xFFFF_FFFF) as i32;
        (tag, ptr, len)
    }

    #[test]
    fn pack_response_text_sets_tag_zero() {
        // Simulate what respond_text would produce if ari_alloc returned, say,
        // ptr 2048 for a 10-byte payload. The tag byte MUST be zero so older
        // skills (and host fixtures) keep round-tripping as Response::Text.
        let tag = (RESPONSE_TAG_TEXT as i64) << 56;
        let ptr = (2048_i64 & 0x00FF_FFFF) << 32;
        let len = 10_i64;
        let packed = tag | ptr | len;
        assert_eq!(decode_packed(packed), (0x00, 2048, 10));
    }

    #[test]
    fn pack_response_action_sets_tag_one() {
        let tag = (RESPONSE_TAG_ACTION as i64) << 56;
        let ptr = (4096_i64 & 0x00FF_FFFF) << 32;
        let len = 42_i64;
        let packed = tag | ptr | len;
        assert_eq!(decode_packed(packed), (0x01, 4096, 42));
    }
}

#[cfg(all(test, feature = "settings"))]
mod settings_tests {
    use super::settings::{parse_query_input, SettingsResult, SelectOpt};

    #[test]
    fn parses_field_and_values() {
        let q = parse_query_input(r#"{"field":"agent_id","values":{"base_url":"http://h","token":"t"}}"#).unwrap();
        assert_eq!(q.field, "agent_id");
        assert_eq!(q.value("base_url"), Some("http://h"));
        assert_eq!(q.value("token"), Some("t"));
        assert_eq!(q.value("missing"), None);
    }

    #[test]
    fn builds_options_result() {
        let json = SettingsResult::options(vec![
            SelectOpt { value: "conversation.x".into(), label: "X".into() },
        ]).to_json();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["options"][0]["value"], "conversation.x");
        assert_eq!(v["options"][0]["label"], "X");
        assert!(v.get("error").is_none() || v["error"].is_null());
    }

    #[test]
    fn builds_error_and_validated_results() {
        let e: serde_json::Value = serde_json::from_str(&SettingsResult::error("bad token").to_json()).unwrap();
        assert_eq!(e["ok"], false);
        assert_eq!(e["error"], "bad token");
        let ok: serde_json::Value = serde_json::from_str(&SettingsResult::validated("Connected").to_json()).unwrap();
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["message"], "Connected");
    }
}

#[cfg(all(test, feature = "http"))]
mod http_request_tests {
    use super::http_impl::build_request_json;

    #[test]
    fn builds_post_with_headers_and_body() {
        let json = build_request_json(
            "POST",
            "http://homeassistant.local:8123/api/conversation/process",
            &[("Authorization", "Bearer abc"), ("Content-Type", "application/json")],
            Some(r#"{"text":"turn on lights"}"#),
        );
        assert_eq!(
            json,
            r#"{"method":"POST","url":"http://homeassistant.local:8123/api/conversation/process","headers":{"Authorization":"Bearer abc","Content-Type":"application/json"},"body":"{\"text\":\"turn on lights\"}"}"#
        );
    }

    #[test]
    fn builds_get_without_body() {
        let json = build_request_json("GET", "https://x/y", &[], None);
        assert_eq!(json, r#"{"method":"GET","url":"https://x/y","headers":{},"body":null}"#);
    }
}

#[cfg(all(test, feature = "http"))]
mod http_response_tests {
    use super::http_impl::parse_http_response;

    #[test]
    fn unescapes_multiline_body() {
        // host-style wrapper with an escaped multi-line body
        let wire = r#"{"status":200,"body":"a|b|Work\nc|d|home\n"}"#;
        let r = parse_http_response(wire);
        assert_eq!(r.status, 200);
        // REAL newlines, not literal backslash-n
        assert_eq!(r.body.as_deref(), Some("a|b|Work\nc|d|home\n"));
        assert_eq!(r.error, None);
    }

    #[test]
    fn unescapes_escaped_json_body() {
        // the conversation case: a JSON document as the body string. The host
        // JSON-escapes it once, so inner quotes arrive as \" and a newline
        // inside a value arrives as \n. After unescaping we get the real JSON
        // document with a real newline, which serde can then parse.
        let wire = r#"{"status":200,"body":"{\"k\":\"v\nx\"}"}"#;
        let r = parse_http_response(wire);
        assert_eq!(r.body.as_deref(), Some("{\"k\":\"v\nx\"}"));
    }

    #[test]
    fn double_backslash_then_n_is_literal_backslash_n() {
        // JSON \\n means: escaped backslash, then a literal 'n' — NOT a newline.
        let wire = r#"{"status":200,"body":"v\\nx"}"#;
        let r = parse_http_response(wire);
        assert_eq!(r.body.as_deref(), Some("v\\nx"));
    }

    #[test]
    fn passes_through_unicode_body() {
        let wire = r#"{"status":200,"body":"café"}"#;
        assert_eq!(parse_http_response(wire).body.as_deref(), Some("café"));
    }

    #[test]
    fn decodes_u_escape_bmp() {
        // é -> é
        let wire = r#"{"status":200,"body":"café"}"#;
        assert_eq!(parse_http_response(wire).body.as_deref(), Some("café"));
    }

    #[test]
    fn decodes_surrogate_pair() {
        // U+1F600 GRINNING FACE encoded as a UTF-16 surrogate pair
        let wire = r#"{"status":200,"body":"hi 😀"}"#;
        assert_eq!(parse_http_response(wire).body.as_deref(), Some("hi \u{1F600}"));
    }

    #[test]
    fn lone_high_surrogate_becomes_replacement() {
        let wire = r#"{"status":200,"body":"x\uD83Dy"}"#;
        assert_eq!(parse_http_response(wire).body.as_deref(), Some("x\u{FFFD}y"));
    }

    #[test]
    fn lone_low_surrogate_becomes_replacement() {
        let wire = r#"{"status":200,"body":"x\uDE00y"}"#;
        assert_eq!(parse_http_response(wire).body.as_deref(), Some("x\u{FFFD}y"));
    }

    #[test]
    fn unknown_escape_is_lenient() {
        // \q is not a valid JSON escape; emit the bare char.
        let wire = r#"{"status":200,"body":"a\qb"}"#;
        assert_eq!(parse_http_response(wire).body.as_deref(), Some("aqb"));
    }

    #[test]
    fn error_field_unescapes_and_status_zero() {
        let wire = r#"{"status":0,"body":null,"error":"oops\n"}"#;
        let r = parse_http_response(wire);
        assert_eq!(r.status, 0);
        assert_eq!(r.body, None);
        assert_eq!(r.error.as_deref(), Some("oops\n"));
    }
}

#[cfg(all(test, feature = "authorize"))]
mod authorize_tests {
    #[test]
    fn builds_request_json() {
        let j = crate::authorize_impl::build_authorize_json(
            "https://ha/authorize?x=1", "https://ha/cb", 300000,
        );
        assert_eq!(
            j,
            r#"{"auth_url":"https://ha/authorize?x=1","redirect_uri":"https://ha/cb","timeout_ms":300000}"#
        );
    }
}

#[cfg(all(test, feature = "crypto"))]
mod crypto_tests {
    #[cfg(not(feature = "std"))]
    use alloc::{format, string::String};
    use crate::crypto::{sha256, base64url_nopad};

    #[test]
    fn sha256_of_abc_is_known_vector() {
        // FIPS 180-2 / NIST test vector for "abc".
        let d = sha256(b"abc");
        let hex: String = d.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn base64url_rfc4648_vectors() {
        assert_eq!(base64url_nopad(b""), "");
        assert_eq!(base64url_nopad(b"f"), "Zg");
        assert_eq!(base64url_nopad(b"fo"), "Zm8");
        assert_eq!(base64url_nopad(b"foo"), "Zm9v");
        assert_eq!(base64url_nopad(b"foob"), "Zm9vYg");
        assert_eq!(base64url_nopad(b"fooba"), "Zm9vYmE");
        assert_eq!(base64url_nopad(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn pkce_s256_challenge_matches_rfc7636_appendix_b() {
        // RFC 7636 Appendix B verifier → challenge.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = base64url_nopad(&sha256(verifier.as_bytes()));
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}

#[cfg(all(test, feature = "settings"))]
mod settings_action_tests {
    #[test]
    fn parses_action_input() {
        let inp = crate::settings::parse_action_input(
            r#"{"action":"sign_in","values":{"base_url":"https://ha"}}"#,
        ).unwrap();
        assert_eq!(inp.action, "sign_in");
        assert_eq!(inp.value("base_url"), Some("https://ha"));
        assert_eq!(inp.value("missing"), None);
    }
}

#[cfg(all(test, feature = "settings"))]
mod settings_refresh_tests {
    use crate::settings::SettingsResult;
    #[test]
    fn validated_with_refresh_emits_refresh_true() {
        let json = SettingsResult::validated("Signed in").with_refresh().to_json();
        assert!(json.contains("\"refresh\":true"));
        assert!(json.contains("\"ok\":true"));
    }
    #[test]
    fn plain_validated_omits_refresh() {
        let json = SettingsResult::validated("ok").to_json();
        assert!(!json.contains("refresh"));
    }
}

#[cfg(all(test, feature = "presentation"))]
mod parse_reply_tests {
    use super::{parse_reply};

    #[test]
    fn parse_reply_extracts_context_and_text() {
        let input = r#"{"_ari_reply":{"context":"Q1","text":"spotify"}}"#;
        let r = parse_reply(input).expect("should parse");
        assert_eq!(r.context, "Q1");
        assert_eq!(r.text, "spotify");
    }

    #[test]
    fn parse_reply_returns_none_for_ordinary_input() {
        assert!(parse_reply("play hotel california").is_none());
        assert!(parse_reply(r#"{"query":"x"}"#).is_none());
    }
}

#[cfg(all(test, feature = "media"))]
mod media_tests {
    #[test]
    fn parses_installed_ids_json() {
        let ids = super::media_impl::parse_ids_json("[\"spotify\",\"youtube_music\"]");
        assert_eq!(ids, vec!["spotify".to_string(), "youtube_music".to_string()]);
    }
    #[test]
    fn parses_empty_array() {
        assert!(super::media_impl::parse_ids_json("[]").is_empty());
    }
    #[test]
    fn parses_service_details() {
        use super::media_impl::{parse_details_json, MediaService};
        let services = parse_details_json(r#"[{"id":"spotify","web":false},{"id":"tidal","web":true}]"#);
        assert_eq!(
            services,
            vec![
                MediaService { id: "spotify".into(), web: false },
                MediaService { id: "tidal".into(), web: true },
            ]
        );
        assert!(parse_details_json("not json").is_empty());
    }
}

#[cfg(all(test, feature = "location"))]
mod location_tests {
    use crate::location_impl::{parse_location_json, LocationStatus};

    #[test]
    fn parses_ok_fix() {
        let json = r#"{"status":"ok","lat":35.8989,"lon":14.5146,"accuracy_m":65.0,"timestamp_ms":1718500000000}"#;
        let r = parse_location_json(json);
        assert_eq!(r.status, LocationStatus::Ok);
        assert_eq!(r.lat, 35.8989);
        assert_eq!(r.lon, 14.5146);
        assert_eq!(r.accuracy_m, 65.0);
        assert_eq!(r.timestamp_ms, 1718500000000);
    }

    #[test]
    fn unknown_or_missing_status_is_unavailable() {
        let r = parse_location_json("not json");
        assert_eq!(r.status, LocationStatus::Unavailable);
        let r2 = parse_location_json(r#"{"status":"weird"}"#);
        assert_eq!(r2.status, LocationStatus::Unavailable);
    }

    #[test]
    fn permission_denied_round_trips() {
        let r = parse_location_json(r#"{"status":"permission_denied","lat":0.0,"lon":0.0,"accuracy_m":0.0,"timestamp_ms":0}"#);
        assert_eq!(r.status, LocationStatus::PermissionDenied);
    }

    #[test]
    fn non_ok_status_zeroes_coords() {
        // A misbehaving host could send coords alongside a non-ok status;
        // the wrapper must not surface them.
        let r = parse_location_json(
            r#"{"status":"timeout","lat":35.0,"lon":14.0,"accuracy_m":50.0,"timestamp_ms":123}"#,
        );
        assert_eq!(r.status, LocationStatus::Timeout);
        assert_eq!(r.lat, 0.0);
        assert_eq!(r.lon, 0.0);
        assert_eq!(r.accuracy_m, 0.0);
        assert_eq!(r.timestamp_ms, 0);
    }
}
