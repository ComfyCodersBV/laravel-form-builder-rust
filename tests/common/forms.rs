use laravel::http::client::{self, FakeHandler};
use laravel::time::civil::date;
use serde_json::{Value, json};
use tranquil_tools_form_builder::{
    Button, Checkbox, Checkboxes, Color, CurrentFile, Date, DateTime, DeleteButton, DisabledDate,
    Display, Email, File, Files, FormConfig, FormField, Hidden, KeyValue, MarkedDate, Money,
    Number, Password, Radio, Radios, Recaptcha, Repeater, Section, Select, Step, Submit, Tags,
    Text, Textarea, Time, Toggle, Translatable, Wysiwyg,
};

pub fn scenario(name: &str) -> Option<FormConfig> {
    Some(match name {
        "everything" => everything(),
        "bare" => FormConfig::make([Text::make("title")]),
        "conditions" => conditions(),
        "dates" => dates(),
        "times" => times(),
        "selects" => selects(),
        "choices" => choices(),
        "tags" => tags(),
        "content" => content(),
        "sections" => sections(),
        "steps" => steps(),
        "files" => files(),
        "repeater" => repeater(),
        "rows" => rows(),
        "null_files" => null_files(),
        "loose_rows" => loose_rows(),
        "buttons" => buttons(),
        "recaptcha" => recaptcha(),
        "rules" => rules(),
        "get_query" => query_form("get", None),
        "get_query_opted_out" => query_form("GET", Some(false)),
        "post_query_ignored" => query_form("POST", None),
        "post_query_opted_in" => query_form("POST", Some(true)),
        _ => return None,
    })
}

pub fn rules() -> FormConfig {
    FormConfig::make([
        Text::make("day").rules(["nullable", "date"]),
        Text::make("starts_at").rules(["nullable", "date", "after:2026-12-07 12:00"]),
        Text::make("ends_at").rules(["nullable", "date", "after_or_equal:starts_at"]),
        Text::make("sizes").rules(["nullable", "array", "in:small,medium,large"]),
        Text::make("counts").rules(["nullable", "array", "in:1,2"]),
        Text::make("size").rules(["nullable", "in:small,medium,large"]),
        Text::make("kind").rules(["nullable"]),
        Text::make("express").rules(["nullable", "boolean"]),
        Text::make("weight").rules(["required_unless:kind,null,empty,none", "string"]),
        Text::make("courier").rules(["required_if:express,true", "string"]),
        Text::make("note").rules(["required_if:kind,full,1", "nullable", "string"]),
        Text::make("reason").rules(["required_unless:kind,null"]),
        Text::make("code").uppercase(true).charset("A-Z0-9"),
        Text::make("pin")
            .charset("a-z")
            .charset("0-9-")
            .rules(["nullable"]),
    ])
    .field(Email::make("mail").charset("a-z@."))
    .field(Text::make("handle").charset("a-z&&0-9/"))
    .field(Text::make("digits_only").charset("\\d"))
    .field(Text::make("postcode").rules(["nullable", "size:6"]))
    .field(Text::make("quantity").rules(["nullable", "integer", "size:12"]))
    .field(Text::make("ratio").rules(["nullable", "numeric", "size:1.5"]))
    .field(Text::make("pair").rules(["nullable", "array", "size:2"]))
    .field(Text::make("homepage").rules(["sometimes", "url"]))
    .field(Repeater::make("barrels").fields([
        Text::make("kind"),
        Text::make("weight").rules(["required_if:barrels.*.kind,full"]),
    ]))
    .field(Repeater::make("sites").fields([
        Text::make("address").rules(["nullable", "url"]),
        Text::make("feed").rules(["nullable", "url:https,ftp"]),
    ]))
    .field(Repeater::make("patterns").fields([
        Text::make("slug").rules(["nullable", "regex:/^[a-z0-9-]+$/"]),
        Text::make("reference").rules(["nullable", "regex:/^REF-\\d{4}$/i"]),
        Text::make("title").rules(["nullable", "not_regex:/<[^>]*>/"]),
        Text::make("word").rules(["nullable", "regex:~^\\w+$~u"]),
        Text::make("ascii_word").rules(["nullable", "regex:/^\\w+$/"]),
        Text::make("pair").rules(["nullable", "regex:/^(a|b),(c|d)$/"]),
        Text::make("digits").rules(["nullable", "regex:{^\\d{2,3}$}"]),
        Text::make("spaced").rules(["nullable", "regex:/^ [a-z]+ # letters\n \\s? \\d+ $/x"]),
        Text::make("bracket").rules(["nullable", "regex:/^[[a]+$/"]),
        Text::make("amp").rules(["nullable", "regex:/^[a&&b]+$/"]),
        Text::make("quoted").rules(["nullable", "regex:/^\\Q1+1\\E$/"]),
        Text::make("lines").rules(["nullable", "regex:/^b$/m"]),
        Text::make("anchored").rules(["nullable", "regex:/b/A"]),
        Text::make("commented").rules(["nullable", "regex:/^a(?#note)b$/"]),
        Text::make("year").rules(["nullable", "regex:/^(?'year'\\d{4})$/"]),
        Text::make("upto").rules(["nullable", "regex:/^a{,2}$/"]),
        Text::make("braces").rules(["nullable", "regex:/^a{x}$/"]),
        Text::make("boundary").rules(["nullable", "regex:/\\bcat\\b/"]),
        Text::make("posix").rules(["nullable", "regex:/^[[:alpha:]]+$/"]),
        Text::make("dot").rules(["nullable", "regex:/^.{3}$/u"]),
        Text::make("vertical").rules(["nullable", "regex:/^a\\vb$/"]),
        Text::make("horizontal").rules(["nullable", "regex:/^a\\hb$/u"]),
        Text::make("nonword").rules(["nullable", "regex:/^[^\\W\\d]+$/"]),
        Text::make("end").rules(["nullable", "regex:/^a\\Z/"]),
        Text::make("inline").rules(["nullable", "regex:/^(?i)abc$/"]),
        Text::make("hex").rules(["nullable", "regex:/^\\x{e9}$/u"]),
        Text::make("nondigit").rules(["nullable", "regex:/^\\D+$/"]),
        Text::make("dash").rules(["nullable", "regex:/^[\\d-]+$/"]),
        Text::make("dollar").rules(["nullable", "regex:/^[$]+$/"]),
        Text::make("upper").rules(["nullable", "regex:/^\\p{Lu}+$/u"]),
        Text::make("letters").rules(["nullable", "regex:/^[[:alpha:][:digit:]]+$/u"]),
        Text::make("not_letters").rules(["nullable", "regex:/^[[:^alpha:]]+$/u"]),
        Text::make("dashes").rules(["nullable", "regex:/^[--a]+$/"]),
        Text::make("ascii_alpha").rules(["nullable", "regex:/^[[:alpha:]]+$/"]),
        Text::make("range_dash").rules(["nullable", "regex:/^[a-z-\\d]+$/"]),
        Text::make("leading_bracket").rules(["nullable", "regex:/^[]-a]+$/"]),
    ]))
}

