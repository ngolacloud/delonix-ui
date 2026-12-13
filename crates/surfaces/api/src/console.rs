//! The compiled console, embedded in the binary (ADR-0009 D2).
//!
//! One bundle, built from a pinned dxjs revision, versioned with the server that
//! serves it. There is no second origin, so there is no CORS to configure and no
//! moment at which a new backend is talking to an old console.

use axum::http::header::{HeaderValue, CONTENT_TYPE, ETAG, IF_NONE_MATCH};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use include_dir::{include_dir, Dir};

/// Populated by `web/build.mjs`. The directory is committed with a `.gitkeep`
/// and its contents are ignored, so a clean checkout compiles without node ever
/// having run — and then serves [`EMPTY_BUNDLE`] instead of a blank page.
static ASSETS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/assets");

/// What the operator sees when the binary was built without a console. Saying it
/// out loud beats a white screen and a console error nobody is watching.
const EMPTY_BUNDLE: &str = "delonix-ui: this binary was built without a console bundle. \
Run `npm --prefix web run build` and rebuild, or use an image from the release pipeline.";

/// An asset the server will serve, with the content type it is served as.
///
/// The set is closed on purpose. Guessing a content type from an extension at
/// request time is how `text/html` ends up being served for an uploaded file;
/// here, a file nobody declared is simply not served.
struct Asset {
    path: &'static str,
    content_type: &'static str,
}

const ASSET_TABLE: &[Asset] = &[
    Asset {
        path: "index.html",
        content_type: "text/html; charset=utf-8",
    },
    Asset {
        path: "console.js",
        content_type: "text/javascript; charset=utf-8",
    },
    Asset {
        path: "console.css",
        content_type: "text/css; charset=utf-8",
    },
    Asset {
        path: "ui.css",
        content_type: "text/css; charset=utf-8",
    },
];

/// Whether a console was compiled into this binary at all.
pub fn is_present() -> bool {
    ASSET_TABLE
        .iter()
        .all(|a| ASSETS.get_file(a.path).is_some())
}

/// The paths the console is served at, for the router and for the tests.
pub fn paths() -> impl Iterator<Item = &'static str> {
    ASSET_TABLE.iter().map(|a| a.path)
}

/// Serve one declared asset, honouring `If-None-Match`.
pub fn serve(path: &str, request_headers: &HeaderMap) -> Response {
    let Some(asset) = ASSET_TABLE.iter().find(|a| a.path == path) else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let Some(file) = ASSETS.get_file(asset.path) else {
        // Built without a bundle. 503, not 404: the route exists, the artefact
        // does not, and the difference is what an operator needs to hear.
        return (StatusCode::SERVICE_UNAVAILABLE, EMPTY_BUNDLE).into_response();
    };

    let bytes = file.contents();
    let etag = etag(bytes);
    let fresh = request_headers
        .get(IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|candidate| candidate.trim() == etag));

    let mut response = if fresh {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        (StatusCode::OK, bytes).into_response()
    };
    let out = response.headers_mut();
    if !fresh {
        out.insert(CONTENT_TYPE, HeaderValue::from_static(asset.content_type));
    }
    // `no-cache` means revalidate, not "do not store": the ETag then answers
    // with 304 and no body. An immutable, far-future cache would need hashed
    // filenames, which is a build decision this slice has not taken.
    out.insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    if let Ok(value) = HeaderValue::from_str(&etag) {
        out.insert(ETAG, value);
    }
    response
}

/// A cache validator, not a security property: this is a non-cryptographic
/// digest (FNV-1a, 64-bit) of the bytes, chosen so that no hashing dependency is
/// pulled in for a job that only has to notice that a file changed.
fn etag(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("\"{hash:016x}-{}\"", bytes.len())
}
