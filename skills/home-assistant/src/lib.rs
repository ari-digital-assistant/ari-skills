#![cfg_attr(target_arch = "wasm32", no_std)]

extern crate alloc;

mod logic;

#[cfg(target_arch = "wasm32")]
use ari_skill_sdk as ari;

/// Ceremonial — the manifest's `matching.patterns` score this skill
/// (`custom_score: false`), so the host never calls this export.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn score(_ptr: i32, _len: i32) -> f32 {
    0.85
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn execute(ptr: i32, len: i32) -> i64 {
    let input = unsafe { ari::input(ptr, len) };
    let envelope = dispatch_wasm(input);
    ari::respond_action(&envelope)
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn settings_query(ptr: i32, len: i32) -> i64 {
    let input = unsafe { ari::input(ptr, len) };
    let result = handle_settings_query(input);
    ari::respond_action(&result)
}

#[cfg(target_arch = "wasm32")]
fn handle_settings_query(input: &str) -> String {
    use ari::settings::{parse_query_input, SelectOpt, SettingsResult};
    use alloc::vec::Vec;

    migrate_refresh_token();
    let q = match parse_query_input(input) {
        Some(q) => q,
        None => return SettingsResult::error("bad query input").to_json(),
    };
    let base_url = match q.value("base_url").filter(|s| !s.trim().is_empty()) {
        Some(s) => s,
        None => {
            return SettingsResult::error(&t_or(
                "not_configured",
                &[],
                "Home Assistant isn't set up yet.",
            ))
            .to_json()
        }
    };
    let oauth = matches!(ari::storage_get("auth_mode"), Some("oauth"));
    // The form's `token` value is only relevant in manual mode. In oauth
    // mode the manual token field is empty by design — auth is proven by
    // the stored refresh token, validated by the early-return below.
    // The agent list depends on the address alone, so that it can load after
    // a sign-in, and its query brings no token: use the saved one.
    let manual_token = q
        .value("token")
        .or_else(|| ari::setting_get("token"))
        .filter(|s| !s.trim().is_empty());
    if !oauth && manual_token.is_none() {
        return SettingsResult::error(&t_or(
            "not_configured",
            &[],
            "Home Assistant isn't set up yet.",
        ))
        .to_json();
    }

    // Validate field in oauth mode: the stored `token` is a refresh token, not
    // a Bearer — don't round-trip it (it would 401). Sign-in already proved the
    // connection. The agent_id fetch still needs a live round-trip below.
    if q.field != "agent_id" && oauth {
        return SettingsResult::validated(&t_or(
            "connected",
            &[],
            "Connected to Home Assistant.",
        ))
        .to_json();
    }

    let origin = match origin_for(base_url, q.value("protocol"), true) {
        Ok(origin) => origin,
        Err(failure) => return SettingsResult::error(&failure.in_full()).to_json(),
    };
    let base_url = origin.as_str();

    // Bearer for the round-trip. Token mode: validate/use the form's token value
    // as-is. OAuth mode (only reached here for agent_id): resolve a real access
    // token — the stored `token` is a refresh token, not a Bearer.
    let bearer: alloc::string::String = if oauth {
        match resolve_bearer(base_url) {
            Bearer::Token(t) => t,
            Bearer::Reauth => {
                return SettingsResult::error(&t_or("needs_reauth", &[],
                    "I've lost my connection to Home Assistant — please sign in again in settings.")).to_json();
            }
        }
    } else {
        manual_token.expect("manual_token checked non-None above").to_string()
    };
    let req = logic::build_agents_template_request(base_url, &bearer);
    let (auth_k, auth_v) = req.auth_header();
    let resp = ari::http_request(
        req.method,
        &req.url,
        &[(&auth_k, &auth_v), ("Content-Type", "application/json")],
        Some(&req.body),
    );
    if let Some(failure) = failure_of(&resp, base_url) {
        return SettingsResult::error(&failure.in_full()).to_json();
    }
    match q.field.as_str() {
        "agent_id" => {
            let agents = resp
                .body
                .as_deref()
                .map(logic::parse_conversation_agents)
                .unwrap_or_default();
            let opts: Vec<SelectOpt> = agents
                .into_iter()
                .map(|(value, label)| SelectOpt { value, label })
                .collect();
            SettingsResult::options(opts).to_json()
        }
        _ => {
            // token/manual mode succeeded — record it so the next validate and
            // runtime calls treat the stored `token` as a Bearer.
            ari::storage_set("auth_mode", "token");
            SettingsResult::validated(&t_or(
                "connected",
                &[],
                "Connected to Home Assistant.",
            ))
            .to_json()
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn settings_action(ptr: i32, len: i32) -> i64 {
    let input = unsafe { ari::input(ptr, len) };
    let result = handle_settings_action(input);
    ari::respond_action(&result)
}

#[cfg(target_arch = "wasm32")]
fn handle_settings_action(input: &str) -> String {
    use ari::settings::{parse_action_input, SettingsResult};

    migrate_refresh_token();
    let a = match parse_action_input(input) {
        Some(a) => a,
        None => return SettingsResult::error("bad action input").to_json(),
    };
    if a.action != "sign_in" {
        return SettingsResult::error("unknown action").to_json();
    }
    let base_url = match a.value("base_url").filter(|s| !s.trim().is_empty()) {
        Some(s) => s.to_string(),
        None => return SettingsResult::error(&t_or("not_configured", &[], "Home Assistant isn't set up yet.")).to_json(),
    };
    let base_url = match origin_for(&base_url, a.value("protocol"), true) {
        Ok(origin) => origin,
        Err(failure) => return SettingsResult::error(&failure.in_full()).to_json(),
    };
    let private = logic::is_private_base_url(&base_url);

    let verifier = oauth_verifier();
    let challenge = logic::pkce_challenge(&verifier);
    let state = oauth_state();
    let redirect_uri = ari::oauth_redirect_uri();
    let auth_url = match logic::build_authorize_url(
        &base_url, logic::OAUTH_CLIENT_ID, &redirect_uri, &state, &challenge,
    ) {
        Some(u) => u,
        None => {
            return SettingsResult::error(&t_or(
                "invalid_url",
                &[],
                "That doesn't look like a Home Assistant address. Check the server URL in settings.",
            ))
            .to_json()
        }
    };

    let res = ari::authorize(&auth_url, &redirect_uri, logic::OAUTH_TIMEOUT_MS);
    if !res.ok {
        let (key, fallback) = match res.error.as_deref() {
            Some("no_browser") => ("sign_in_no_browser", "I couldn't open a browser to sign in."),
            _ => ("sign_in_incomplete", "Sign-in didn't complete. Please try again."),
        };
        return SettingsResult::error(&t_or(key, &[], fallback)).to_json();
    }
    if res.get("state") != Some(state.as_str()) || res.get("error").is_some() {
        return SettingsResult::error(&t_or("sign_in_unverified", &[], "Sign-in couldn't be verified.")).to_json();
    }
    let code = match res.get("code") {
        Some(c) if !c.is_empty() => c.to_string(),
        _ => return SettingsResult::error(&t_or("sign_in_unverified", &[], "Sign-in couldn't be verified.")).to_json(),
    };

    let body = logic::build_exchange_body(&code, logic::OAUTH_CLIENT_ID, &verifier, &redirect_uri);
    let resp = ari::http_request(
        "POST",
        &logic::token_endpoint(&base_url),
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(&body),
    );
    if resp.status < 200 || resp.status >= 300 {
        let key = if private { "sign_in_no_internet" } else { "sign_in_unverified" };
        return SettingsResult::error(&t_or(key, &[], "Sign-in couldn't be verified.")).to_json();
    }
    let tokens = match resp.body.as_deref().and_then(logic::parse_token_response) {
        Some(t) => t,
        None => return SettingsResult::error(&t_or("sign_in_unverified", &[], "Sign-in couldn't be verified.")).to_json(),
    };
    let refresh = match tokens.refresh_token {
        Some(r) => r,
        None => return SettingsResult::error(&t_or("sign_in_unverified", &[], "Sign-in couldn't be verified.")).to_json(),
    };

    ari::storage_set("refresh_token", &refresh);
    ari::storage_set("auth_mode", "oauth");
    // The visible `token` setting is manual-entry-only. Clear any stale
    // manual token so the OAuth path doesn't leave a value in the
    // "Use token authentication instead" field the user never typed.
    ari::setting_set("token", "");
    ari::storage_set("access_token", &tokens.access_token);
    ari::storage_set("access_expires_at", &alloc::format!("{}", ari::now_ms() + (tokens.expires_in as i64) * 1000));
    ari::storage_set("needs_reauth", "0");

    SettingsResult::validated(&t_or("signed_in", &[], "Signed in to Home Assistant."))
        .with_refresh()
        .to_json()
}

/// CSPRNG base64url string for the PKCE verifier (32 bytes -> 43 chars).
#[cfg(target_arch = "wasm32")]
fn oauth_verifier() -> String {
    let mut bytes = [0u8; 32];
    for chunk in bytes.chunks_mut(8) {
        let r = ari::rand_u64().to_le_bytes();
        chunk.copy_from_slice(&r[..chunk.len()]);
    }
    ari::crypto::base64url_nopad(&bytes)
}

/// Random URL-safe state value (128-bit entropy).
#[cfg(target_arch = "wasm32")]
fn oauth_state() -> String {
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&ari::rand_u64().to_le_bytes());
    bytes[8..].copy_from_slice(&ari::rand_u64().to_le_bytes());
    ari::crypto::base64url_nopad(&bytes)
}

#[cfg(target_arch = "wasm32")]
use alloc::string::{String, ToString};

#[cfg(target_arch = "wasm32")]
fn t_or(key: &str, args: &[(&str, &str)], fallback: &str) -> String {
    ari::t(key, args).unwrap_or(fallback).to_string()
}

/// Why Home Assistant couldn't be asked, and what was tried when the address
/// may be at fault.
#[cfg(target_arch = "wasm32")]
struct Failure {
    message: String,
    tried: Option<String>,
}

#[cfg(target_arch = "wasm32")]
impl Failure {
    fn refused() -> Self {
        Self { message: t_or("http_refused", &[], "Ari only uses http on your home network."), tried: None }
    }

    fn unreachable(origins: &[String]) -> Self {
        let private = origins.iter().any(|o| logic::is_private_base_url(o));
        let kind = if private { logic::ErrorKind::UnreachableLan } else { logic::ErrorKind::Unreachable };
        let tried = match origins {
            [first, second] => t_or("tried_both", &[("first", first), ("second", second)], "Tried both http and https."),
            _ => t_or("tried", &[("address", &origins.join(", "))], "Check the address in settings."),
        };
        Self { message: render_error(kind), tried: Some(tried) }
    }

    /// For the settings page, which has no card to put the address on.
    fn in_full(&self) -> String {
        match &self.tried {
            Some(tried) => alloc::format!("{} {tried}", self.message),
            None => self.message.clone(),
        }
    }

    fn envelope(&self) -> String {
        match &self.tried {
            Some(tried) => logic::unreachable_envelope(&self.message, tried),
            None => logic::unavailable_envelope(&self.message),
        }
    }
}

/// Whether Ari wouldn't send the request at all. Up to 1.0.1 it doesn't know
/// that a name without a dot, as in `http://homeassistant:8123`, is on the
/// home network.
#[cfg(target_arch = "wasm32")]
fn was_refused(resp: &ari::HttpResponse) -> bool {
    resp.error.as_deref().is_some_and(|e| e.starts_with("scheme/host not allowed"))
}

/// What a response says went wrong, if anything did.
#[cfg(target_arch = "wasm32")]
fn failure_of(resp: &ari::HttpResponse, origin: &str) -> Option<Failure> {
    if was_refused(resp) {
        return Some(Failure::refused());
    }
    match logic::http_error_kind(resp.status, logic::is_private_base_url(origin))? {
        logic::ErrorKind::Unauthorized => {
            Some(Failure { message: render_error(logic::ErrorKind::Unauthorized), tried: None })
        }
        _ => Some(Failure::unreachable(&[origin.to_string()])),
    }
}

/// Where Home Assistant is, for what the user typed and their `protocol`
/// setting. With two addresses to choose between, the one that answers is
/// remembered, so a command away from home waits for one and not both.
/// `check` asks again: the settings page does, as a server may have gained
/// https since.
#[cfg(target_arch = "wasm32")]
fn origin_for(base_url: &str, protocol: Option<&str>, check: bool) -> Result<String, Failure> {
    let protocol = protocol.or_else(|| ari::setting_get("protocol")).unwrap_or("auto");
    let origins = logic::origins(base_url, protocol);
    if let [origin] = origins.as_slice() {
        if logic::is_http_refused(origin) {
            return Err(Failure::refused());
        }
        return Ok(origin.clone());
    }
    if !check {
        if let Some(known) = ari::storage_get("origin").filter(|k| origins.iter().any(|o| o == k)) {
            return Ok(known.to_string());
        }
    }
    let mut refused = false;
    for origin in &origins {
        // A page that needs no sign-in: an unauthenticated API call counts as a
        // failed login, and enough of those can ban the phone's address.
        let resp = ari::http_request("GET", &alloc::format!("{origin}/manifest.json"), &[], None);
        if resp.status == 200 {
            ari::storage_set("origin", origin);
            return Ok(origin.clone());
        }
        refused |= was_refused(&resp);
    }
    Err(if refused { Failure::refused() } else { Failure::unreachable(&origins) })
}

#[cfg(target_arch = "wasm32")]
enum Bearer {
    Token(String),
    Reauth,
}

#[cfg(target_arch = "wasm32")]
fn resolve_bearer(base_url: &str) -> Bearer {
    let auth_mode = ari::storage_get("auth_mode");
    let cached_access = ari::storage_get("access_token");
    let cached_exp = ari::storage_get("access_expires_at").and_then(|s| s.parse::<i64>().ok());
    let manual_token = ari::setting_get("token");
    let refresh_token = ari::storage_get("refresh_token");
    match logic::plan_bearer(auth_mode, cached_access, cached_exp, ari::now_ms(), manual_token, refresh_token) {
        logic::BearerPlan::UseDirect(t) | logic::BearerPlan::UseCached(t) => Bearer::Token(t),
        logic::BearerPlan::NeedsReauth => Bearer::Reauth,
        logic::BearerPlan::Refresh(refresh) => match refresh_access_token(base_url, &refresh) {
            Some(access) => Bearer::Token(access),
            None => Bearer::Reauth,
        },
    }
}

/// POST the refresh grant; cache + return the new access token, or None on failure
/// (also flags needs_reauth + clears the cache).
#[cfg(target_arch = "wasm32")]
fn refresh_access_token(base_url: &str, refresh_token: &str) -> Option<String> {
    let body = logic::build_refresh_body(refresh_token, logic::OAUTH_CLIENT_ID);
    let resp = ari::http_request(
        "POST",
        &logic::token_endpoint(base_url),
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(&body),
    );
    if resp.status < 200 || resp.status >= 300 {
        ari::storage_set("access_token", "");
        ari::storage_set("needs_reauth", "1");
        return None;
    }
    let tokens = match resp.body.as_deref().and_then(logic::parse_token_response) {
        Some(t) => t,
        None => {
            ari::storage_set("access_token", "");
            ari::storage_set("needs_reauth", "1");
            return None;
        }
    };
    ari::storage_set("access_token", &tokens.access_token);
    ari::storage_set(
        "access_expires_at",
        &alloc::format!("{}", ari::now_ms() + (tokens.expires_in as i64) * 1000),
    );
    // HA doesn't rotate refresh tokens by default, but persist a new one if sent
    // (the prior refresh token may be invalidated after rotation).
    if let Some(new_refresh) = &tokens.refresh_token {
        ari::storage_set("refresh_token", new_refresh);
    }
    Some(tokens.access_token)
}

#[cfg(target_arch = "wasm32")]
fn is_oauth_mode() -> bool {
    matches!(ari::storage_get("auth_mode"), Some("oauth"))
}

/// Send an HA request; in oauth mode, a 401/403 triggers ONE forced token
/// refresh and a single retry with the fresh access token.
#[cfg(target_arch = "wasm32")]
fn send_with_retry(base_url: &str, req: &logic::HaRequest) -> ari::HttpResponse {
    let (auth_k, auth_v) = req.auth_header();
    let resp = ari::http_request(
        req.method,
        &req.url,
        &[(&auth_k, &auth_v), ("Content-Type", "application/json")],
        Some(&req.body),
    );
    let unauthorized = resp.status == 401 || resp.status == 403;
    if !unauthorized || !is_oauth_mode() {
        return resp;
    }
    let refresh = match ari::storage_get("refresh_token") {
        Some(r) if !r.trim().is_empty() => r,
        _ => return resp,
    };
    let access = match refresh_access_token(base_url, refresh) {
        Some(a) => a,
        None => return resp,
    };
    let auth_v2 = alloc::format!("Bearer {}", access);
    ari::http_request(
        req.method,
        &req.url,
        &[("Authorization", &auth_v2), ("Content-Type", "application/json")],
        Some(&req.body),
    )
}

#[cfg(target_arch = "wasm32")]
fn migrate_refresh_token() {
    // Migration (one-time): pre-0.3.0 builds stored the OAuth refresh token
    // in the visible `token` setting. Move it into internal storage so the
    // user isn't forced to re-authenticate after upgrading, and clear the
    // setting so the manual-token field stops showing a value they never typed.
    if matches!(ari::storage_get("auth_mode"), Some("oauth"))
        && ari::storage_get("refresh_token").map(|s| s.trim().is_empty()).unwrap_or(true)
    {
        if let Some(legacy) = ari::setting_get("token").filter(|s| !s.trim().is_empty()) {
            ari::storage_set("refresh_token", legacy);
            ari::setting_set("token", "");
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn dispatch_wasm(input: &str) -> String {
    // "where is <name>" may be any place or thing, so the person lookup only
    // answers for someone Home Assistant knows. When it can't ask, it passes
    // the question on rather than saying why.
    let intent = logic::classify(input);
    let lookup = matches!(intent, logic::Intent::PersonLocation { .. });
    // 1. Settings.
    let base_url = match ari::setting_get("base_url") {
        Some(s) if !s.trim().is_empty() => s.to_string(),
        _ if lookup => return logic::decline_envelope(),
        _ => return logic::unavailable_envelope(&t_or("not_configured", &[], "Home Assistant isn't set up yet.")),
    };
    let base_url = match origin_for(&base_url, None, false) {
        Ok(origin) => origin,
        Err(_) if lookup => return logic::decline_envelope(),
        Err(failure) => return failure.envelope(),
    };
    migrate_refresh_token();
    let token = match resolve_bearer(&base_url) {
        Bearer::Token(t) => t,
        Bearer::Reauth if lookup => return logic::decline_envelope(),
        Bearer::Reauth => {
            return logic::unavailable_envelope(&t_or(
                "needs_reauth",
                &[],
                "I've lost my connection to Home Assistant — please sign in again in settings.",
            ))
        }
    };
    let language = ari::get_locale().to_string();
    // Optional: a specific HA conversation agent entity (e.g.
    // `conversation.openai_conversation`). Blank → HA's built-in default agent.
    let agent_id = ari::setting_get("agent_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    match intent {
        logic::Intent::PersonLocation { name } => person_flow(&base_url, &token, &name),
        logic::Intent::Forward => forward_flow(&base_url, &token, input, &language, agent_id),
    }
}

#[cfg(target_arch = "wasm32")]
fn forward_flow(base_url: &str, token: &str, input: &str, language: &str, agent_id: Option<&str>) -> String {
    let req = logic::build_conversation_request(base_url, token, input, language, agent_id);
    let resp = send_with_retry(base_url, &req);
    if let Some(failure) = failure_of(&resp, base_url) {
        return failure.envelope();
    }
    match resp.body.as_deref().and_then(logic::parse_conversation_response) {
        Some(result) => {
            let title = t_or("card.done", &[], "Done");
            logic::build_conversation_envelope(&result, &title)
        }
        None => logic::unavailable_envelope(&t_or("no_match", &[], "I couldn't find that in Home Assistant.")),
    }
}

#[cfg(target_arch = "wasm32")]
fn person_flow(base_url: &str, token: &str, name: &str) -> String {
    let req = logic::build_person_template_request(base_url, token);
    let resp = send_with_retry(base_url, &req);
    if resp.status < 200 || resp.status >= 300 {
        return logic::decline_envelope();
    }
    let people = resp.body.as_deref().map(logic::parse_people).unwrap_or_default();
    match logic::match_person(&people, name) {
        Some(p) => logic::build_person_envelope(
            p,
            &t_or("person_at", &[], "{name} is at {place}."),
            &t_or("person_home", &[], "{name} is home."),
            &t_or("person_away", &[], "{name} is away."),
            &p.name,
            &t_or("card.person.home", &[], "Home"),
            &t_or("card.person.away", &[], "Away"),
        ),
        None => logic::decline_envelope(),
    }
}

#[cfg(target_arch = "wasm32")]
fn render_error(kind: logic::ErrorKind) -> String {
    match kind {
        logic::ErrorKind::Unreachable => t_or("unreachable", &[], "I couldn't reach Home Assistant."),
        logic::ErrorKind::UnreachableLan => t_or("unreachable_lan_hint", &[], "I couldn't reach Home Assistant — are you on your home network?"),
        logic::ErrorKind::Unauthorized => t_or("unauthorized", &[], "Home Assistant rejected the access token."),
    }
}