pub fn checkout() -> FormConfig {
    FormConfig::new()
        .field(Text::make("action").rules(["required", "in:rebook,return,split"]))
        .field(
            Text::make("destination")
                .when("action", json!(["rebook", "split"]))
                .rules(["required", "string"]),
        )
        .field(
            Text::make("district")
                .when("destination", "Paris, France")
                .required(true),
        )
        .field(Checkbox::make("express").label("Express"))
        .field(
            Text::make("courier")
                .label("Courier")
                .when("express", true)
                .required(true),
        )
        .field(
            Number::make("quantity")
                .label("Quantity")
                .rules(["required", "integer"])
                .min_value(1)
                .max_value(10),
        )
        .field(
            Number::make("weight")
                .rules(["nullable", "numeric"])
                .max_value(99.5),
        )
        .field(
            Text::make("code")
                .uppercase(true)
                .rules(["alpha_num"])
                .max_length(4),
        )
        .field(
            Email::make("contact.email")
                .label("Contact email")
                .rules(["nullable", "email"]),
        )
        .field(
            Password::make("secret")
                .rules(["nullable"])
                .min_length(8)
                .removable(true),
        )
        .field(Toggle::make("agree").rules(["accepted"]))
        .labels_as_attributes(true)
        .error_bag("checkout")
}

pub fn everything() -> FormConfig {
    FormConfig::new()
        .field(
            Text::make("title")
                .label("Title")
                .placeholder("Your title")
                .help("Use <b>bold</b> & \"quotes\"")
                .default("Untitled")
                .class("col-a")
                .input_class("input-a")
                .column_span(2)
                .required(true)
                .rules(["string", "nullable"])
                .max_length(120)
                .min_length(3)
                .prepend("@")
                .append(".nl")
                .tooltip("Shown on the page")
                .autocomplete(true)
                .uppercase(true)
                .suggestions(["alpha", "beta", "alpha", "", "3"])
                .theme([("label", "font-bold")])
                .theme([("help", "italic"), ("label", "font-black")])
                .attributes([("data-test", json!("title")), ("spellcheck", json!(false))]),
        )
        .field(Text::make("kind").input_type("email").input_type("unknown"))
        .field(Text::make("secret_text").password())
        .field(Text::make("contact").email().wrapper_class("wrapper-b"))
        .field(
            Text::make("nickname")
                .help_text("a < b")
                .hide_label(true)
                .hide_label(false)
                .disabled(true)
                .readonly(true)
                .disabled(false)
                .readonly(false)
                .column_span_full()
                .column_width("8rem")
                .autocomplete("nickname")
                .tooltip(json!({ "text": "Tip", "icon": "info" }))
                .uppercase(true)
                .uppercase(false)
                .suggestions(Vec::<String>::new())
                .theme(Vec::<(String, String)>::new()),
        )
        .field(
            Text::make("handle")
                .hide_label(true)
                .mark_required(true)
                .help_text("plain")
                .help("<i>html</i>"),
        )
        .field(Text::make("user.name").label("User name"))
        .field(Textarea::make("bio").rows(0).help_html("<em>raw</em>"))
        .field(
            Email::make("email")
                .required(true)
                .max_length(255)
                .mark_required(false)
                .default(Value::Null),
        )
        .field(
            Password::make("password")
                .stored(true)
                .removable(true)
                .autocomplete(false)
                .min_length(8),
        )
        .field(Password::make("pin").remove_flag("clear_pin").stored(false))
        .field(
            Hidden::make("token")
                .default("abc")
                .attributes([("data-hidden", true)]),
        )
        .field(
            Number::make("age")
                .min_value(18)
                .max_value(120.5)
                .step(0.5)
                .stepper(true)
                .prepend("€")
                .mark_required(true)
                .default(30)
                .column_span(30),
        )
        .field(
            Number::make("stock")
                .unsigned()
                .step("any")
                .stepper(false)
                .attributes([("decrementLabel", "Less")])
                .column_span(0)
                .required(false),
        )
        .field(
            Checkbox::make("terms")
                .checkbox_label("I agree")
                .checked(true)
                .required(true)
                .value("yes")
                .false_value("no"),
        )
        .field(
            Checkbox::make("news")
                .checked(false)
                .value(1)
                .false_value(0),
        )
        .field(
            Toggle::make("active")
                .on(true)
                .value(true)
                .false_value(false),
        )
        .field(
            Toggle::make("paused")
                .on(false)
                .default(json!({ "a": [], "b": 1 })),
        )
        .field(Color::make("colour").default("#ff0000"))
        .id("everything")
        .action("/everything")
        .method("PUT")
        .class("space-y-6")
        .locale("nl")
        .reset_on_success(true)
        .submit_on_change(true)
        .validate_steps(true)
        .step_param("stap")
        .error_bag("profile")
        .columns(9)
        .fill(json!({
            "title": "Hello",
            "settings": {},
            "user": {
                "name": "Ada",
                "roles": ["admin"],
            },
        }))
}

