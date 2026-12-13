//! Harness auth: tower-sessions e2e keys → AuthContext (no lepton Backend).

use leptos::prelude::*;
use uf_product::models::auth::{AnonymousUser, AuthSession, AuthenticatedUser};
use uf_product::{provide_auth_context, provide_auth_dialog_controller};

#[cfg(feature = "ssr")]
const E2E_AUTH_KEY: &str = "e2e_auth_kind";

/// Higgs / Valence session user ids (`table:id`).
#[cfg(feature = "ssr")]
pub const E2E_ADMIN_USER: &str = "user:admin";
#[cfg(feature = "ssr")]
pub const E2E_OUTSIDER_USER: &str = "user:outsider";
#[cfg(feature = "ssr")]
pub const E2E_UNVERIFIED_USER: &str = "user:unverified";
#[cfg(feature = "ssr")]
pub const E2E_VIEWER_USER: &str = "user:viewer";
#[cfg(feature = "ssr")]
pub const E2E_OPS_VIEWER_USER: &str = "user:ops_viewer";
#[cfg(feature = "ssr")]
pub const E2E_KENJI_USER: &str = "user:kenji";
#[cfg(feature = "ssr")]
pub const E2E_ADA_USER: &str = "user:ada";
#[cfg(feature = "ssr")]
/// Can run on the fixture subscription, Can view on the fixture topic.
pub const E2E_RUNNER_USER: &str = "user:runner";

/// Session kinds for Playwright seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum E2eAuthKind {
    /// Signed out.
    Anonymous,
    /// PhotonAdmin holder (verified email).
    Admin,
    /// Verified user without PhotonAdmin.
    Outsider,
    /// Authenticated but email unverified (holds PhotonAdmin for server-fn sad paths).
    Unverified,
    /// Verified user with Can view on the fixture topic and subscription only.
    Viewer,
    /// Verified user with Can view on the healthy ops topic and its handler only.
    OpsViewer,
    /// Kenji Watanabe, Platform ops: his team owns the failing and backlog handlers, and he
    /// can view everything else.
    Kenji,
    /// Ada Mensah, Orders: her team owns send-confirmation and warehouse, and she can view
    /// everything else.
    Ada,
    /// Verified user with Can run on the fixture subscription and Can view on its topic.
    Runner,
}

