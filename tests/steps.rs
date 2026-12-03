use laravel::Application;
use laravel::http::{Json, Request};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tranquil_tools_form_builder::{
    Email, FormConfig, FormDefinition, Number, Radio, Section, Step, Text,
};

struct BookingForm;

impl FormDefinition for BookingForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(Step::make("when").field(Text::make("date").required(true)))
            .field(
                Step::make("who")
                    .field(Text::make("name").required(true))
                    .field(Email::make("email").rules(["required", "email"])),
            )
            .validate_steps(true)
            .step_param("step")
    }
}

struct StayForm;

impl FormDefinition for StayForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(
                Step::make("when").field(
                    Radio::make("kind")
                        .options(json!({ "day": "Day", "week": "Week" }))
                        .required(true),
                ),
            )
            .field(
                Step::make("extra").field(
                    Section::make("")
                        .when("kind", "week")
                        .field(Number::make("nights").required(true).min_value(7)),
                ),
            )
            .validate_steps(true)
            .error_bag("stay")
    }
}

async fn stay(request: Request) -> laravel::Result<Json<Value>> {
    let values = StayForm.validate(&request).await?;

    Ok(Json(json!({ "saved": values })))
}

async fn book(request: Request) -> laravel::Result<Json<Value>> {
    let values = BookingForm.validate(&request).await?;

    Ok(Json(json!({ "saved": values })))
}

fn app() -> Application {
    Application::configure()
        .for_testing("./")
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/bookings", book);
                route.post("/stays", stay);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn a_step_check_validates_only_the_fields_of_that_step(app: Application) {
    app.post("/bookings")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "name,email")
        .json(json!({ "date": "", "email": "nope" }))
        .await
        .assert_status(422)
        .assert_header("Precognition", "true")
        .assert_header("Vary", "Precognition")
        .assert_exact_json(json!({
            "message": "The name field is required. (and 1 more error)",
            "errors": {
                "name": ["The name field is required."],
                "email": ["The email field must be a valid email address."],
            },
        }));
}

#[laravel::test(app = app)]
async fn a_valid_step_check_answers_without_running_the_handler(app: Application) {
    app.post("/bookings")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "date")
        .json(json!({ "date": "2026-12-04" }))
        .await
        .assert_status(204)
        .assert_header("Precognition", "true")
        .assert_header("Precognition-Success", "true");
}

#[laravel::test(app = app)]
async fn a_precognitive_request_without_fields_to_check_validates_every_field(app: Application) {
    app.post("/bookings")
        .header("Precognition", "true")
        .json(json!({ "date": "2026-12-04" }))
        .await
        .assert_status(422)
        .assert_invalid(&["name", "email"]);
}

#[laravel::test(app = app)]
async fn the_submit_validates_every_step(app: Application) {
    app.post("/bookings")
        .json(json!({ "date": "2026-12-04" }))
        .await
        .assert_status(422)
        .assert_invalid(&["name", "email"]);

    app.post("/bookings")
        .json(json!({
            "date": "2026-12-04",
            "name": "Ada",
            "email": "ada@example.com",
            "step": "who",
        }))
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "saved": { "date": "2026-12-04", "name": "Ada", "email": "ada@example.com" },
        }));
}

#[laravel::test(app = app)]
async fn validate_only_without_precognition_is_an_ordinary_request(app: Application) {
    for precognition in [None, Some("false"), Some("1")] {
        let request = app
            .post("/bookings")
            .header("Precognition-Validate-Only", "date");
        let request = match precognition {
            Some(value) => request.header("Precognition", value),
            None => request,
        };

        request
            .json(json!({ "date": "2026-12-04", "name": "Ada", "email": "ada@example.com" }))
            .await
            .assert_ok()
            .assert_exact_json(json!({
                "saved": { "date": "2026-12-04", "name": "Ada", "email": "ada@example.com" },
            }));
    }
}

#[laravel::test(app = app)]
async fn a_precognitive_request_never_returns_the_values(app: Application) {
    app.post("/bookings")
        .header("Precognition", "true")
        .json(json!({ "date": "2026-12-04", "name": "Ada", "email": "ada@example.com" }))
        .await
        .assert_status(204)
        .assert_header("Precognition-Success", "true");
}

#[laravel::test(app = app)]
async fn an_empty_validate_only_header_validates_nothing(app: Application) {
    app.post("/bookings")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "")
        .json(json!({}))
        .await
        .assert_status(204);
}

#[laravel::test(app = app)]
async fn a_step_check_names_a_field_inside_a_section_by_its_own_name(app: Application) {
    app.post("/stays")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "nights")
        .json(json!({ "kind": "week", "nights": "2" }))
        .await
        .assert_status(422)
        .assert_invalid(&["nights"])
        .assert_valid(&["kind"]);
}

#[laravel::test(app = app)]
async fn a_step_check_reads_the_condition_of_a_field_outside_the_step(app: Application) {
    app.post("/stays")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "nights")
        .json(json!({ "kind": "day", "nights": "2" }))
        .await
        .assert_status(204);
}

#[laravel::test(app = app)]
async fn a_step_check_puts_its_errors_in_the_error_bag_of_the_form(app: Application) {
    app.post("/stays")
        .from("/stays")
        .header("Precognition", "true")
        .header("Precognition-Validate-Only", "nights")
        .form([("kind", "week"), ("nights", "2")])
        .await
        .assert_redirect_back()
        .assert_header("Precognition", "true")
        .assert_header("Vary", "Precognition")
        .assert_invalid_in("stay", &["nights"]);
}

fn padded_names(count: usize, length: usize) -> String {
    let mut names: Vec<String> = (1..count).map(|index| format!("x{index}")).collect();

    names.push("date".to_owned());

    let header = names.join(",");
    let padding = length.saturating_sub(header.len());

    format!("{}{header}", "x".repeat(padding))
}

#[laravel::test(app = app)]
async fn a_validate_only_header_at_its_caps_is_read(app: Application) {
    for header in [padded_names(2, 8192), padded_names(1000, 0)] {
        assert!(header.len() <= 8192 && header.split(',').count() <= 1000);

        app.post("/bookings")
            .header("Precognition", "true")
            .header("Precognition-Validate-Only", &header)
            .json(json!({ "date": "2026-12-04" }))
            .await
            .assert_status(204);
    }
}

#[laravel::test(app = app)]
async fn a_validate_only_header_over_its_caps_validates_every_field(app: Application) {
    for header in [padded_names(2, 8193), padded_names(1001, 0)] {
        assert!(header.len() > 8192 || header.split(',').count() > 1000);

        app.post("/bookings")
            .header("Precognition", "true")
            .header("Precognition-Validate-Only", &header)
            .json(json!({ "date": "2026-12-04" }))
            .await
            .assert_status(422)
            .assert_invalid(&["name", "email"]);

        app.post("/bookings")
            .header("Precognition", "true")
            .header("Precognition-Validate-Only", &header)
            .json(json!({ "date": "2026-12-04", "name": "Ada", "email": "ada@example.com" }))
            .await
            .assert_status(204);
    }
}