pub fn conditions() -> FormConfig {
    FormConfig::make([
        Text::make("country"),
        Text::make("region").when("country", "nl"),
        Text::make("city").when("region", json!(["north", "south"])),
        Text::make("street").when("city", json!([true, null, 3, 1.5, "x", "1", false])),
        Text::make("first").when("second", true),
        Text::make("second").when("first", false),
        Text::make("raw").condition("form.country === \"nl\""),
        Text::make("swapped")
            .condition("form.a")
            .when("country", "be"),
        Text::make("replaced")
            .when("country", "be")
            .condition("form.x"),
        Text::make("dup").when("country", "nl"),
        Text::make("dup").when("country", "be"),
        Text::make("after_dup").when("dup", "yes"),
        Text::make("loop").when("loop", 1),
        Text::make("quoted").when("say \"hi\"/now", "é"),
    ])
    .columns(20)
}

fn query_form(method: &str, fill_from_query: Option<bool>) -> FormConfig {
    let form = FormConfig::new()
        .field(Text::make("title"))
        .field(Text::make("tags"))
        .field(Text::make("user.name"))
        .field(Text::make("user_name"))
        .field(Number::make("count"))
        .field(Text::make("missing"))
        .method(method)
        .classes(["a", "b"])
        .columns(0)
        .step_param("")
        .error_bag("")
        .fill(json!({
            "title": "Saved",
            "user": { "name": "Ada" },
        }));

    match fill_from_query {
        Some(fill) => form.fill_from_query(fill),
        None => form,
    }
}

pub fn dates() -> FormConfig {
    FormConfig::make([
        Date::make("published_on")
            .label("Published on")
            .required(true)
            .min_date("2026-10-01")
            .max_date("2026-10-31")
            .validate_bounds(true)
            .disabled_weekdays([6, 0, 0, 9, -1])
            .disabled_dates([
                DisabledDate::from("2026-10-14"),
                DisabledDate::from(date(2026, 12, 31)),
                DisabledDate::between("2026-10-20", "2026-10-22"),
            ])
            .disabled_dates([
                DisabledDate::starting("2027-06-01"),
                DisabledDate::until("2020-01-01 10:00"),
            ])
            .week_starts_on(5)
            .week_numbers(true)
            .format("d-m-Y")
            .locale("nl"),
        Date::make("period")
            .range(true)
            .touch_picker(true)
            .disabled_weekdays([0])
            .marked_dates([
                MarkedDate::from("2026-12-25 10:00"),
                MarkedDate::from(date(2026, 12, 31)),
                MarkedDate::between("2026-07-20", "2026-08-02")
                    .variant("muted")
                    .label("Requested"),
                MarkedDate::from("2027-01-04").label(""),
            ])
            .marked_dates_url("/leave/marked"),
    ])
    .field(
        DateTime::make("starts_at")
            .timezone("Europe/Amsterdam")
            .min_date("2026-10-12 09:00")
            .validate_bounds(true)
            .touch_picker(true)
            .rules(["required"])
            .minute_step(90)
            .hours(20, 30)
            .week_starts_on(1),
    )
    .field(
        Date::make("ends_on")
            .enable_time(true)
            .enable_time(false)
            .range(true)
            .range(false)
            .touch_picker(true)
            .touch_picker(false)
            .marked_dates_url("/x")
            .marked_dates_url("")
            .week_numbers(true)
            .week_numbers(false)
            .min_date("today")
            .validate_bounds(true)
            .minute_step(0)
            .hours(-5, 3)
            .clearable(true),
    )
    .field(DateTime::make("meeting_at").label("Meeting"))
    .field(DateTime::make("date_only_at").enable_time(false))
    .field(Date::make("plain_on").max_date("2026-10-31"))
    .field(
        DateTime::make("dst_at")
            .timezone("Europe/Amsterdam")
            .min_date("2026-10-25 02:30")
            .validate_bounds(true),
    )
    .field(DateTime::make("dst_gap_at").timezone("Europe/Amsterdam"))
    .field(
        DateTime::make("loose_bound_at")
            .min_date("2026-10-12 9:00")
            .validate_bounds(true),
    )
    .field(
        DateTime::make("browser_at")
            .min_date("2026-10-12 09:00")
            .validate_bounds(true),
    )
    .field(
        Date::make("returns_on")
            .min_date("2026-10-05")
            .min_date_from("plain_on")
            .max_date("2026-10-31")
            .max_date_from("meeting_at")
            .validate_bounds(true),
    )
}

