//! The response headers every browser-facing response carries.
//!
//! These are written once, here, and applied to every route of this surface.
//! A header applied per handler is a header that will be forgotten by the
//! fourteenth handler; the console's protection must not depend on nobody ever
//! forgetting (ADR-0001 D2: the frontend is never a security boundary, and
//! neither is a convention).

use axum::http::header::{HeaderName, HeaderValue};

/// ADR-0009 D1 as amended by ADR-0022 D3. `'none'` by default, `'self'` only
/// where the console genuinely needs it: no `unsafe-inline`, no `unsafe-eval`,
/// no CDN.
///
/// `font-src 'self'` is the one directive added after the fact, and it was
/// measured rather than assumed: under this policy without it, a same-origin
/// `@font-face` is refused with *"font-src was not explicitly set, so
/// default-src is used as a fallback"*. Fetching the file as an `ArrayBuffer`
/// and building a `FontFace` from it does work under `connect-src` — and was
/// rejected, because it makes the typeface depend on JavaScript having run and
/// hides a same-origin asset behind a technique whose only purpose is to get
/// past a directive we are entitled to write.
///
/// `script-src 'self'` is what makes the terminal of ADR-0007 safe to render:
/// even if a command echo were ever reflected unescaped, there is no origin
/// from which an injected script could load, and no inline script may run.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; \
script-src 'self'; \
style-src 'self'; \
img-src 'self' data:; \
font-src 'self'; \
connect-src 'self'; \
frame-ancestors 'none'; \
base-uri 'none'; \
form-action 'self'";

/// Two years, subdomains included. The console is served over TLS or not at all;
/// `preload` is deliberately absent, because asking for the preload list is a
/// decision about a domain, not about this binary.
pub const STRICT_TRANSPORT_SECURITY: &str = "max-age=63072000; includeSubDomains";

/// Every security header, in the order a reviewer reads them.
///
/// Returned as a list rather than applied by a closure so that the test can
/// assert the exact set, and so that the k8s ingress and the delonix Pod
/// manifest (ADR-0015 D2) cannot drift from the binary: whatever the proxy
/// does, these are already on the response.
pub fn headers() -> Vec<(HeaderName, HeaderValue)> {
    vec![
        (
            HeaderName::from_static("content-security-policy"),
            HeaderValue::from_static(CONTENT_SECURITY_POLICY),
        ),
        (
            HeaderName::from_static("strict-transport-security"),
            HeaderValue::from_static(STRICT_TRANSPORT_SECURITY),
        ),
        (
            HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ),
        (
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("no-referrer"),
        ),
        (
            HeaderName::from_static("cross-origin-opener-policy"),
            HeaderValue::from_static("same-origin"),
        ),
        (
            HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ),
        (
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ),
        (
            HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=(), microphone=(), geolocation=(), payment=()"),
        ),
    ]
}
