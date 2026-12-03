use laravel::Application;
use laravel::http::{Json, Request};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use tranquil_tools_form_builder::{Email, FormConfig, FormDefinition, Step, Text};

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