pub fn times() -> FormConfig {
    FormConfig::make([
        Time::make("at"),
        Time::make("opens_at")
            .label("Opens at")
            .step(30)
            .min("08:00")
            .max("18:00"),
        Time::make("closes_at")
            .required(true)
            .step(0)
            .clearable(true),
        Time::make("lunch_at")
            .rules(["nullable"])
            .step(1000)
            .clearable(false),
        Time::make("after_open").rules(["after:opens_at"]),
        Time::make("late_at").max("24:00"),
        Time::make("shift_at")
            .min("09:00")
            .max("17:00")
            .min("08:00")
            .max("18:00"),
    ])
}

pub fn selects() -> FormConfig {
    FormConfig::make([
        Select::make("country")
            .label("Country")
            .options(json!({ "nl": "Netherlands", "be": "Belgium" }))
            .clearable(true)
            .searchable(true)
            .required(true),
        Select::make("size")
            .options(["S", "M", "L"])
            .multiple(true)
            .multiple(false)
            .clearable(false)
            .unique_in_repeater(true)
            .unique_in_repeater(false),
        Select::make("renter_id")
            .options(json!({ "12": "Anna", "3": "Bram", "x": "Cor" }))
            .option_label("full_name")
            .option_value("uuid"),
        Select::make("indexed").options(json!({ "0": "Zero", "1": "One" })),
        Select::make("post_id").label("Post").option_groups(json!({
            "Costs": { "7": "Rent", "2": "Energy" },
            "Income": [
                { "id": 9, "name": "Bar" },
                { "id": 4, "name": "Old bar", "disabled": true },
            ],
            "3": ["Lone", null, true, 1.5],
        })),
        Select::make("unit").options(json!([
            { "value": "hall", "label": "Hall" },
            Select::separator(),
            { "value": "attic", "label": "Attic", "disabled": true },
            { "id": 5, "name": "Cellar", "disabled": true },
            { "id": null, "value": 6, "disabled": 1 },
            { "id": 7, "name": "Garage", "disabled": true, "separator": true },
            { "name": "Shed", "disabled": true },
        ])),
        Select::make("unit_map").options(json!({
            "1": "Hall",
            "2": { "label": "Attic", "disabled": true },
            "3": { "label": "Loft", "disabled": "0" },
        })),
        Select::make("direction").options(json!({ "expense": "Expense", "income": "Income" })),
        Select::make("reason")
            .when("direction", "expense")
            .options(["Rent", "Energy"]),
        Select::make("category")
            .label("Category")
            .options(json!([{ "id": "2", "name": "Energy", "disabled": true }]))
            .options_for(
                "direction",
                json!({
                    "expense": { "7": "Rent", "2": "Energy" },
                    "income": [
                        { "id": 9, "name": "Bar", "code": "8010" },
                        { "id": 4, "name": "Old bar", "disabled": true },
                        Select::separator(),
                    ],
                    "empty": [],
                }),
            )
            .option_code("code")
            .required(true),
        Select::make("plan").options_for(
            "member",
            json!({
                "1": { "member": "Member price" },
                "0": { "guest": "Guest price" },
            }),
        ),
        Select::make("tier")
            .options_for("level", json!([["bronze"], ["silver", "gold"]]))
            .option_value("value")
            .option_label("label"),
        Select::make("labels").multiple(true).options_for(
            "direction",
            json!({ "income": { "9": "Bar", "4": "Rent" } }),
        ),
        Select::make("accessor")
            .options(json!({ "1": "Alice" }))
            .search_url("/accessors")
            .min_search_length(0)
            .selected_with_code(8010, "", "8010"),
        Select::make("owner")
            .search_url("/owners")
            .selected("user:5", "Jane")
            .selected(Value::Null, "Ignored")
            .search_url("")
            .selected(7, "")
            .selected_with_code("x", "X", ""),
        Select::make("styled")
            .attributes([
                ("searchPlaceholder", json!("Filter...")),
                ("clearLabel", json!("Clear it")),
            ])
            .clearable(true)
            .option_code("number")
            .option_code(""),
        Select::make("grade").options_for(
            "metal",
            json!({
                "rows": [
                    { "value": "gold", "label": "Gold" },
                    { "value": "silver", "label": "Silver", "disabled": true },
                ],
                "keyed": {
                    "7": { "name": "Gold" },
                    "8": { "value": "silver", "name": "Silver" },
                    "break": { "separator": true },
                },
            }),
        ),
        Select::make("alloy").option_groups(json!({
            "Metals": {
                "7": { "name": "Gold" },
                "8": { "value": "silver", "name": "Silver" },
                "break": { "separator": true },
            },
        })),
    ])
}