impl E2eAuthKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anonymous => "anonymous",
            Self::Admin => "admin",
            Self::Outsider => "outsider",
            Self::Unverified => "unverified",
            Self::Viewer => "viewer",
            Self::OpsViewer => "ops_viewer",
            Self::Kenji => "kenji",
            Self::Ada => "ada",
            Self::Runner => "runner",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "admin" | "authenticated_verified" => Self::Admin,
            "outsider" => Self::Outsider,
            "unverified" | "authenticated_unverified" => Self::Unverified,
            "viewer" => Self::Viewer,
            "ops_viewer" => Self::OpsViewer,
            "kenji" => Self::Kenji,
            "ada" => Self::Ada,
            "runner" => Self::Runner,
            _ => Self::Anonymous,
        }
    }

    #[cfg(feature = "ssr")]
    pub const fn session_user_id(self) -> Option<&'static str> {
        match self {
            Self::Anonymous => None,
            Self::Admin => Some(E2E_ADMIN_USER),
            Self::Outsider => Some(E2E_OUTSIDER_USER),
            Self::Unverified => Some(E2E_UNVERIFIED_USER),
            Self::Viewer => Some(E2E_VIEWER_USER),
            Self::OpsViewer => Some(E2E_OPS_VIEWER_USER),
            Self::Kenji => Some(E2E_KENJI_USER),
            Self::Ada => Some(E2E_ADA_USER),
            Self::Runner => Some(E2E_RUNNER_USER),
        }
    }

    pub fn to_session(self) -> AuthSession {
        match self {
            Self::Anonymous => AuthSession::Anonymous(AnonymousUser { reason: None }),
            Self::Admin => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "admin".into(),
                email: Some("admin@example.com".into()),
                display_name: Some("Admin".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
            Self::Outsider => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "outsider".into(),
                email: Some("outsider@example.com".into()),
                display_name: Some("Outsider".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
            Self::Unverified => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "unverified".into(),
                email: Some("unverified@example.com".into()),
                display_name: Some("Unverified".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: false,
            }),
            Self::Viewer => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "viewer".into(),
                email: Some("viewer@example.com".into()),
                display_name: Some("Viewer".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
            Self::OpsViewer => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "ops_viewer".into(),
                email: Some("ops_viewer@example.com".into()),
                display_name: Some("Ops viewer".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
            Self::Kenji => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "kenji".into(),
                email: Some("kenji@example.com".into()),
                display_name: Some("Kenji Watanabe".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
            Self::Ada => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "ada".into(),
                email: Some("ada@example.com".into()),
                display_name: Some("Ada Mensah".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
            Self::Runner => AuthSession::Authenticated(AuthenticatedUser {
                user_id: "runner".into(),
                email: Some("runner@example.com".into()),
                display_name: Some("Runner".into()),
                avatar_url: None,
                roles: vec!["user".into()],
                email_verified: true,
            }),
        }
    }
}

#[server(E2eGetAuthKind)]
pub async fn e2e_get_auth_kind() -> Result<String, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        use leptos_axum::extract;
        use tower_sessions::Session;

        let session: Session = extract().await?;
        let kind = session
            .get::<String>(E2E_AUTH_KEY)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?
            .unwrap_or_else(|| E2eAuthKind::Anonymous.as_str().to_string());
        return Ok(kind);
    }
    #[cfg(not(feature = "ssr"))]
    {
        Ok(E2eAuthKind::Anonymous.as_str().to_string())
    }
}

/// Resolve e2e session → AuthContext under Suspense.
#[component]
pub fn E2eAuthProvider(children: ChildrenFn) -> impl IntoView {
    let auth_kind = Resource::new(
        || (),
        |_| async move {
            e2e_get_auth_kind()
                .await
                .unwrap_or_else(|_| E2eAuthKind::Anonymous.as_str().to_string())
        },
    );

    view! {
        <Suspense fallback=|| {
            view! { <div data-testid="e2e-auth-loading" style="display:none" /> }
        }>
            {move || {
                let kind = auth_kind
                    .get()
                    .map(|raw| E2eAuthKind::parse(&raw))
                    .unwrap_or(E2eAuthKind::Anonymous);
                let _auth = provide_auth_context(kind.to_session());
                let _auth_dialog = provide_auth_dialog_controller();
                view! {
                    <div
                        data-testid="e2e-auth-bootstrap"
                        data-auth=kind.as_str()
                        style="display:none"
                    />
                    {children()}
                }
            }}
        </Suspense>
    }
}

#[cfg(feature = "ssr")]
pub async fn write_e2e_auth_kind(
    session: &tower_sessions::Session,
    kind: E2eAuthKind,
) -> anyhow::Result<()> {
    session
        .insert(E2E_AUTH_KEY, kind.as_str().to_string())
        .await
        .map_err(|e| anyhow::anyhow!(e.to_string()))
}

/// Mirror e2e tower-session into higgs_identity::SessionSnapshot.
#[cfg(feature = "ssr")]
pub async fn inject_e2e_session_snapshot(
    session: tower_sessions::Session,
    mut req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use higgs_identity::SessionSnapshot;

    let kind = session
        .get::<String>(E2E_AUTH_KEY)
        .await
        .ok()
        .flatten()
        .map(|raw| E2eAuthKind::parse(&raw))
        .unwrap_or(E2eAuthKind::Anonymous);
    if let Some(user_id) = kind.session_user_id() {
        req.extensions_mut()
            .insert(SessionSnapshot::new(user_id, b"e2e-auth-hash"));
    }
    next.run(req).await
}
