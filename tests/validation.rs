use laravel::Application;
use laravel::http::{Json, Request};
use laravel::testing::prelude::*;
use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Checkbox, Email, FormConfig, FormDefinition, FormSettings, Number, Password, Text, Toggle,
};

fn input(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(input) => input,
        other => panic!("the input must be an object, not {other}"),
    }
}

async fn validate(form: &FormConfig, value: Value) -> Result<Value, Value> {
    match form
        .validate_input(&input(value), &FormSettings::default())
        .await
    {
        Ok(validated) => Ok(Value::Object(validated)),
        Err(ValidationError::Invalid(errors)) => Err(json!(errors.errors())),
        Err(ValidationError::Failed(error)) => panic!("validation failed: {error}"),
    }
}

#[laravel::test]
async fn a_required_field_must_be_filled_and_an_optional_one_may_be_left_out() {
    let form = FormConfig::make([
        Text::make("name").required(true).max_length(5),
        Text::make("nickname").max_length(5),
    ]);

    assert_eq!(
        validate(&form, json!({ "name": "  " })).await,
        Err(json!({ "name": ["The name field is required."] }))
    );
    assert_eq!(
        validate(&form, json!({ "name": "Ada" })).await,
        Ok(json!({ "name": "Ada" }))
    );
    assert_eq!(
        validate(&form, json!({ "name": "Ada", "nickname": "Countess" })).await,
        Err(json!({ "nickname": ["The nickname field must not be greater than 5 characters."] }))
    );
}

#[laravel::test]
async fn a_field_hidden_by_its_condition_is_not_validated_or_returned() {
    let form = FormConfig::new().field(Checkbox::make("extra")).field(
        Text::make("extra_number")
            .when("extra", true)
            .required(true),
    );

    assert_eq!(
        validate(&form, json!({ "extra": "0", "extra_number": "stale" })).await,
        Ok(json!({ "extra": "0" }))
    );
    assert_eq!(
        validate(&form, json!({ "extra": true })).await,
        Err(json!({ "extra_number": ["The extra number field is required."] }))
    );
    assert_eq!(
        validate(&form, json!({ "extra": "1", "extra_number": "7" })).await,
        Ok(json!({ "extra": "1", "extra_number": "7" }))
    );
}

#[laravel::test]
async fn the_values_come_back_as_posted_in_the_order_of_the_fields() {
    let form = FormConfig::new()
        .field(Toggle::make("public"))
        .field(Number::make("age").min_value(0).max_value(150))
        .field(Text::make("user.name"))
        .field(Text::make("code").uppercase(true));

    assert_eq!(
        validate(
            &form,
            json!({ "code": "abc", "user": { "name": "Ada", "role": "x" }, "age": 42, "public": "1", "other": 1 })
        )
        .await,
        Ok(json!({ "public": "1", "age": 42, "user": { "name": "Ada" }, "code": "ABC" }))
    );
}

#[laravel::test]
async fn a_bounded_number_is_compared_as_a_number() {
    let form = FormConfig::make([Number::make("age").min_value(0).max_value(150)]);
    let required = FormConfig::make([Number::make("age").required(true).max_value(150)]);

    assert_eq!(
        validate(&form, json!({ "age": "200" })).await,
        Err(json!({ "age": ["The age field must not be greater than 150."] }))
    );
    assert_eq!(
        validate(&form, json!({ "age": -1 })).await,
        Err(json!({ "age": ["The age field must be at least 0."] }))
    );
    assert_eq!(
        validate(&form, json!({ "age": "abc" })).await,
        Err(json!({ "age": ["The age field must be a number."] }))
    );
    assert!(validate(&form, json!({ "age": "42" })).await.is_ok());
    assert!(validate(&form, json!({ "age": null })).await.is_ok());
    assert!(validate(&form, json!({ "age": "" })).await.is_ok());
    assert_eq!(
        validate(&required, json!({ "age": null })).await,
        Err(json!({ "age": ["The age field is required."] }))
    );
}

#[laravel::test]
async fn a_password_left_empty_is_not_required_and_its_remove_flag_is_a_boolean() {
    let form = FormConfig::make([Password::make("password")
        .rules(["nullable"])
        .min_length(8)
        .removable(true)]);

    assert_eq!(
        validate(&form, json!({ "password": null, "remove_password": true })).await,
        Ok(json!({ "password": null, "remove_password": true }))
    );
    assert_eq!(
        validate(
            &form,
            json!({ "password": "short", "remove_password": "yes" })
        )
        .await,
        Err(json!({
            "password": ["The password field must be at least 8 characters."],
            "remove_password": ["The remove password field must be true or false."],
        }))
    );
}

#[laravel::test]
async fn labels_name_the_field_in_messages_when_used_as_attributes() {
    let form = || FormConfig::make([Email::make("email").label("Email address").required(true)]);

    assert_eq!(
        validate(&form().labels_as_attributes(true), json!({})).await,
        Err(json!({ "email": ["The Email address field is required."] }))
    );
    assert_eq!(
        validate(&form(), json!({})).await,
        Err(json!({ "email": ["The email field is required."] }))
    );
}

#[laravel::test]
async fn a_rule_without_a_laravel_rust_counterpart_fails_validation() {
    let form = FormConfig::make([Text::make("site").rules(["active_url"])]);

    let Err(ValidationError::Failed(error)) = form
        .validate_input(&input(json!({ "site": "x" })), &FormSettings::default())
        .await
    else {
        panic!("an unsupported rule passed");
    };

    assert!(error.to_string().contains("active_url"), "{error}");
}