pub fn choices() -> FormConfig {
    FormConfig::make([
        FormField::from(
            Radio::make("plan")
                .value("starter")
                .label("Starter")
                .inline(true)
                .help("A <b>hint</b>"),
        ),
        FormField::from(Text::make("between").label("Between")),
        FormField::from(
            Radio::make("plan")
                .value("pro")
                .label("Pro")
                .disabled(true)
                .description("Monthly")
                .link("/plans/pro", "Details")
                .open_links_in_new_tab(true)
                .tiles(true),
        ),
        FormField::from(
            Radio::make("plan")
                .value("evil")
                .link("javascript:alert(1)", "Bad")
                .link_target("_self"),
        ),
        FormField::from(
            Radio::make("unit")
                .label("Unit")
                .options(json!([
                    {
                        "value": 1,
                        "label": "Hall",
                        "description": "Ground floor",
                        "href": "/units/1",
                        "linkLabel": "Move",
                        "help": null,
                        "extra": "dropped",
                    },
                    {
                        "value": 2,
                        "label": "Attic",
                        "href": " JavaScript:alert(1)",
                        "linkLabel": "Bad",
                        "target": "_self",
                    },
                    { "value": 3, "label": null, "disabled": false },
                    { "label": "No value" },
                    "loose",
                    5,
                    true,
                    null,
                    ["nested"],
                ]))
                .tiles(true)
                .open_links_in_new_tab(true)
                .required(true),
        ),
        FormField::from(
            Radios::make("kind")
                .label("Kind")
                .options(json!({ "a": "A", "b": "B" }))
                .inline(true),
        ),
        FormField::from(Radio::make("keyed").options(json!({
            "hall": { "label": "Hall", "href": "https://example.com/hall", "linkLabel": "View" },
            "attic": "Attic",
            "12": { "value": "override" },
            "13": ["x"],
            "14": 7.5,
        }))),
        FormField::from(
            Radio::make("linked")
                .link("data:text/html,x", "Bad")
                .link_target("_blank")
                .options(["a", "b"]),
        ),
        FormField::from(
            Radio::make("mail")
                .link("mailto:info@example.com", "Mail")
                .open_links_in_new_tab(true),
        ),
        FormField::from(Radio::make("flag").value(false).label("Off")),
        FormField::from(Radio::make("flag").value(true).inline(false)),
        FormField::from(
            Radio::make("seat")
                .value("window")
                .label("Window")
                .attributes([("disabled", false)]),
        ),
        FormField::from(
            Radio::make("seat")
                .value("aisle")
                .label("Aisle")
                .attributes([("disabled", 0)]),
        ),
        FormField::from(
            Radio::make("seat")
                .value("wing")
                .label("Wing")
                .attributes([("disabled", "yes")]),
        ),
        FormField::from(
            Checkboxes::make("perms")
                .label("Permissions")
                .options(json!({ "read": "Read", "write": "Write" }))
                .buttons(true)
                .inline(true)
                .columns([("name", "Name"), ("scope", "Scope")])
                .select_all(true)
                .option_label("title")
                .option_value("key")
                .searchable(false)
                .required(true),
        ),
        FormField::from(
            Checkboxes::make("extras")
                .options(["a", "b"])
                .buttons(false)
                .columns([("x", "X")])
                .columns(Vec::<(String, String)>::new())
                .select_all(true)
                .select_all(false),
        ),
    ])
}

pub fn tags() -> FormConfig {
    FormConfig::make([
        FormField::from(
            Tags::make("to")
                .label("To")
                .emails(true)
                .suggestions("/addresses")
                .max(5)
                .required(true),
        ),
        FormField::from(
            Tags::make("labels")
                .emails(true)
                .emails(false)
                .suggestions("/labels")
                .suggestions(""),
        ),
        FormField::from(Tags::make("single").max(0).rules(["nullable"])),
        FormField::from(Tags::make("contact.cc").label("Cc").emails(true)),
        FormField::from(
            KeyValue::make("meta")
                .label("Meta")
                .key_label("Key")
                .value_label("Value")
                .key_placeholder("name")
                .value_placeholder("value")
                .masked_value_placeholder("••••")
                .add_action_label("Add row")
                .editable_keys(false)
                .editable_values(true)
                .addable(false)
                .deletable(false)
                .reorderable(true)
                .readonly_value_keys(["locked"])
                .required(true),
        ),
        FormField::from(KeyValue::make("secrets").masked_key_pattern("apikey|token")),
        FormField::from(KeyValue::make("plain").rules(["nullable"])),
    ])
}

