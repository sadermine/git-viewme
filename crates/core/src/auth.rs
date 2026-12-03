use std::time::Duration;

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::github::now;
use crate::token::{AccessToken, send_without_token, store_token};
use crate::{ClientId, CoreError, GitHub, client_id};

const SCOPES: &str = "repo project";
const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// What the user needs to finish signing in on GitHub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DevicePrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
}

impl GitHub {
    /// Signs in with GitHub's device flow, using the saved client ID, and stores the token.
    /// `on_prompt` receives the code to show; this then polls GitHub until the user approves,
    /// denies, or the code expires.
    pub async fn sign_in(&self, on_prompt: impl FnOnce(DevicePrompt)) -> Result<(), CoreError> {
        let client_id = client_id()?.ok_or(CoreError::NoClientId)?;
        self.sign_in_with(&client_id, on_prompt).await
    }

    /// `sign_in` with the client ID given, so a test need not read the settings folder.
    async fn sign_in_with(
        &self,
        client_id: &ClientId,
        on_prompt: impl FnOnce(DevicePrompt),
    ) -> Result<(), CoreError> {
        let client_id = client_id.as_str();
        let request = self
            .http
            .post(DEVICE_CODE_URL)
            .header("Accept", "application/json")
            .form(&[("client_id", client_id), ("scope", SCOPES)])
            .build()?;
        let response = send_without_token(request).await?;
        let status = response.status();
        // GitHub answers an unknown client ID with 404 and {"error":"Not Found"}.
        if status == StatusCode::NOT_FOUND {
            return Err(CoreError::ClientIdRejected);
        }
        let code: DeviceCode = match response.json::<DeviceCodeReply>().await {
            Ok(DeviceCodeReply::Code(code)) if status.is_success() => code,
            Ok(DeviceCodeReply::Error(reply)) => return Err(sign_in_error(&reply)),
            _ => {
                return Err(CoreError::other(format!(
                    "GitHub refused to start sign-in ({status}). Check the client ID and that the \
                     OAuth app has device flow enabled."
                )));
            }
        };
        on_prompt(DevicePrompt {
            user_code: code.user_code,
            verification_uri: code.verification_uri,
            expires_in: code.expires_in,
        });

        let deadline = now() + code.expires_in;
        let mut interval = code.interval;
        loop {
            tokio::time::sleep(Duration::from_secs(interval)).await;
            if now() >= deadline {
                return Err(expired());
            }
            let request = self
                .http
                .post(TOKEN_URL)
                .header("Accept", "application/json")
                .form(&[
                    ("client_id", client_id),
                    ("device_code", code.device_code.as_str()),
                    ("grant_type", DEVICE_GRANT),
                ])
                .build()?;
            let reply = send_without_token(request)
                .await?
                .json::<TokenReply>()
                .await?;
            match reply {
                TokenReply::Token { access_token } => {
                    self.account_changed();
                    return store_token(&AccessToken::new(access_token));
                }
                TokenReply::Error(reply) => match reply.error.as_str() {
                    "authorization_pending" => {}
                    // GitHub adds 5 seconds and says so in `interval`; keep to it or the next poll is refused too.
                    "slow_down" => interval = reply.interval.unwrap_or(interval + 5),
                    _ => return Err(sign_in_error(&reply)),
                },
            }
        }
    }
}

fn expired() -> CoreError {
    CoreError::other("The sign-in code expired before it was entered. Sign in again.")
}

fn sign_in_error(reply: &ErrorReply) -> CoreError {
    match reply.error.as_str() {
        "expired_token" => expired(),
        "access_denied" => CoreError::other("Sign-in was canceled on GitHub."),
        "incorrect_client_credentials" | "device_flow_disabled" | "unauthorized_client" => {
            CoreError::ClientIdRejected
        }
        _ => CoreError::other(format!(
            "GitHub refused sign-in: {}",
            reply.error_description.as_deref().unwrap_or(&reply.error)
        )),
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum DeviceCodeReply {
    Code(DeviceCode),
    Error(ErrorReply),
}

#[derive(Deserialize)]
struct DeviceCode {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: u64,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TokenReply {
    Token { access_token: String },
    Error(ErrorReply),
}

#[derive(Deserialize)]
struct ErrorReply {
    error: String,
    error_description: Option<String>,
    interval: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::fake;
    use crate::{IssueState, RepoRef, is_signed_in};

    fn reply(error: &str) -> ErrorReply {
        ErrorReply {
            error: error.to_owned(),
            error_description: None,
            interval: None,
        }
    }

    #[test]
    fn sign_in_error_for_a_bad_client_id_is_client_id_rejected() {
        for error in [
            "incorrect_client_credentials",
            "device_flow_disabled",
            "unauthorized_client",
        ] {
            assert_eq!(
                sign_in_error(&reply(error)),
                CoreError::ClientIdRejected,
                "{error}"
            );
        }
    }

    #[test]
    fn sign_in_error_for_a_canceled_sign_in_is_not_client_id_rejected() {
        assert_ne!(
            sign_in_error(&reply("access_denied")),
            CoreError::ClientIdRejected
        );
    }

    #[tokio::test(start_paused = true)]
    async fn sign_in_with_drops_the_cached_lists_and_stores_the_token() {
        let github = GitHub::default();
        let repo = RepoRef {
            owner: "sadermine".into(),
            name: "git-viewme".into(),
        };
        github.issue_cache(&repo).try_lock().unwrap().replace(
            IssueState::Open,
            vec![],
            "2026-11-08T12:00:00Z".into(),
        );
        fake::queue(
            200,
            &[("content-type", "application/json")],
            r#"{"device_code":"dc","user_code":"ABCD-1234","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#,
        );
        fake::queue(
            200,
            &[("content-type", "application/json")],
            r#"{"access_token":"gho_new","token_type":"bearer","scope":"repo,project"}"#,
        );
        let mut prompt = None;

        let signed_in = github
            .sign_in_with(&ClientId::parse("test-client").unwrap(), |shown| {
                prompt = Some(shown.user_code);
            })
            .await;

        assert_eq!(signed_in, Ok(()));
        assert_eq!(prompt.as_deref(), Some("ABCD-1234"));
        assert!(
            github
                .issue_cache(&repo)
                .try_lock()
                .unwrap()
                .list(IssueState::Open)
                .is_none()
        );
        assert_eq!(is_signed_in(), Ok(true));
        let sent: Vec<_> = fake::sent()
            .into_iter()
            .map(|sent| (sent.method, sent.url))
            .collect();
        assert_eq!(
            sent,
            [
                ("POST".to_owned(), DEVICE_CODE_URL.to_owned()),
                ("POST".to_owned(), TOKEN_URL.to_owned()),
            ]
        );
    }
}
