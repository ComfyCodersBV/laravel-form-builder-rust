use laravel::validation::ValidationError;
use serde_json::{Map, Value, json};
use tranquil_tools_form_builder::{
    Display, FormBuilderServiceProvider, FormConfig, FormField, FormSettings, Money, MoneyBounds,
    Text, Textarea, Translatable, Wysiwyg,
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
    assert_eq!(
        schema(Money::make("a").locale("nl").locale(""))["locale"],
        ""
    );
}

#[test]
fn a_money_field_takes_its_currency_from_the_provider_unless_it_sets_one() {
    let provider = FormBuilderServiceProvider::new().money_currency("jpy");
    let settings = provider.settings();
    let field = FormField::from(Money::make("a").max_value(12.5));
    let money = Value::Object(field.to_schema(settings));

    assert_eq!(money["currency"], "JPY");
    assert_eq!(money["decimals"], 0);
    assert_eq!(money["max"], 12);
    assert_eq!(
        Value::Object(FormField::from(Money::make("a").currency("eur")).to_schema(settings))["currency"],
        "EUR"
    );
}

#[laravel::test]
async fn a_money_bound_converts_with_the_decimals_that_apply_when_the_rule_is_built() {
    let yen = || Money::make("a").max_value(5).currency("JPY");
    let dinar = || Money::make("a").min_value(1.5).decimals(3);

    assert_eq!(schema(yen())["max"], 5);
    assert!(
        validate(&FormConfig::make([yen()]), json!({ "a": 5 }))
            .await
            .is_ok()
    );
    assert!(
        validate(&FormConfig::make([yen()]), json!({ "a": 6 }))
            .await
            .is_err()
    );
    assert_eq!(schema(dinar())["min"], 1500);
    assert!(
        validate(&FormConfig::make([dinar()]), json!({ "a": 1500 }))
            .await
            .is_ok()
    );
    assert!(
        validate(&FormConfig::make([dinar()]), json!({ "a": 1499 }))
            .await
            .is_err()
    );
    assert_eq!(
        schema(Money::make("a").unsigned().currency("JPY"))["min"],
        0
    );
    assert_eq!(
        schema(Money::make("a").currency("JPY").max_value(5))["max"],
        5
    );
}