pub fn content() -> FormConfig {
    FormConfig::make([
        FormField::from(
            Money::make("price_cents")
                .label("Price")
                .currency("usd")
                .locale("en-US")
                .min_value(0.5)
                .max_value(1000)
                .required(true),
        ),
        FormField::from(Money::make("fee_cents").label("Fee").max_value(12.5)),
        FormField::from(Money::make("yen").currency("JPY").max_value(5000)),
        FormField::from(
            Money::make("dinar")
                .label("Dinar")
                .currency("KWD")
                .locale("nl")
                .min_value(-2.5),
        ),
        FormField::from(
            Money::make("precise")
                .max_value(1.23456)
                .decimals(4)
                .currency("EUR")
                .unsigned(),
        ),
        FormField::from(
            Money::make("pounds")
                .label("Pounds")
                .currency("GBP")
                .locale("en_GB")
                .max_value(5),
        ),
        FormField::from(Money::make("blank_locale").locale("nl").locale("")),
        FormField::from(Money::make("late_yen").max_value(5).currency("JPY")),
        FormField::from(Money::make("inward_cents").min_value(0.29).max_value(1.005)),
        FormField::from(
            Money::make("inward_yen")
                .currency("JPY")
                .min_value(5.5)
                .max_value(19.99),
        ),
        FormField::from(Money::make("odd_locale").locale("xx").max_value(1000)),
        FormField::from(Checkbox::make("translated").label("Translated")),
        FormField::from(
            Translatable::make("title")
                .label("Title")
                .locales(["en", "nl", "en"])
                .locale_labels([("nl", "Nederlands")])
                .locale_labels([("en", "English"), ("nl", "Dutch")])
                .default_locale("nl")
                .field(Text::make("").max_length(80).placeholder("Title"))
                .required(true),
        ),
        FormField::from(
            Translatable::make("summary")
                .locales(["en", "nl", "de", "pt_BR", "xx", "xx_YY"])
                .required_locales(["de", "nl", "fr"])
                .field(Textarea::make("").rows(3))
                .stacked(true)
                .when("translated", true),
        ),
        FormField::from(
            Translatable::make("slug")
                .label("Slug")
                .locales(["en", "nl"])
                .field(Text::make("").required(true))
                .stacked(false),
        ),
        FormField::from(
            Translatable::make("amounts")
                .locales(["en", "nl"])
                .field(Money::make("").max_value(10)),
        ),
        FormField::from(Translatable::make("body").label("Body").mark_required(true)),
        FormField::from(Wysiwyg::make("message").label("Message").required(true)),
        FormField::from(Wysiwyg::make("notes").editor("trix")),
        FormField::from(Wysiwyg::make("draft").editor("quill")),
        FormField::from(
            Wysiwyg::make("styled")
                .options(json!({ "theme": "bubble", "modules": {} }))
                .editor("quill"),
        ),
        FormField::from(Wysiwyg::make("mail").profile("email")),
        FormField::from(
            Wysiwyg::make("mail_styled")
                .profile("email")
                .options(json!({ "theme": "bubble" })),
        ),
        FormField::from(
            Display::make("total")
                .label("Total")
                .content("<b>12</b>")
                .expression("form.price_cents / 100")
                .required(true)
                .mark_required(true)
                .when("translated", true),
        ),
        FormField::from(
            Display::make("ratio")
                .content(1.5)
                .content(Value::Null)
                .content(2.5),
        ),
        FormField::from(Display::make("data").content(7)),
    ])
}

pub fn sections() -> FormConfig {
    FormConfig::new()
        .field(
            Radio::make("action")
                .options(json!({ "rebook": "Rebook", "return": "Return" }))
                .required(true),
        )
        .field(Checkbox::make("express").label("Express"))
        .field(
            Section::make("")
                .title("Contact")
                .description("How we <reach> you")
                .columns(3)
                .field(
                    Text::make("email")
                        .label("E-mail")
                        .required(true)
                        .column_span(2),
                )
                .field(Text::make("phone"))
                .field(
                    Section::make("address")
                        .columns(1)
                        .description_html("<b>Where</b>")
                        .field(Text::make("city").label("City").required(true))
                        .field(Text::make("database_credentials.host")),
                ),
        )
        .field(
            Section::make("rebooking")
                .when("action", "rebook")
                .label("Rebooking")
                .class("border")
                .rules(["required"])
                .mark_required(true)
                .field(
                    Section::make("")
                        .when("express", true)
                        .field(Text::make("courier").when("express", true).required(true)),
                )
                .field(
                    Text::make("reason")
                        .label("Reason")
                        .required(true)
                        .rules(["string", "max:20"]),
                )
                .field(Radio::make("plan").value("starter").label("Starter"))
                .field(Radio::make("plan").value("pro").label("Pro").required(true))
                .field(Tags::make("cc").label("CC").emails(true))
                .field(Display::make("note").content("Rebooking costs extra")),
        )
        .field(
            Text::make("tracking")
                .when("courier", "other")
                .required(true),
        )
        .field(
            Text::make("after_reason")
                .when("reason", "late")
                .required(true),
        )
        .field(Section::make("empty").columns(20))
        .fill(json!({ "database_credentials": { "host": "db.internal" } }))
}

pub fn steps() -> FormConfig {
    FormConfig::new()
        .field(
            Step::make("when")
                .title("When")
                .description("Pick a date")
                .field(Text::make("date").label("Date").required(true))
                .field(
                    Radio::make("kind")
                        .options(json!({ "day": "Day", "week": "Week" }))
                        .required(true),
                ),
        )
        .field(
            Step::make("who").title("Who").field(
                Section::make("")
                    .columns(2)
                    .field(Text::make("name").label("Name").required(true))
                    .field(
                        Email::make("email")
                            .label("E-mail")
                            .rules(["required", "email"]),
                    ),
            ),
        )
        .field(
            Step::make("extra").when("kind", "week").field(
                Number::make("nights")
                    .label("Nights")
                    .required(true)
                    .min_value(1),
            ),
        )
        .field(Step::make("").field(Text::make("notes")))
        .validate_steps(true)
        .step_param("step")
        .fill_from_query(true)
}

