use laravel::Application;
use laravel::http::client::{self, Request as SentRequest};
use laravel::http::{Json, Request};
use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Date, FormBuilderServiceProvider, FormConfig, FormDefinition, FormSettings,
};

#[path = "../../demo/src/forms.rs"]
mod demo_forms;
pub mod forms;

const DATABASE_URL_VARIABLE: &str = "TEST_DATABASE_URL";
const THEMED_PREFIX: &str = "themed_";

fn database_url() -> String {
    std::env::var(DATABASE_URL_VARIABLE)
        .ok()
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| "sqlite::memory:".to_owned())
}

pub fn is_themed(scenario: &str) -> bool {
    scenario.starts_with(THEMED_PREFIX)
}

const SITEVERIFY_URL: &str = "https://www.google.com/recaptcha/api/siteverify";

pub fn app() -> Application {
    app_with(
        FormBuilderServiceProvider::new()
            .recaptcha_site_key("site-key")
            .recaptcha_secret_key("test-secret"),
    )
}

pub fn themed_app() -> Application {
    app_with(
        FormBuilderServiceProvider::new()
            .theme("wrapper", "space-y-2")
            .theme("label", "font-bold")
            .theme("error", "")
            .required_indicator(false)
            .locale("nl")
            .labels_as_attributes(true)
            .timezone("Europe/Amsterdam")
            .date_display_format("DD-MM-YYYY")
            .date_timezone(Date::BROWSER_TIMEZONE)
            .validate_date_bounds(true)
            .week_starts_on(3)
            .week_numbers(true)
            .marked_dates_url("/calendar/marked")
            .masked_key_pattern("apikey|secret")
            .money_currency("gbp")
            .translatable_locales(["nl", "fy"])
            .translatable_locale_names([("fy", "Frysk")])
            .wysiwyg_editor("trix")
            .wysiwyg_editor_options("trix", json!({ "toolbar": false }))
            .wysiwyg_profile("email", ["bold", "link", "bold"])
            .submit_icon("save")
            .recaptcha_site_key("themed-site-key")
            .recaptcha_secret_key("test-secret")
            .recaptcha_default_action("login")
            .recaptcha_default_score(0.3),
    )
}

fn app_with(provider: FormBuilderServiceProvider) -> Application {
    Application::configure()
        .for_testing("./")
        .with_env("APP_URL", "http://localhost")
        .with_env("DB_CONNECTION", "testing")
        .with_env("DATABASE_URL", database_url())
        .with_providers(move |providers| {
            providers.add(provider.clone());
        })
        .with_routing(|routing, _| {
            routing.routes(|route| {
                route.get("/forms/{scenario}", scenario);
                route.get("/rules/{scenario}", rules);
                route.post("/validate/{scenario}", validate);
            });
        })
        .create()
}

fn scenario_name(request: &Request) -> String {
    request
        .uri()
        .path()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn validation_form(name: &str) -> laravel::Result<FormConfig> {
    let unthemed = name.strip_prefix(THEMED_PREFIX).unwrap_or(name);

    match unthemed {
        "everything" => Ok(forms::everything()),
        "conditions" => Ok(forms::conditions()),
        "definition" => Ok(demo_forms::ProfileForm.form()),
        "booking" => Ok(demo_forms::BookingForm.form()),
        "shipment" => Ok(demo_forms::ShipmentForm.form()),
        "checkout" => Ok(forms::checkout()),
        "dates" => Ok(forms::dates()),
        "times" => Ok(forms::times()),
        "selects" => Ok(forms::selects()),
        "choices" => Ok(forms::choices()),
        "tags" => Ok(forms::tags()),
        "content" => Ok(forms::content()),
        "sections" => Ok(forms::sections()),
        "steps" => Ok(forms::steps()),
        "files" => Ok(forms::files()),
        "repeater" => Ok(forms::repeater()),
        "rows" => Ok(forms::rows()),
        "null_files" => Ok(forms::null_files()),
        "loose_rows" => Ok(forms::loose_rows()),
        "buttons" => Ok(forms::buttons()),
        "recaptcha" | "unconfigured_recaptcha" => Ok(forms::recaptcha()),
        "rules" => Ok(forms::rules()),
        _ => Err(laravel::abort(404)),
    }
}

async fn rules(request: Request) -> laravel::Result<Json<Value>> {
    let form = validation_form(&scenario_name(&request))?;
    let settings = FormSettings::current().await;
    let rules: Map<String, Value> = form
        .get_rules(&settings)?
        .into_iter()
        .map(|(name, rules)| (name, json!(rules)))
        .collect();
    let attributes: Map<String, Value> = form
        .get_attributes(&settings)
        .into_iter()
        .map(|(name, label)| (name, Value::String(label)))
        .collect();

    Ok(Json(json!({ "rules": rules, "attributes": attributes })))
}

async fn validate(request: Request) -> laravel::Result<Json<Value>> {
    if scenario_name(&request) == "unconfigured_recaptcha" {
        return validate_unconfigured_recaptcha(request).await;
    }

    if scenario_name(&request) != "recaptcha" {
        return validate_scenario(request).await;
    }

    let http = client::fake()
        .with(SITEVERIFY_URL, |sent: &SentRequest| {
            forms::recaptcha_answer(&sent.data()["response"])
        })
        .prevent_stray_requests();
    let Json(mut result) = validate_scenario(request).await?;
    let sent: Vec<Value> = http.sent().iter().map(SentRequest::data).collect();

    result["sent"] = Value::Array(sent);

    Ok(Json(result))
}

async fn validate_unconfigured_recaptcha(request: Request) -> laravel::Result<Json<Value>> {
    let input: Map<String, Value> = request.parse()?;
    let provider = FormBuilderServiceProvider::new().recaptcha_site_key("site-key");
    let result = forms::recaptcha()
        .validate_input(&input, provider.settings())
        .await;

    validation_json(result)
}

async fn validate_scenario(request: Request) -> laravel::Result<Json<Value>> {
    let name = scenario_name(&request);
    let unthemed = name.strip_prefix(THEMED_PREFIX).unwrap_or(&name);
    let result = match unthemed {
        "definition" => demo_forms::ProfileForm.validate(&request).await,
        "booking" => demo_forms::BookingForm.validate(&request).await,
        "shipment" => demo_forms::ShipmentForm.validate(&request).await,
        _ => validation_form(&name)?.validate(&request).await,
    };

    validation_json(result)
}

fn validation_json(
    result: Result<Map<String, Value>, ValidationError>,
) -> laravel::Result<Json<Value>> {
    match result {
        Ok(values) => Ok(Json(json!({ "values": values }))),
        Err(ValidationError::Invalid(errors)) => Ok(Json(json!({
            "bag": errors.form(),
            "errors": errors.errors(),
        }))),
        Err(ValidationError::Failed(error)) => Err(error),
    }
}

async fn scenario(request: Request) -> laravel::Result<Json<Value>> {
    let name = scenario_name(&request);
    let unthemed = name.strip_prefix(THEMED_PREFIX).unwrap_or(&name);

    let props = match unthemed {
        "definition" => demo_forms::ProfileForm.render(&request).await?,
        "booking" => demo_forms::BookingForm.render(&request).await?,
        "shipment" => demo_forms::ShipmentForm.render(&request).await?,
        "contact" => demo_forms::ContactForm.render(&request).await?,
        other => {
            let form = forms::scenario(other).ok_or_else(|| laravel::abort(404))?;

            form.render(&request).await?
        }
    };

    Ok(Json(props))
}