type InwardBound = (fn() -> Money, &'static str, i64, i64, i64);

#[laravel::test]
async fn a_money_bound_never_loosens_when_it_converts_to_minor_units() {
    let cases: [InwardBound; 5] = [
        (|| Money::make("a").max_value(1.005), "max", 100, 100, 101),
        (
            || Money::make("a").currency("JPY").max_value(5.5),
            "max",
            5,
            5,
            6,
        ),
        (
            || Money::make("a").currency("JPY").min_value(5.5),
            "min",
            6,
            6,
            5,
        ),
        (
            || Money::make("a").max_value(19.99),
            "max",
            1999,
            1999,
            2000,
        ),
        (|| Money::make("a").min_value(0.29), "min", 29, 29, 28),
    ];

    for (field, bound, expected, allowed, rejected) in cases {
        let form = FormConfig::make([field()]);

        assert_eq!(schema(field())[bound], expected);
        assert!(validate(&form, json!({ "a": allowed })).await.is_ok());
        assert!(validate(&form, json!({ "a": rejected })).await.is_err());
    }
}

#[laravel::test]
async fn a_money_field_checks_the_bounds_of_every_amount_the_integer_rule_accepts() {
    let form = FormConfig::make([Money::make("a").max_value(1000)]);

    for value in [
        json!("100001\n"),
        json!(" 100001"),
        json!("100001 "),
        json!("+100001"),
        json!(100001.0),
    ] {
        assert!(
            validate(&form, json!({ "a": value })).await.is_err(),
            "{value} should be out of bounds"
        );
    }

    assert!(
        validate(
            &FormConfig::make([Money::make("a").min_value(0.05)]),
            json!({ "a": true })
        )
        .await
        .is_err()
    );
}

#[laravel::test]
async fn a_money_field_falls_back_to_plain_formatting_for_an_unknown_locale() {
    for locale in ["xx".to_owned(), "garbage!!".to_owned(), "a".repeat(200)] {
        assert_eq!(
            MoneyBounds::new(None, Some(100000))
                .locale(locale)
                .format(100000, "en"),
            "€1,000.00"
        );
    }

    let form = FormConfig::make([Money::make("a").locale("xx").max_value(1000)]);

    assert!(validate(&form, json!({ "a": 100001 })).await.is_err());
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

fn schema_with(field: impl Into<FormField>, provider: &FormBuilderServiceProvider) -> Value {
    Value::Object(field.into().to_schema(provider.settings()))
}

#[test]
fn a_wysiwyg_field_takes_its_editor_and_its_options_from_the_provider() {
    let body = schema(Wysiwyg::make("body"));

    assert_eq!(body["type"], "wysiwyg");
    assert_eq!(body["editor"], "quill");
    assert_eq!(body["options"]["theme"], "snow");

    assert_eq!(
        schema(Wysiwyg::make("body").options(json!({ "theme": "bubble" })))["options"],
        json!({ "theme": "bubble" })
    );

    let provider = FormBuilderServiceProvider::new()
        .wysiwyg_editor("tiptap")
        .wysiwyg_editor_options("tiptap", json!({ "menu": true }));

    assert_eq!(
        schema_with(Wysiwyg::make("body"), &provider)["options"],
        json!({ "menu": true })
    );

    let without_options =
        FormBuilderServiceProvider::new().wysiwyg_editor_options("quill", Value::Null);
    let keys: Vec<String> = schema_with(Wysiwyg::make("body"), &without_options)
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();

    assert!(!keys.contains(&"options".to_owned()));
}

#[test]
fn a_wysiwyg_field_loads_the_options_of_the_chosen_editor() {
    let provider = FormBuilderServiceProvider::new()
        .wysiwyg_editor_options("trix", json!({ "toolbar": "minimal" }));
    let trix = schema_with(Wysiwyg::make("body").editor("trix"), &provider);

    assert_eq!(trix["editor"], "trix");
    assert_eq!(trix["options"], json!({ "toolbar": "minimal" }));
}

#[test]
fn a_wysiwyg_editor_without_options_drops_the_options_of_the_default_editor() {
    let trix = schema(Wysiwyg::make("body").editor("trix"));

    assert_eq!(trix["editor"], "trix");
    assert!(trix.get("options").is_none());
}

#[test]
fn explicit_wysiwyg_options_win_over_the_chosen_editor_in_either_order() {
    let provider = FormBuilderServiceProvider::new()
        .wysiwyg_editor_options("trix", json!({ "toolbar": "minimal" }));

    for field in [
        Wysiwyg::make("body")
            .options(json!({ "theme": "bubble" }))
            .editor("trix"),
        Wysiwyg::make("body")
            .editor("trix")
            .options(json!({ "theme": "bubble" })),
    ] {
        assert_eq!(
            schema_with(field, &provider)["options"],
            json!({ "theme": "bubble" })
        );
    }
}

#[test]
fn a_wysiwyg_profile_sends_no_editor_options_after_the_editor_changes() {
    let provider = FormBuilderServiceProvider::new()
        .wysiwyg_editor_options("trix", json!({ "toolbar": "minimal" }))
        .wysiwyg_profile("email", ["bold"]);
    let profiled = schema_with(
        Wysiwyg::make("body").editor("trix").profile("email"),
        &provider,
    );

    assert_eq!(profiled["options"], json!([]));
}

#[test]
fn a_wysiwyg_profile_sends_its_features_and_lets_explicit_options_win() {
    let provider =
        FormBuilderServiceProvider::new().wysiwyg_profile("email", ["bold", "italic", "bold"]);
    let profiled = schema_with(Wysiwyg::make("body").profile("email"), &provider);

    assert_eq!(profiled["profile"], "email");
    assert_eq!(profiled["features"], json!(["bold", "italic"]));
    assert_eq!(profiled["options"], json!([]));

    for field in [
        Wysiwyg::make("body")
            .options(json!({ "theme": "bubble" }))
            .profile("email"),
        Wysiwyg::make("body")
            .profile("email")
            .options(json!({ "theme": "bubble" })),
    ] {
        let schema = schema_with(field, &provider);

        assert_eq!(schema["options"], json!({ "theme": "bubble" }));
        assert_eq!(schema["features"], json!(["bold", "italic"]));
    }

    assert_eq!(
        schema(Wysiwyg::make("body").profile("email"))["features"],
        json!(["bold", "italic", "underline", "link", "list", "blockquote"])
    );
}

#[test]
fn an_unknown_wysiwyg_profile_is_a_definition_error() {
    let form = FormConfig::make([Wysiwyg::make("body").profile("unknown")]);

    assert!(form.props(&FormSettings::default(), "").is_err());
    assert!(form.get_rules(&FormSettings::default()).is_err());
}

fn attributes(form: &FormConfig, settings: &FormSettings) -> Value {
    form.get_attributes(settings)
        .into_iter()
        .map(|(name, label)| (name, Value::String(label)))
        .collect::<Map<String, Value>>()
        .into()
}

#[test]
fn a_translatable_field_describes_its_locales_and_the_field_per_locale() {
    let body = schema(
        Translatable::make("body")
            .locales(["en", "nl", "en"])
            .locale_labels([("nl", "Nederlands")])
            .field(Textarea::make("ignored").rows(3))
            .stacked(true),
    );

    assert_eq!(body["type"], "translatable");
    assert_eq!(
        body["locales"],
        json!([
            { "value": "en", "label": "EN" },
            { "value": "nl", "label": "Nederlands" },
        ])
    );
    assert_eq!(body["defaultLocale"], "en");
    assert_eq!(body["requiredLocales"], json!([]));
    assert_eq!(body["field"]["type"], "textarea");
    assert_eq!(body["field"]["rows"], 3);
    assert_eq!(body["field"]["name"], Value::Null);
    assert_eq!(body["display"], "stacked");
    assert_eq!(schema(Translatable::make("body"))["field"]["type"], "text");
}

#[test]
fn a_translatable_field_falls_back_to_the_provider_locales_and_then_the_application_locale() {
    assert_eq!(
        schema(Translatable::make("body"))["locales"],
        json!([{ "value": "en", "label": "EN" }])
    );

    let provider = FormBuilderServiceProvider::new().translatable_locales(["nl", "de"]);

    assert_eq!(
        schema_with(Translatable::make("body"), &provider)["defaultLocale"],
        "nl"
    );
    assert_eq!(
        schema_with(Translatable::make("body").default_locale("de"), &provider)["defaultLocale"],
        "de"
    );
    assert_eq!(
        schema_with(Translatable::make("body").default_locale("fr"), &provider)["defaultLocale"],
        "nl"
    );
}

#[test]
fn a_translatable_field_requires_its_default_locale_its_given_locales_or_every_locale() {
    let settings = FormSettings::default();
    let form = FormConfig::make([
        FormField::from(
            Translatable::make("title")
                .locales(["en", "nl"])
                .field(Text::make("").max_length(80))
                .required(true),
        ),
        FormField::from(
            Translatable::make("summary")
                .locales(["en", "nl", "de"])
                .required_locales(["de", "nl", "fr"]),
        ),
        FormField::from(
            Translatable::make("slug")
                .locales(["en", "nl"])
                .field(Text::make("").required(true)),
        ),
    ]);

    assert_eq!(
        named_rules(&form, &settings),
        json!({
            "title": ["required", "array"],
            "title.en": ["required", "max:80"],
            "title.nl": ["nullable", "max:80"],
            "summary": ["required", "array"],
            "summary.en": ["nullable"],
            "summary.nl": ["required"],
            "summary.de": ["required"],
            "slug": ["nullable", "array"],
            "slug.en": ["required"],
            "slug.nl": ["required"],
        })
    );

    let summary = schema(
        Translatable::make("summary")
            .locales(["en", "nl", "de"])
            .required_locales(["de", "nl"]),
    );

    assert_eq!(summary["requiredLocales"], json!(["nl", "de"]));
    assert_eq!(summary["markRequired"], true);
    assert_eq!(
        schema(Translatable::make("summary").required_locales(Vec::<String>::new()))["markRequired"],
        Value::Null
    );
}

#[laravel::test]
async fn a_translatable_field_validates_per_locale_and_keeps_only_its_own_locales() {
    let required = FormConfig::make([Translatable::make("title")
        .label("Title")
        .locales(["en", "nl"])
        .required(true)]);

    assert_eq!(
        validate(&required, json!({ "title": { "en": null, "nl": "Hallo" } })).await,
        Err(json!({ "title.en": ["The Title (English) field is required."] }))
    );

    let prices = FormConfig::make([Translatable::make("price")
        .locales(["en", "nl"])
        .field(Money::make(""))]);

    assert_eq!(
        validate(&prices, json!({ "price": { "en": "100", "fr": "5" } })).await,
        Ok(json!({ "price": { "en": 100, "nl": null } }))
    );
}

#[laravel::test]
async fn a_translatable_field_names_every_locale_after_its_label_and_locale() {
    let form = FormConfig::make([
        FormField::from(
            Translatable::make("title")
                .label("Title")
                .locales(["nl", "en", "xx", "pt_BR", "xx-YY"])
                .required_locales(["nl", "en"]),
        ),
        FormField::from(Translatable::make("meta_description").locales(["nl"])),
        FormField::from(Text::make("slug").label("Slug")),
    ]);
    let settings = FormSettings::default();

    assert_eq!(
        attributes(&form, &settings),
        json!({
            "title.nl": "Title (Dutch)",
            "title.en": "Title (English)",
            "title.xx": "Title (XX)",
            "title.pt_BR": "Title (Portuguese)",
            "title.xx-YY": "Title (XX-YY)",
            "meta_description.nl": "meta description (Dutch)",
        })
    );
    assert_eq!(
        validate(&form, json!({ "title": { "nl": "Hallo" } })).await,
        Err(json!({ "title.en": ["The Title (English) field is required."] }))
    );

    let dutch = FormBuilderServiceProvider::new()
        .locale("nl")
        .translatable_locale_names([("en", "Brits")]);

    assert_eq!(
        attributes(&form, dutch.settings())["title.nl"],
        "Title (Nederlands)"
    );
    assert_eq!(
        attributes(&form, dutch.settings())["title.en"],
        "Title (Brits)"
    );
    assert_eq!(
        attributes(&form, dutch.settings())["title.pt_BR"],
        "Title (Portugees)"
    );

    let own = FormConfig::make([Translatable::make("title")
        .label("Title")
        .locales(["nl", "de"])
        .locale_labels([("nl", "Vlaams")])]);

    assert_eq!(
        attributes(&own, dutch.settings()),
        json!({ "title.nl": "Title (Vlaams)", "title.de": "Title (Duits)" })
    );
}

#[laravel::test]
async fn a_translatable_field_posted_as_a_list_is_left_out_as_laravel_leaves_out_unvalidated_keys()
{
    let form = FormConfig::make([
        FormField::from(Translatable::make("title").locales(["en", "nl"])),
        FormField::from(Text::make("slug")),
    ]);

    assert_eq!(
        validate(&form, json!({ "title": ["x", "y"], "slug": "s" })).await,
        Ok(json!({ "slug": "s" }))
    );
    assert_eq!(
        validate(&form, json!({ "title": null })).await,
        Ok(json!({ "title": null }))
    );
}

#[test]
fn a_money_bound_that_does_not_fit_in_minor_units_is_a_definition_error() {
    let settings = FormSettings::default();

    for field in [
        Money::make("price").max_value(1e30),
        Money::make("price").min_value(-1e17),
        Money::make("price").max_value(f64::NAN),
    ] {
        let form = FormConfig::make([field]);

        assert!(form.props(&settings, "").is_err());
        assert!(form.get_rules(&settings).is_err());
    }

    assert!(
        FormConfig::make([Money::make("price").max_value(9e16)])
            .props(&settings, "")
            .is_ok()
    );
}

#[laravel::test]
async fn a_negative_money_bound_is_named_with_its_sign_as_php_names_it() {
    let below =
        FormConfig::make([Money::make("m").label("M").min_value(-2.5)]).labels_as_attributes(true);
    let above = FormConfig::make([Money::make("m").label("M").currency("USD").max_value(-0.5)])
        .labels_as_attributes(true);
    let dutch = FormBuilderServiceProvider::new().locale("nl");

    assert_eq!(
        validate(&below, json!({ "m": -251 })).await,
        Err(json!({ "m": ["The M must be at least -€2.50."] }))
    );
    assert_eq!(
        validate(&above, json!({ "m": 0 })).await,
        Err(json!({ "m": ["The M must not be greater than -$0.50."] }))
    );
    assert_eq!(
        validate_with(&below, json!({ "m": -251 }), dutch.settings()).await,
        Err(json!({ "m": ["M moet minimaal €\u{a0}-2,50 zijn."] }))
    );
    assert_eq!(
        validate_with(&above, json!({ "m": 0 }), dutch.settings()).await,
        Err(json!({ "m": ["M mag niet groter zijn dan US$\u{a0}-0,50."] }))
    );
}

#[test]
fn a_required_inner_field_requires_every_locale_also_with_required_locales() {
    let field = FormField::from(
        Translatable::make("t")
            .locales(["en", "nl", "de"])
            .required_locales(["nl"])
            .field(Text::make("").required(true)),
    );
    let form = FormConfig::make([field.clone()]);

    assert_eq!(
        named_rules(&form, &FormSettings::default()),
        json!({
            "t": ["required", "array"],
            "t.en": ["required"],
            "t.nl": ["required"],
            "t.de": ["required"],
        })
    );
    assert_eq!(
        schema(field.clone())["requiredLocales"],
        json!(["en", "nl", "de"])
    );
    assert_eq!(schema(field)["markRequired"], true);
}

#[laravel::test]
async fn a_translatable_money_field_normalizes_every_locale() {
    let form = FormConfig::make([Translatable::make("p")
        .locales(["en", "nl"])
        .field(Money::make(""))]);

    assert_eq!(
        validate(&form, json!({ "p": { "en": "1250", "nl": 7.0 } })).await,
        Ok(json!({ "p": { "en": 1250, "nl": 7 } }))
    );
}

#[test]
fn a_locale_is_named_by_its_own_label_then_the_provider_then_the_translations() {
    let provider = FormBuilderServiceProvider::new().translatable_locale_names([
        ("nl", "Config NL"),
        ("de", "Config DE"),
        ("pt_BR", "Config BR"),
    ]);
    let form = FormConfig::make([Translatable::make("t")
        .label("T")
        .locales(["nl", "de", "fr", "pt_BR"])
        .locale_labels([("nl", "Own NL")])]);

    assert_eq!(
        attributes(&form, provider.settings()),
        json!({
            "t.nl": "T (Own NL)",
            "t.de": "T (Config DE)",
            "t.fr": "T (French)",
            "t.pt_BR": "T (Config BR)",
        })
    );
}

#[laravel::test]
async fn a_list_with_rules_for_its_items_returns_only_the_validated_items() {
    let first = FormConfig::make([
        Text::make("codes").rules(["list"]),
        Text::make("codes.0").rules(["string"]),
    ]);
    let second = FormConfig::make([
        Text::make("codes").rules(["list"]),
        Text::make("codes.1").rules(["string"]),
    ]);

    assert_eq!(
        validate(&first, json!({ "codes": ["a", "b"] })).await,
        Ok(json!({ "codes": ["a"] }))
    );
    assert_eq!(
        validate(&second, json!({ "codes": ["a", "b"] })).await,
        Ok(json!({ "codes": { "1": "b" } }))
    );
}

#[laravel::test]
async fn an_array_with_deeper_wildcard_rules_returns_only_the_validated_keys_of_its_rows() {
    let form = FormConfig::make([
        Text::make("rows").rules(["array"]),
        Text::make("rows.*.x").rules(["string"]),
    ]);
    let settings = FormSettings::default();

    assert_eq!(
        validate_with(
            &form,
            json!({ "rows": [{ "x": "a", "y": "b" }] }),
            &settings
        )
        .await,
        Ok(json!({ "rows": [{ "x": "a" }] }))
    );
}
