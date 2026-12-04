use std::pin::pin;
use std::task::{Context, Poll, Waker};

use laravel::Application;
use laravel::http::client;
use laravel::http::{Json, Request};
use laravel::testing::prelude::*;
use laravel::validation::ValidationError;
use serde_json::{Value, json};
use tranquil_tools_form_builder::{
    FormBuilderServiceProvider, FormConfig, FormDefinition, FormField, FormSettings, Recaptcha,
    Text,
};

const SITEVERIFY: &str = "www.google.com/recaptcha/api/siteverify";

struct ContactForm;

impl FormDefinition for ContactForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(Recaptcha::make())
            .field(Text::make("message").required(true))
    }
}

async fn show(request: Request) -> laravel::Result<Json<Value>> {
    Ok(Json(ContactForm.render(&request).await?))
}

async fn send(request: Request) -> laravel::Result<Json<Value>> {
    Ok(Json(Value::Object(ContactForm.validate(&request).await?)))
}

fn app_with(provider: FormBuilderServiceProvider, env: &[(&str, &str)]) -> Application {
    let mut builder = Application::configure().for_testing("./");

    for (variable, value) in env {
        builder = builder.with_env(*variable, *value);
    }

    builder
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/contact", show);
                route.post("/contact", send);
            });
        })
        .create()
}

fn app() -> Application {
    app_with(
        FormBuilderServiceProvider::new(),
        &[
            ("RECAPTCHA_SITE_KEY", "env-site-key"),
            ("RECAPTCHA_SECRET_KEY", "env-secret"),
        ],
    )
}

fn disabled_app() -> Application {
    app_with(
        FormBuilderServiceProvider::new().recaptcha_secret_key("own-secret"),
        &[("RECAPTCHA_ENABLED", "false")],
    )
}

fn unconfigured_app() -> Application {
    app_with(FormBuilderServiceProvider::new(), &[])
}

fn explicit_app() -> Application {
    app_with(
        FormBuilderServiceProvider::new().recaptcha_site_key("own-site-key"),
        &[("RECAPTCHA_SITE_KEY", "env-site-key")],
    )
}

fn schema(field: impl Into<FormField>) -> Value {
    Value::Object(field.into().to_schema(&FormSettings::default()))
}

fn answer(success: bool, action: &str, score: f64) -> Value {
    json!({ "success": success, "action": action, "score": score })
}

#[test]
fn a_recaptcha_field_builds_its_rule_from_its_action_and_score() {
    let default = schema(Recaptcha::make());

    assert_eq!(default["name"], "g-recaptcha-response");
    assert_eq!(default["rules"], json!(["recaptcha:submit,0.5"]));
    assert_eq!(default["action"], "submit");
    assert_eq!(default["siteKey"], "");

    let own = schema(
        Recaptcha::named("captcha")
            .action("contact_form")
            .min_score(0.7)
            .site_key("test-key")
            .required(true)
            .rules(["string"]),
    );

    assert_eq!(own["rules"], json!(["recaptcha:contact_form,0.7"]));
    assert_eq!(own["markRequired"], Value::Null);
    assert_eq!(own["siteKey"], "test-key");
}

#[test]
fn the_provider_sets_the_default_action_and_score() {
    let provider = FormBuilderServiceProvider::new()
        .recaptcha_default_action("login")
        .recaptcha_default_score(1.0);
    let field = Value::Object(FormField::from(Recaptcha::make()).to_schema(provider.settings()));

    assert_eq!(field["rules"], json!(["recaptcha:login,1"]));
    assert_eq!(field["action"], "login");
}

#[test]
fn the_script_tag_needs_a_site_key_and_an_enabled_recaptcha() {
    let enabled = FormBuilderServiceProvider::new().recaptcha_site_key("site");
    let disabled = FormBuilderServiceProvider::new()
        .recaptcha_site_key("site")
        .recaptcha_enabled(false);

    assert_eq!(
        enabled.settings().recaptcha_script(),
        r#"<script src="https://www.google.com/recaptcha/api.js?render=site"></script>"#
    );
    assert_eq!(disabled.settings().recaptcha_script(), "");
    assert_eq!(
        FormBuilderServiceProvider::new()
            .recaptcha_site_key(r#"key"><script>"#)
            .settings()
            .recaptcha_script(),
        r#"<script src="https://www.google.com/recaptcha/api.js?render=key%22%3E%3Cscript%3E"></script>"#
    );
    assert_eq!(
        FormBuilderServiceProvider::new()
            .recaptcha_site_key("0")
            .settings()
            .recaptcha_script(),
        ""
    );
    assert_eq!(FormSettings::default().recaptcha_script(), "");
}

#[test]
fn the_secret_key_stays_out_of_debug_output() {
    let provider = FormBuilderServiceProvider::new().recaptcha_secret_key("very-secret");

    assert!(provider.settings().has_recaptcha_secret_key());
    assert!(!format!("{provider:?}").contains("very-secret"));
}

#[laravel::test(app = app)]
async fn the_provider_reads_the_site_key_from_the_environment(app: Application) {
    app.get("/contact")
        .await
        .assert_ok()
        .assert_json_path("fields.0.siteKey", "env-site-key");
}

#[laravel::test(app = explicit_app)]
async fn a_site_key_set_on_the_provider_wins_over_the_environment(app: Application) {
    app.get("/contact")
        .await
        .assert_ok()
        .assert_json_path("fields.0.siteKey", "own-site-key");
}

#[laravel::test(app = app)]
async fn a_token_google_accepts_passes_and_is_sent_with_the_secret_and_client_ip(app: Application) {
    let http = client::fake()
        .with(SITEVERIFY, answer(true, "submit", 0.9))
        .prevent_stray_requests();

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "token", "message": "Hi" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "g-recaptcha-response": "token", "message": "Hi" }));

    let sent = http.sent();

    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].url(),
        "https://www.google.com/recaptcha/api/siteverify"
    );
    assert_eq!(
        sent[0].data(),
        json!({ "secret": "env-secret", "response": "token", "remoteip": "127.0.0.1" })
    );
}

