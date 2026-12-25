//! The client-side route table, seen from the server.
//!
//! QA (row 39): an unknown path answered **200** with the SPA shell, which then
//! rendered "Not found" on the client. A soft 404 is a 200 to every crawler and
//! every monitor, and the estate already refuses that shape on `/api/` ("a 200
//! confirms everything exists"). The shell is only an answer when the browser's
//! router will resolve the path; anything else is a real `404`.
//!
//! The truth lives in `frontend/src/lib/router.ts` (`FIXED_ROUTES` and the
//! parameterised branches of `matchRoute`). A vitest
//! (`frontend/src/lib/spa-routes.test.ts`) fails when the two disagree, so this
//! list cannot silently drift from the client's.

/// Paths that are fixed routes in `FIXED_ROUTES` (router.ts).
pub const FIXED: &[&str] = &[
    "/",
    "/register",
    "/sign-in",
    "/password-reset",
    "/account",
    "/settings",
    "/author/media",
    "/pseud",
    "/write",
    "/import",
    "/library",
    "/exports",
    "/jobs",
    "/search",
    "/media",
    "/media/search",
    "/admin/jobs",
    "/admin/economy/flows",
    "/admin/media-health",
    "/admin/mirror",
    "/discover",
    "/concierge",
    "/blind-date",
    "/surprise-me",
    "/draw",
    "/arena",
    "/community",
    "/notifications",
    "/docs",
    "/quiz",
    "/vanguard",
    "/directory",
    "/analytics",
    "/roadmap",
];

/// Exact paths `matchRoute` answers that are not keys of `FIXED_ROUTES`.
pub const EXACT: &[&str] = &["/library/history", "/community/search"];

/// Whether the SPA's router will resolve this path. `path` starts with `/`.
pub fn is_client_route(path: &str) -> bool {
    let p = path.trim_end_matches('/');
    let p = if p.is_empty() { "/" } else { p };
    if FIXED.contains(&p) || EXACT.contains(&p) {
        return true;
    }
    let one = |prefix: &str| {
        p.strip_prefix(prefix)
            .map(|rest| !rest.is_empty() && !rest.contains('/'))
            .unwrap_or(false)
    };
    one("/works/")
        || one("/write/")
        || one("/pseud/")
        || one("/docs/")
        || one("/roadmap/")
        || one("/community/forums/")
        || one("/community/topics/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_routes_and_patterns_answer_yes() {
        for p in ["/", "/discover", "/works/abc-123", "/pseud/jane", "/docs/start", "/community/forums/x"] {
            assert!(is_client_route(p), "{p} is a client route");
        }
    }

    #[test]
    fn an_unknown_path_is_not_a_client_route() {
        for p in ["/qa-404-probe", "/discover/extra", "/works/", "/nope/deep", "/admin"] {
            assert!(!is_client_route(p), "{p} must 404");
        }
    }
}