pub fn files() -> FormConfig {
    FormConfig::make([
        FormField::from(
            File::make("avatar")
                .label("Avatar")
                .accept(["image/png", "image/jpeg"])
                .current("https://cdn.test/avatars/jane.jpg?v=2")
                .preview(false)
                .removable(true),
        ),
        File::make("contract")
            .current_as("/files/a.pdf", "Contract.pdf")
            .multiple(true)
            .rules(["nullable", "file", "max:2048"])
            .into(),
        File::make("unsafe").current("javascript:alert(1)").into(),
        File::make("image_data")
            .current("DATA:IMAGE/png;base64,AAAA")
            .into(),
        File::make("svg_data")
            .current("data:image/svg+xml;base64,PHN2Zz4=")
            .into(),
        File::make("cleared")
            .current("/files/b.pdf")
            .current("")
            .into(),
        Files::make("attachments")
            .label("Attachments")
            .current_files([
                CurrentFile::new()
                    .key(0)
                    .name("offerte.pdf")
                    .size(81234)
                    .url("https://cdn.test/files/offerte.pdf"),
                CurrentFile::new()
                    .key("logo")
                    .url("https://cdn.test/files/logo.png?v=3"),
                CurrentFile::new()
                    .name("script.pdf")
                    .url("javascript:alert(1)"),
                CurrentFile::new().url("data:image/png;base64,AAAA"),
                CurrentFile::new()
                    .name("logo.svg")
                    .url("data:image/svg+xml;base64,PHN2Zz4="),
                CurrentFile::new().size(12),
            ])
            .removable(true)
            .rules(["nullable", "array", "max:3"])
            .file_rules(["file", "max:10", "mimes:pdf|extensions:pdf"])
            .into(),
        Files::make("photos")
            .current("/files/b.jpg")
            .remove_flag("drop_photos")
            .accept(["image/*"])
            .into(),
        Files::make("none")
            .current_files([])
            .file_rules(["image"])
            .into(),
        Files::make("switched")
            .current_files([CurrentFile::new().key("a").name("a.pdf")])
            .current("/files/c.pdf")
            .into(),
        Files::make("scans")
            .file_rules(["file", "max:10"])
            .accept(["image/png"])
            .accept(["application/pdf"])
            .into(),
        File::make("gallery")
            .accept(["image/png"])
            .multiple(true)
            .into(),
        File::make("doc").rules(["max:10"]).into(),
        File::make("signed")
            .required(true)
            .accept(["application/pdf"])
            .into(),
    ])
}

pub fn repeater() -> FormConfig {
    FormConfig::new()
        .field(Text::make("title").label("Title").required(true))
        .field(
            Repeater::make("barrels")
                .label("Barrels")
                .add_action_label("Add barrel")
                .item_label("Barrel")
                .table(true)
                .inline(false)
                .min(1)
                .max(3)
                .addable(false)
                .deletable(true)
                .reorderable(true)
                .rules(["required", "max:3"])
                .fields([
                    FormField::from(
                        Text::make("kind")
                            .label("Kind")
                            .rules(["required"])
                            .column_width("8rem"),
                    ),
                    Text::make("seal").when("kind", "full").into(),
                    Text::make("seal_number")
                        .when("seal", "yes")
                        .rules(["required"])
                        .into(),
                    Number::make("weight")
                        .when("kind", "full")
                        .rules(["required", "numeric"])
                        .into(),
                    Tags::make("labels").label("Labels").into(),
                    Text::make("code")
                        .uppercase(true)
                        .rules(["nullable", "string"])
                        .into(),
                    Text::make("note").into(),
                    Select::make("country")
                        .options(json!({ "nl": "Netherlands", "be": "Belgium" }))
                        .unique_in_repeater(true)
                        .into(),
                    Select::make("city")
                        .options_for(
                            "country",
                            json!({ "nl": { "ams": "Amsterdam" }, "be": { "bru": "Brussels" } }),
                        )
                        .into(),
                    File::make("photo")
                        .removable(true)
                        .accept(["image/png"])
                        .into(),
                    Repeater::make("lots")
                        .fields([
                            FormField::from(Text::make("kind")),
                            Text::make("weight")
                                .when("kind", "full")
                                .rules(["required"])
                                .into(),
                        ])
                        .into(),
                    Section::make("")
                        .field(Text::make("in_section").required(true))
                        .into(),
                    Display::make("hint").content("Weigh full barrels").into(),
                ]),
        )
        .field(Checkbox::make("extra").label("Extra"))
        .field(
            Repeater::make("extras")
                .when("extra", true)
                .field(Text::make("name").required(true)),
        )
        .field(Repeater::make("plain"))
}

