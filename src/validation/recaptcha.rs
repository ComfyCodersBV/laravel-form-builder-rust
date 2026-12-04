use std::net::IpAddr;

use laravel::context::Context;
use laravel::http::client;
use laravel::time::ToSpan;
use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};
use serde_json::Value;

pub(crate) const SITEVERIFY_URL: &str = "https://www.google.com/recaptcha/api/siteverify";
const SITEVERIFY_TIMEOUT_SECONDS: i64 = 5;
const MAX_TOKEN_BYTES: usize = 4096;

pub(crate) struct Recaptcha {
    pub(crate) action: String,
    pub(crate) min_score: f64,
    pub(crate) enabled: bool,
    pub(crate) secret_key: String,
    pub(crate) client_ip: Option<IpAddr>,
    pub(crate) messages: RecaptchaMessages,
}

pub(crate) struct RecaptchaMessages {
    pub(crate) validation_failed: String,
    pub(crate) not_configured: String,
}

impl ValidationRule for Recaptcha {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(message) = self.failure_message(field.value).await else {
            return Ok(());
        };

        Err(field.reject(Message::new(message.to_owned())))
    }

    fn implicit(&self) -> bool {
        true
    }
}

impl Recaptcha {
    async fn failure_message(&self, value: Option<&InputValue>) -> Option<&str> {
        if !self.enabled {
            return None;
        }

        if self.secret_key.is_empty() {
            return Some(&self.messages.not_configured);
        }

        if self.passes(value).await {
            return None;
        }

        Some(&self.messages.validation_failed)
    }

    async fn passes(&self, value: Option<&InputValue>) -> bool {
        let Some(InputValue::String(token)) = value else {
            return false;
        };

        if is_blank(token) || token.len() > MAX_TOKEN_BYTES || Context::current().is_none() {
            return false;
        }

        self.siteverify(token)
            .await
            .is_some_and(|answer| self.accepts(&answer))
    }

    async fn siteverify(&self, token: &str) -> Option<Value> {
        let mut form = vec![
            ("secret", self.secret_key.clone()),
            ("response", token.to_owned()),
        ];

        if let Some(client_ip) = self.client_ip {
            form.push(("remoteip", client_ip.to_string()));
        }

        let response = client::post(SITEVERIFY_URL)
            .timeout(SITEVERIFY_TIMEOUT_SECONDS.seconds())
            .form(form)
            .await
            .ok()?;

        if !response.successful() {
            return None;
        }

        response.json::<Value>().ok()
    }

    fn accepts(&self, answer: &Value) -> bool {
        if answer.get("success") != Some(&Value::Bool(true)) {
            return false;
        }

        let checks_action = !self.action.is_empty() && self.action != "0";

        if checks_action && answer.get("action").and_then(Value::as_str) != Some(&self.action) {
            return false;
        }

        let score = match answer.get("score") {
            None | Some(Value::Null) => 0.0,
            Some(Value::Number(score)) => score.as_f64().unwrap_or(f64::NAN),
            Some(_) => return false,
        };

        score >= self.min_score
    }
}

fn is_blank(token: &str) -> bool {
    token
        .trim_matches(|character: char| " \t\n\r\0\x0B".contains(character))
        .is_empty()
}
