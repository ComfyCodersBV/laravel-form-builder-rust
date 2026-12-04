use std::net::IpAddr;

use laravel::context::Context;
use laravel::http::client;
use laravel::time::ToSpan;
use laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};
use serde_json::Value;

use crate::php::{numeric_string, php_float_string, truthy};

pub(crate) const SITEVERIFY_URL: &str = "https://www.google.com/recaptcha/api/siteverify";
const SITEVERIFY_TIMEOUT_SECONDS: i64 = 5;
const MAX_TOKEN_BYTES: usize = 4096;

pub(crate) struct Recaptcha {
    pub(crate) action: String,
    pub(crate) min_score: f64,
    pub(crate) enabled: bool,
    pub(crate) secret_key: String,
    pub(crate) client_ip: Option<IpAddr>,
    pub(crate) message: String,
}

impl ValidationRule for Recaptcha {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if self.passes(field.value).await {
            return Ok(());
        }

        Err(field.reject(Message::new(self.message.clone())))
    }
}

impl Recaptcha {
    async fn passes(&self, value: Option<&InputValue>) -> bool {
        if !self.enabled {
            return true;
        }

        if self.secret_key.is_empty() {
            return false;
        }

        let Some(token) = value.and_then(token) else {
            return false;
        };

        if token.len() > MAX_TOKEN_BYTES || Context::current().is_none() {
            return false;
        }

        self.siteverify(&token)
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
        if !answer.get("success").is_some_and(truthy) {
            return false;
        }

        let checks_action = !self.action.is_empty() && self.action != "0";

        if checks_action && answer.get("action").and_then(Value::as_str) != Some(&self.action) {
            return false;
        }

        !is_below(answer.get("score"), self.min_score)
    }
}

fn token(value: &InputValue) -> Option<String> {
    match value {
        InputValue::String(text) if !text.is_empty() && text != "0" => Some(text.clone()),
        InputValue::Bool(true) => Some("1".to_owned()),
        InputValue::Number(number) => {
            if let Some(integer) = number.as_i64() {
                return (integer != 0).then(|| integer.to_string());
            }

            number
                .as_f64()
                .filter(|float| *float != 0.0)
                .map(php_float_string)
        }
        _ => None,
    }
}

fn is_below(score: Option<&Value>, min_score: f64) -> bool {
    match score {
        None | Some(Value::Null) => 0.0 < min_score,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|score| score < min_score),
        Some(Value::String(text)) => match numeric_string(text) {
            Some(score) => score < min_score,
            None => text.as_str() < php_float_string(min_score).as_str(),
        },
        Some(Value::Bool(score)) => !score && min_score != 0.0,
        Some(Value::Array(_) | Value::Object(_)) => false,
    }
}