pub fn rows() -> FormConfig {
    FormConfig::new()
        .field(
            Repeater::make("rows")
                .label("Rows")
                .min(1)
                .max(3)
                .min(2)
                .fields([
                    FormField::from(Text::make("name").label("Name").required(true)),
                    Text::make("note").into(),
                    Section::make("")
                        .title("Contact")
                        .fields([
                            FormField::from(
                                Text::make("channel")
                                    .label("Channel")
                                    .rules(["required", "string"]),
                            ),
                            Text::make("phone")
                                .label("Phone")
                                .required(true)
                                .when("channel", "phone")
                                .into(),
                            Section::make("")
                                .fields([
                                    FormField::from(Money::make("price").label("Price")),
                                    Tags::make("labels").label("Labels").into(),
                                ])
                                .into(),
                        ])
                        .into(),
                    DateTime::make("starts_at")
                        .label("Starts at")
                        .timezone("Europe/Amsterdam")
                        .into(),
                    Date::make("ends_on")
                        .label("Ends on")
                        .min_date_from("starts_at")
                        .validate_bounds(true)
                        .into(),
                    File::make("photo")
                        .label("Photo")
                        .accept(["image/png"])
                        .into(),
                    Translatable::make("title")
                        .label("Title")
                        .locales(["en", "nl"])
                        .into(),
                    Repeater::make("parts")
                        .label("Parts")
                        .max(2)
                        .fields([
                            FormField::from(Text::make("part").label("Part").required(true)),
                            Money::make("cost").into(),
                        ])
                        .into(),
                    Display::make("hint").content("Hint").into(),
                ]),
        )
        .field(Repeater::make("plain").required(true).max(2))
}

pub fn null_files() -> FormConfig {
    FormConfig::make([
        FormField::from(Files::make("evidence").required(true).file_rules(["file"])),
        Files::make("bundle")
            .rules(["array"])
            .file_rules(["file"])
            .into(),
    ])
}

pub fn loose_rows() -> FormConfig {
    FormConfig::new().field(
        Repeater::make("rows").fields([
            FormField::from(Text::make("name")),
            Text::make("kind").into(),
            File::make("photo")
                .accept(["image/png"])
                .when("kind", "photo")
                .into(),
            Money::make("price").into(),
        ]),
    )
}

pub fn buttons() -> FormConfig {
    FormConfig::new()
        .field(Text::make("kind"))
        .field(Button::make().label("Do it").variant("secondary"))
        .field(
            Button::named("archive")
                .label("Archive")
                .icon("archive")
                .confirm_title("Sure?")
                .confirm_message("No undo")
                .delete_url("/items/1")
                .aria_label("Archive item"),
        )
        .field(
            Button::named("make_rows")
                .label("Rows")
                .emit("make-rows")
                .label_expression("form.kind + ' rows'")
                .disabled_if("!form.kind")
                .when("kind", "rows")
                .attributes([("variant", "ghost"), ("data-test", "rows")]),
        )
        .field(
            Button::named("confirm")
                .required(true)
                .label_html("<b>Confirm</b>")
                .label("Confirm plain")
                .cancel_label("Back"),
        )
        .field(
            Button::named("zero")
                .variant("0")
                .cancel_label("")
                .confirm_title("")
                .icon(""),
        )
        .field(Submit::make())
        .field(
            Submit::named("publish")
                .label_html(r#"<svg class="icon"></svg> <b>Publish</b>"#)
                .class("ml-auto"),
        )
        .field(
            Submit::named("add")
                .label_html("<svg></svg>")
                .aria_label("Add")
                .icon("plus"),
        )
        .field(Submit::named("plain_save").icon(""))
        .field(DeleteButton::make())
        .field(
            DeleteButton::named("remove")
                .label("Remove")
                .delete_url("/items/2")
                .confirm_title("Remove it?")
                .icon("trash-2")
                .variant("destructive")
                .disabled(true),
        )
        .field(
            Button::named("unsafe")
                .label("Unsafe")
                .delete_url("javascript:alert(1)"),
        )
        .field(DeleteButton::named("scheme").delete_url(" java\tscript:alert(1)"))
        .field(Submit::named("tel").delete_url("tel:+31101234567"))
}

pub fn recaptcha() -> FormConfig {
    FormConfig::new()
        .field(Text::make("name").required(true))
        .field(Recaptcha::make())
        .field(
            Recaptcha::named("captcha")
                .label("Captcha")
                .action("contact")
                .min_score(0.7)
                .site_key("own-key")
                .required(true)
                .rules(["string"])
                .when("name", "Ada"),
        )
        .field(Text::make("check").rules(["nullable", "recaptcha:,0.95x"]))
        .field(Submit::make())
}

pub fn recaptcha_answer(token: &Value) -> FakeHandler {
    let answer = match token.as_str().unwrap_or_default() {
        "good-submit" => json!({ "success": true, "action": "submit", "score": 0.9 }),
        "good-contact" => json!({ "success": true, "action": "contact", "score": 0.9 }),
        "low-contact" => json!({ "success": true, "action": "contact", "score": 0.6 }),
        "edge" => json!({ "success": true, "action": "submit", "score": 0.5 }),
        "high" => json!({ "success": true, "action": "other", "score": 0.99 }),
        "string-score" => json!({ "success": true, "action": "submit", "score": "0.9" }),
        "no-score" => json!({ "success": true, "action": "submit" }),
        "truthy" => json!({ "success": 1, "action": "submit", "score": 1 }),
        "no-success" => json!({ "action": "submit", "score": 0.9 }),
        "string-success" => json!({ "success": "true", "action": "submit", "score": 0.9 }),
        "json-list" => json!([true]),
        "json-string" => json!("success"),
        "server-error" => {
            return client::response()
                .status(500)
                .json(json!({ "success": true, "action": "submit", "score": 0.9 }))
                .into();
        }
        "not-json" => return client::response().body("<html>").into(),
        "offline" => return client::failed_connection(),
        _ => json!({ "success": false }),
    };

    client::response().json(answer).into()
}
