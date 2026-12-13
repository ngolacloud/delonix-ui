//! The headers are the product here, so they are asserted literally.
//!
//! A test that only checked "CSP is present" would pass for
//! `default-src *; script-src 'unsafe-inline'`. ADR-0009 D1 fixed one string;
//! this file is where that string is kept honest.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::response::Response;
use delonix_ui_surface_api::{router, security};
use tower::ServiceExt;

async fn get(path: &str) -> Response {
    router()
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

/// Every route, including the fallback, and including the 503 the server gives
/// when it was built without a bundle: there is no path out of this surface that
/// skips the policy.
#[tokio::test]
async fn every_route_carries_every_security_header() {
    for path in [
        "/",
        "/console.js",
        "/console.css",
        "/ui.css",
        "/healthz",
        "/no-such-path",
    ] {
        let response = get(path).await;
        for (name, expected) in security::headers() {
            let actual = response
                .headers()
                .get(&name)
                .unwrap_or_else(|| panic!("{path} is missing {name}"));
            assert_eq!(actual, expected, "{path} has the wrong {name}");
        }
    }
}

/// Written on one line on purpose: this is the literal from ADR-0009 D1, and a
/// continuation would let whitespace hide a difference.
#[rustfmt::skip]
#[tokio::test]
async fn the_policy_is_the_one_the_adr_fixed() {
    assert_eq!(
        security::CONTENT_SECURITY_POLICY,
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
    );
}

/// The three escapes that make a CSP decorative. Spelled out separately from the
/// equality above so that the failure names which one crept in.
#[tokio::test]
async fn the_policy_grants_no_escape() {
    for forbidden in [
        "unsafe-inline",
        "unsafe-eval",
        "unsafe-hashes",
        "*",
        "data: ;",
        "http:",
        "https:",
    ] {
        assert!(
            !security::CONTENT_SECURITY_POLICY.contains(forbidden),
            "the policy contains `{forbidden}`"
        );
    }
    // `img-src 'self' data:` is the one `data:` the policy allows, and only for
    // images. Prove it is still scoped to that directive.
    let directives: Vec<&str> = security::CONTENT_SECURITY_POLICY.split("; ").collect();
    for directive in &directives {
        if directive.contains("data:") {
            assert_eq!(*directive, "img-src 'self' data:");
        }
    }
    assert!(directives.contains(&"default-src 'none'"));
}

#[tokio::test]
async fn an_unknown_path_is_not_the_console() {
    let response = get("/api/v1/typo").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_ne!(
        response
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .map(|v| v.to_str().unwrap_or_default()),
        Some("text/html; charset=utf-8"),
        "an unknown path was answered with the console"
    );
}

/// Only meaningful when a bundle was compiled in; `cargo test` on a checkout
/// where node never ran gets the 503 instead, and that is the honest answer.
#[tokio::test]
async fn the_console_is_html_and_revalidates() {
    let response = get("/").await;
    if response.status() == StatusCode::SERVICE_UNAVAILABLE {
        return;
    }
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[axum::http::header::CONTENT_TYPE],
        "text/html; charset=utf-8"
    );
    assert_eq!(
        response.headers()[axum::http::header::CACHE_CONTROL],
        "no-cache"
    );

    let etag = response.headers()[axum::http::header::ETAG].clone();
    let again = router()
        .oneshot(
            Request::builder()
                .uri("/")
                .header(axum::http::header::IF_NONE_MATCH, etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    for (name, expected) in security::headers() {
        assert_eq!(again.headers()[&name], expected, "304 dropped {name}");
    }
}
