//! The **console API** surface — the only surface a browser touches.
//!
//! Composes each context's `interface` layer onto HTTP. Session authentication
//! (ADR-0004 D3, cookie-borne), the scope check (ADR-0005 D3) and the live spine
//! (ADR-0008) all terminate here. It serves the compiled dxjs console as an asset
//! of the binary (ADR-0009 D2), so there is no CORS to configure.
//!
//! A surface composes module interfaces; a module's `interface` layer adapts that
//! module to a transport. Two jobs, two words — ADR-0020 D3.

pub mod console;
pub mod security;

use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

/// The console surface.
///
/// Every route — including the fallback — passes through [`harden`], so there is
/// no response from this surface without the ADR-0009 D1 policy on it. The asset
/// set is closed (see [`console`]): an unknown path is a 404, never an implicit
/// `index.html`. A single-page fallback would turn every typo in a future API
/// path into a silently successful HTML response, and ADR-0001 D2 forbids
/// failing silently.
pub fn router() -> Router {
    let mut router = Router::new()
        .route("/", get(index))
        .route("/healthz", get(healthz));
    for path in console::paths() {
        router = router.route(
            &format!("/{path}"),
            get(move |headers: HeaderMap| asset(path, headers)),
        );
    }
    router
        .fallback(not_found)
        .layer(axum::middleware::from_fn(harden))
}

async fn index(headers: HeaderMap) -> Response {
    console::serve("index.html", &headers)
}

async fn asset(path: &'static str, headers: HeaderMap) -> Response {
    console::serve(path, &headers)
}

/// Liveness only: it answers whether this process is up, and deliberately says
/// nothing about the database or any environment. Readiness that depends on a
/// reachable engine would take the console down exactly when an operator needs
/// it to tell them the engine is unreachable (ADR-0003 D4).
async fn healthz() -> Response {
    if console::is_present() {
        (StatusCode::OK, "ok").into_response()
    } else {
        // Up, but useless to a browser. An operator should see that in the probe,
        // not discover it from a white screen.
        (StatusCode::OK, "ok (no console bundle)").into_response()
    }
}

async fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "not found").into_response()
}

/// Apply the security headers to every response of this surface.
async fn harden(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let out = response.headers_mut();
    for (name, value) in security::headers() {
        out.insert(name, value);
    }
    response
}