#[laravel::test]
async fn a_pattern_that_pcre_or_the_regex_crate_cannot_read_fails_validation() {
    for (rule, problem) in [
        ("regex", "needs a pattern"),
        ("regex:", "needs a pattern"),
        ("regex:abc", "needs a delimiter"),
        ("regex:/abc", "no ending delimiter"),
        ("regex:{a{2}", "no ending delimiter"),
        ("regex:/a/e", "unknown modifier \"e\""),
        ("regex:/a++/", "possessive quantifier"),
        ("not_regex:/a{2}+/", "possessive quantifier"),
        ("regex:/a(?=b)/", "regex crate does not read"),
        ("regex:/(a)\\1/", "regex crate does not read"),
        ("regex:/[a/", "regex crate does not read"),
        ("regex:/[\\w-z]/", "in a range"),
        ("regex:/[a-\\d]/", "in a range"),
        ("regex:/[[:alpha:]-z]/u", "in a range"),
        ("regex:/a{70000}/", "more than 65535"),
        ("regex:/\\u00e9/", "\\u"),
        ("regex:/[[:punct:]]/u", "[:punct:]"),
        ("regex:/[[:lower:]]/iu", "[:lower:]"),
    ] {
        let form = FormConfig::make([Text::make("slug").rules([rule])]);

        let Err(ValidationError::Failed(error)) = form
            .validate_input(&input(json!({ "slug": "x" })), &FormSettings::default())
            .await
        else {
            panic!("{rule} passed");
        };

        assert!(error.to_string().contains(problem), "{rule}: {error}");
    }
}

fn newsletter_form() -> FormConfig {
    FormConfig::make([Email::make("email").rules(["required", "email"])])
}

struct NewsletterForm;

impl FormDefinition for NewsletterForm {
    fn form(&self) -> FormConfig {
        newsletter_form().error_bag("newsletter")
    }
}

async fn newsletter(request: Request) -> laravel::Result<Json<Value>> {
    let values = NewsletterForm.validate(&request).await?;

    Ok(Json(Value::Object(values)))
}

async fn contact(request: Request) -> laravel::Result<Json<Value>> {
    let values = newsletter_form().validate(&request).await?;

    Ok(Json(Value::Object(values)))
}

fn app() -> Application {
    Application::configure()
        .for_testing("./")
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/newsletter", newsletter);
                route.post("/contact", contact);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn the_errors_of_a_form_with_an_error_bag_go_to_that_bag(app: Application) {
    app.post("/newsletter")
        .from("/")
        .form([("email", "nope")])
        .await
        .assert_redirect_back()
        .assert_invalid_in("newsletter", &["email"])
        .assert_valid(&["email"]);

    app.post("/contact")
        .from("/")
        .form([("email", "nope")])
        .await
        .assert_redirect_back_with_errors(&["email"]);
}

#[laravel::test(app = app)]
async fn a_valid_request_returns_the_validated_values(app: Application) {
    app.post("/newsletter")
        .json(json!({ "email": "jane@example.com", "other": 1 }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "email": "jane@example.com" }));
}

#[laravel::test]
fn a_remove_flag_is_read_like_laravels_boolean_input() {
    let form = FormConfig::make([Password::make("api_key").remove_flag("forget_key")]);

    for (sent, removes) in [
        (json!("1"), true),
        (json!(" Yes "), true),
        (json!("on"), true),
        (json!(true), true),
        (json!(1), true),
        (json!("0"), false),
        (json!("no"), false),
        (json!(false), false),
    ] {
        assert_eq!(
            form.removal_requested("api_key", &input(json!({ "forget_key": sent }))),
            removes,
            "forget_key = {sent}"
        );
    }

    assert!(!form.removal_requested("api_key", &Map::new()));
    assert!(!form.removal_requested("other", &input(json!({ "forget_key": "1" }))));
}

#[laravel::test]
async fn a_conditional_required_rule_without_a_value_is_a_definition_problem() {
    for rule in [
        "required_if:kind",
        "required_unless:kind",
        "required_if:,full",
    ] {
        let form = FormConfig::make([Text::make("kind"), Text::make("weight").rules([rule])]);
        let result = form
            .validate_input(&input(json!({ "kind": "full" })), &FormSettings::default())
            .await;

        assert!(matches!(result, Err(ValidationError::Failed(_))), "{rule}");
    }
}

#[laravel::test]
async fn a_charset_allows_one_final_line_break_as_the_php_pattern_does() {
    let form = FormConfig::make([Text::make("pin").charset("0-9")]);

    assert_eq!(
        validate(&form, json!({ "pin": "123\n" })).await,
        Ok(json!({ "pin": "123\n" }))
    );
    assert_eq!(
        validate(&form, json!({ "pin": "123\n\n" })).await,
        Err(json!({ "pin": ["The pin field format is invalid."] }))
    );
}

#[test]
fn a_charset_that_is_no_character_class_is_a_definition_problem() {
    for charset in ["", "z-a", "a-z\\"] {
        let form = FormConfig::make([Text::make("pin").charset(charset)]);

        assert!(
            form.get_rules(&FormSettings::default()).is_err(),
            "{charset:?}"
        );
    }
}
