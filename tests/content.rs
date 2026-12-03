use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Display, FormBuilderServiceProvider, FormConfig, FormField, FormSettings, Money, Text,
};

fn schema(field: impl Into<FormField>) -> Value {
    Value::Object(field.into().to_schema(&FormSettings::default()))
}

fn input(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(input) => input,
        other => panic!("the input must be an object, not {other}"),
    }
}

async fn validate(form: &FormConfig, value: Value) -> Result<Value, Value> {
    validate_with(form, value, &FormSettings::default()).await
}

async fn validate_with(
    form: &FormConfig,
    value: Value,
    settings: &FormSettings,
) -> Result<Value, Value> {
    match form.validate_input(&input(value), settings).await {
        Ok(validated) => Ok(Value::Object(validated)),
        Err(ValidationError::Invalid(errors)) => Err(json!(errors.errors())),
        Err(ValidationError::Failed(error)) => panic!("validation failed: {error}"),
    }
}

#[laravel::test]
async fn a_display_field_is_never_validated_or_returned() {
    let form = FormConfig::make([
        FormField::from(Text::make("prefix")),
        FormField::from(Display::make("preview").rules(["required"])),
    ]);

    assert!(
        form.get_rules(&FormSettings::default())
            .unwrap()
            .iter()
            .all(|(name, _)| name != "preview")
    );
    assert_eq!(
        validate(&form, json!({ "prefix": "AB", "preview": "sent anyway" })).await,
        Ok(json!({ "prefix": "AB" }))
    );
}

#[test]
fn a_display_field_is_not_marked_required_and_sends_its_content_as_text() {
    let display = schema(
        Display::make("preview")
            .required(true)
            .mark_required(true)
            .content(1.5)
            .expression("form.a + form.b"),
    );

    assert_eq!(display["markRequired"], Value::Null);
    assert_eq!(display["rules"], json!([]));
    assert_eq!(display["content"], "1.5");
    assert_eq!(display["expression"], "form.a + form.b");
    assert_eq!(
        schema(Display::make("preview").content("x").content(Value::Null))["content"],
        Value::Null
    );
}

#[test]
fn a_display_field_may_use_a_reserved_name() {
    let form = FormConfig::make([Display::make("data").content("Shown")]);

    assert!(form.props(&FormSettings::default(), "").is_ok());
}

fn named_rules(form: &FormConfig, settings: &FormSettings) -> Value {
    form.get_rules(settings)
        .unwrap()
        .into_iter()
        .map(|(name, rules)| (name, json!(rules)))
        .collect::<Map<String, Value>>()
        .into()
}

#[test]
fn a_money_field_sends_its_currency_decimals_locale_and_bounds_in_minor_units() {
    let money = schema(
        Money::make("amount_cents")
            .currency("usd")
            .locale("en-US")
            .min_value(0.5)
            .max_value(1000),
    );

    assert_eq!(money["type"], "money");
    assert_eq!(money["currency"], "USD");
    assert_eq!(money["decimals"], 2);
    assert_eq!(money["locale"], "en-US");
    assert_eq!(money["min"], 50);
    assert_eq!(money["max"], 100000);
    assert_eq!(money["rules"], json!(["nullable", "integer"]));

    let yen = schema(Money::make("a").currency("JPY").max_value(5000));

    assert_eq!(yen["decimals"], 0);
    assert_eq!(yen["max"], 5000);
    assert_eq!(schema(Money::make("a").currency("KWD"))["decimals"], 3);
    assert_eq!(
        schema(Money::make("a").currency("EUR").decimals(9))["decimals"],
        4
    );
    assert_eq!(schema(Money::make("a"))["locale"], Value::Null);
}

#[test]
fn a_money_field_takes_its_currency_from_the_provider_unless_it_sets_one() {
    let provider = FormBuilderServiceProvider::new().money_currency("jpy");
    let settings = provider.settings();
    let field = FormField::from(Money::make("a").max_value(12.5));
    let money = Value::Object(field.to_schema(settings));

    assert_eq!(money["currency"], "JPY");
    assert_eq!(money["decimals"], 0);
    assert_eq!(money["max"], 13);
    assert_eq!(
        Value::Object(FormField::from(Money::make("a").currency("eur")).to_schema(settings))["currency"],
        "EUR"
    );
}

#[test]
fn a_money_bound_keeps_the_decimals_of_the_currency_it_was_given_with() {
    assert_eq!(
        schema(Money::make("a").max_value(5).currency("JPY"))["max"],
        500
    );
    assert_eq!(
        schema(Money::make("a").currency("JPY").max_value(5))["max"],
        5
    );
}

#[test]
fn a_money_field_is_nullable_unless_required_and_adds_its_bounds_rule() {
    let form = FormConfig::make([
        Money::make("plain"),
        Money::make("price")
            .required(true)
            .min_value(0.5)
            .max_value(1000),
    ]);

    assert_eq!(
        named_rules(&form, &FormSettings::default()),
        json!({
            "plain": ["nullable", "integer"],
            "price": ["required", "integer", "money_bounds:50,100000"],
        })
    );
}

#[laravel::test]
async fn a_money_field_names_its_bounds_in_major_units_with_the_currency() {
    let form = FormConfig::make([Money::make("price_cents")
        .label("Price")
        .min_value(0.5)
        .max_value(1000)])
    .labels_as_attributes(true);

    assert_eq!(
        validate(&form, json!({ "price_cents": 100001 })).await,
        Err(json!({ "price_cents": ["The Price must not be greater than €1,000.00."] }))
    );
    assert_eq!(
        validate(&form, json!({ "price_cents": "49" })).await,
        Err(json!({ "price_cents": ["The Price must be at least €0.50."] }))
    );

    let dutch = FormBuilderServiceProvider::new().locale("nl");

    assert_eq!(
        validate_with(&form, json!({ "price_cents": 100001 }), dutch.settings()).await,
        Err(json!({ "price_cents": ["Price mag niet groter zijn dan €\u{a0}1.000,00."] }))
    );
}

#[laravel::test]
async fn a_money_field_returns_whole_minor_units_or_null() {
    let form = FormConfig::make([
        Money::make("amount_cents"),
        Money::make("fee_cents"),
        Money::make("tip_cents").unsigned(),
    ]);

    assert_eq!(
        validate(
            &form,
            json!({ "amount_cents": "1250", "fee_cents": null, "tip_cents": 0 })
        )
        .await,
        Ok(json!({ "amount_cents": 1250, "fee_cents": null, "tip_cents": 0 }))
    );
    assert_eq!(
        validate(&form, json!({ "amount_cents": "12.50", "tip_cents": -1 })).await,
        Err(json!({
            "amount_cents": ["The amount cents field must be an integer."],
            "tip_cents": ["The tip cents must be at least €0.00."],
        }))
    );
}
