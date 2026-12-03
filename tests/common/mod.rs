use laravel::Application;
use laravel::http::{Json, Request};
use serde_json::Value;
use tranquil_tools_form_builder::{FormBuilderServiceProvider, FormDefinition};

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

pub fn app() -> Application {
    app_with(FormBuilderServiceProvider::new())
}

pub fn themed_app() -> Application {
    app_with(
        FormBuilderServiceProvider::new()
            .theme("wrapper", "space-y-2")
            .theme("label", "font-bold")
            .theme("error", "")
            .required_indicator(false)
            .locale("nl"),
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
            });
        })
        .create()
}

async fn scenario(request: Request) -> laravel::Result<Json<Value>> {
    let name = request
        .uri()
        .path()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    let unthemed = name.strip_prefix(THEMED_PREFIX).unwrap_or(&name);

    let props = match unthemed {
        "definition" => demo_forms::ProfileForm.render(&request).await?,
        other => {
            let form = forms::scenario(other).ok_or_else(|| laravel::abort(404))?;

            form.render(&request).await?
        }
    };

    Ok(Json(props))
}
