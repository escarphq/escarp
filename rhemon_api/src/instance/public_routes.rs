// SPDX-License-Identifier: AGPL-3.0-only

use axum::http::Method;

type Route = (Method, &'static str);

const OPEN_ROUTES: [Route; 12] = [
    (Method::GET, "/health/live"),
    (Method::GET, "/health/ready"),
    (Method::GET, "/api/v1/instance"),
    (Method::POST, "/api/v1/invitations/check"),
    (Method::POST, "/api/v1/auth/register"),
    (Method::POST, "/api/v1/auth/login"),
    (Method::POST, "/api/v1/auth/email-verification/confirm"),
    (Method::POST, "/api/v1/auth/email-verification/resend"),
    (Method::POST, "/api/v1/auth/password-reset/request"),
    (Method::POST, "/api/v1/auth/password-reset/confirm"),
    (Method::GET, "/api/v1/reports/contact"),
    (Method::POST, "/api/v1/reports"),
];

const ROUTES_WITH_OWN_SESSION_CHECK: [Route; 11] = [
    (Method::GET, "/api/v1/account"),
    (Method::POST, "/api/v1/account/password"),
    (Method::GET, "/api/v1/account/export"),
    (Method::GET, "/api/v1/account/permissions"),
    (Method::GET, "/api/v1/account/restriction"),
    (Method::GET, "/api/v1/auth/session"),
    (Method::POST, "/api/v1/auth/logout"),
    (Method::GET, "/api/v1/auth/sessions"),
    (Method::DELETE, "/api/v1/auth/sessions"),
    (Method::DELETE, "/api/v1/auth/sessions/others"),
    (Method::DELETE, "/api/v1/auth/sessions/{id}"),
];

pub(super) fn requires_admission(method: &Method, matched_path: &str) -> bool {
    let method = if method == Method::HEAD {
        &Method::GET
    } else {
        method
    };
    !OPEN_ROUTES
        .iter()
        .chain(&ROUTES_WITH_OWN_SESSION_CHECK)
        .any(|(listed_method, listed_path)| listed_method == method && *listed_path == matched_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_routes_are_exempt_for_their_method_only() {
        assert!(!requires_admission(&Method::GET, "/health/ready"));
        assert!(!requires_admission(&Method::POST, "/api/v1/reports"));
        assert!(!requires_admission(
            &Method::DELETE,
            "/api/v1/auth/sessions/{id}"
        ));

        assert!(requires_admission(&Method::GET, "/api/v1/reports"));
        assert!(requires_admission(
            &Method::OPTIONS,
            "/api/v1/reports/contact"
        ));
        assert!(requires_admission(
            &Method::PATCH,
            "/api/v1/auth/sessions/{id}"
        ));
    }

    #[test]
    fn head_requests_follow_the_rule_for_get() {
        assert!(!requires_admission(&Method::HEAD, "/api/v1/instance"));
        assert!(requires_admission(&Method::HEAD, "/api/v1/auth/login"));
        assert!(requires_admission(&Method::HEAD, "/api/v1/articles"));
    }

    #[test]
    fn unlisted_paths_require_an_admission() {
        for path in [
            "/api/v1/articles",
            "/api/v1/instance/settings",
            "/api/v1/account/profile",
            "/api/v1/something-new",
        ] {
            assert!(requires_admission(&Method::GET, path), "{path}");
        }
    }
}
