//! Cookies that only this server can read and set.
//!
//! With the `__Host-` prefix, browsers refuse a cookie that is not `Secure` or that comes from
//! another address, such as a subdomain.

use worker::{Request, Result};

pub const SESSION: &str = "__Host-session";
pub const SIGN_IN: &str = "__Host-sign-in";

/// `Lax` still sends the cookie when Discord leads the player back, but not when another website
/// makes a request of its own.
const RULES: &str = "Path=/; Secure; HttpOnly; SameSite=Lax";

pub fn get(request: &Request, name: &str) -> Result<Option<String>> {
    let header = request.headers().get("Cookie")?.unwrap_or_default();
    Ok(find(&header, name).map(str::to_owned))
}

fn find<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header
        .split(';')
        .filter_map(|cookie| cookie.trim().split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

/// The value of a `Set-Cookie` header.
pub fn set(name: &str, value: &str, seconds: i64) -> String {
    format!("{name}={value}; Max-Age={seconds}; {RULES}")
}

pub fn clear(name: &str) -> String {
    set(name, "", 0)
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn finds_a_cookie_by_its_whole_name() {
        let header = "a=1; __Host-session=x=y; session=2";
        assert_eq!(find(header, "__Host-session"), Some("x=y"));
        assert_eq!(find(header, "session"), Some("2"));
        assert_eq!(find(header, "Host-session"), None);
        assert_eq!(find("", "a"), None);
    }
}