#[laravel::test(app = app)]
async fn a_token_google_scores_too_low_fails_with_the_recaptcha_message(app: Application) {
    let _http = client::fake()
        .with(SITEVERIFY, answer(true, "submit", 0.1))
        .prevent_stray_requests();

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "token", "message": "Hi" }))
        .await
        .assert_status(422)
        .assert_json_path(
            "errors.g-recaptcha-response.0",
            "The reCAPTCHA verification failed. Please try again.",
        );
}

#[laravel::test(app = app)]
async fn a_missing_blank_or_non_text_token_fails_without_asking_google(app: Application) {
    let http = client::fake().prevent_stray_requests();

    for input in [
        json!({ "message": "Hi" }),
        json!({ "g-recaptcha-response": null, "message": "Hi" }),
        json!({ "g-recaptcha-response": " \t\n", "message": "Hi" }),
        json!({ "g-recaptcha-response": ["token"], "message": "Hi" }),
        json!({ "g-recaptcha-response": 123, "message": "Hi" }),
        json!({ "g-recaptcha-response": true, "message": "Hi" }),
    ] {
        app.post("/contact")
            .json(input)
            .await
            .assert_status(422)
            .assert_json_path(
                "errors.g-recaptcha-response.0",
                "The reCAPTCHA verification failed. Please try again.",
            );
    }

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn an_answer_google_did_not_give_as_expected_fails(app: Application) {
    for answer in [
        json!("success"),
        json!([true]),
        json!({ "success": "true", "action": "submit", "score": 0.9 }),
        json!({ "success": 1, "action": "submit", "score": 0.9 }),
        json!({ "success": true, "action": "submit", "score": "0.9" }),
        json!({ "success": true, "action": "submit", "score": true }),
    ] {
        let _http = client::fake()
            .with(SITEVERIFY, answer)
            .prevent_stray_requests();

        app.post("/contact")
            .json(json!({ "g-recaptcha-response": "token", "message": "Hi" }))
            .await
            .assert_status(422);
    }
}

#[laravel::test(app = disabled_app)]
async fn a_disabled_recaptcha_passes_without_asking_google(app: Application) {
    let http = client::fake().prevent_stray_requests();

    app.post("/contact")
        .json(json!({ "message": "Hi" }))
        .await
        .assert_ok();

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "token", "message": "Hi" }))
        .await
        .assert_ok();

    http.assert_nothing_sent();
}

#[laravel::test(app = unconfigured_app)]
async fn without_a_secret_key_a_token_fails_without_asking_google(app: Application) {
    let http = client::fake().prevent_stray_requests();

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "token", "message": "Hi" }))
        .await
        .assert_status(422)
        .assert_json_path(
            "errors.g-recaptcha-response.0",
            "reCAPTCHA is not properly configured.",
        );

    http.assert_nothing_sent();
}

#[laravel::test(app = app)]
async fn a_token_longer_than_4096_bytes_fails_without_asking_google(app: Application) {
    let http = client::fake()
        .with(SITEVERIFY, answer(true, "submit", 0.9))
        .prevent_stray_requests();

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "t".repeat(4097), "message": "Hi" }))
        .await
        .assert_status(422);

    http.assert_nothing_sent();

    app.post("/contact")
        .json(json!({ "g-recaptcha-response": "t".repeat(4096), "message": "Hi" }))
        .await
        .assert_ok();
}

#[test]
fn outside_an_application_a_token_fails_instead_of_panicking() {
    let provider = FormBuilderServiceProvider::new().recaptcha_secret_key("secret");
    let input = json!({ "g-recaptcha-response": "token", "message": "Hi" });
    let Value::Object(input) = input else {
        unreachable!();
    };
    let form = ContactForm.form();
    let mut validation = pin!(form.validate_input(&input, provider.settings()));

    let Poll::Ready(result) = validation
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("the validation waited for something outside an application");
    };

    assert!(matches!(result, Err(ValidationError::Invalid(_))));
}
