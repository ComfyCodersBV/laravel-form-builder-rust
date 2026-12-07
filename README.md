# tranquil-tools-form-builder

A [Laravel Rust](https://laravel.com/rust/docs) port of [`tranquil-tools/laravel-form-builder`](https://github.com/ComfyCodersBV/laravel-form-builder). Define a form in Rust: its fields, their options and the form options. The crate turns it into the same Inertia props as the PHP package, so the unchanged Vue renderer [`laravel-vue-form-builder`](https://github.com/ComfyCodersBV/laravel-vue-form-builder) displays it.

The documentation is on [docs.comfycoders.nl](https://docs.comfycoders.nl/laravel-crud-builder-rust/v1/form-builder/index).

## Installation

```shell
cargo add tranquil-tools-form-builder
```

Your application enables the database driver of `laravel-rust`, so no feature is needed there. Only to build the crate on its own, add one: `cargo add tranquil-tools-form-builder --features sqlite`, or `mysql` or `postgres`.

The crate depends on `laravel-rust` 0.1.5 exactly.

Register the provider. Its options replace the `form-builder` config of the PHP package:

```rust
use serde_json::json;
use tranquil_tools_form_builder::FormBuilderServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(
        FormBuilderServiceProvider::new()
            .theme("label", "text-sm font-medium")
            .required_indicator(true)
            .locale("nl")
            .labels_as_attributes(false)
            .timezone("Europe/Amsterdam")
            .date_display_format("DD-MM-YYYY")
            .week_starts_on(1)
            .masked_key_pattern("password|secret|token")
            .money_currency("EUR")
            .translatable_locales(["nl", "en"])
            .translatable_locale_names([("nl", "Nederlands")])
            .wysiwyg_editor("quill")
            .wysiwyg_editor_options("quill", json!({ "theme": "snow" }))
            .wysiwyg_profile("email", ["bold", "italic", "link"])
            .submit_icon("save")
            .recaptcha_default_action("submit")
            .recaptcha_default_score(0.5),
    );
});
```

- `theme(key, classes)` sets a key of `form-builder.theme`. An empty text leaves the key out, so the renderer keeps its own default. The keys are sent in the order you set them.
- `required_indicator(bool)` is `form-builder.required_indicator`, `true` by default.
- `locale` is the application locale, `en` by default. A form sends it as `locale` unless it sets its own, and the number field translates its step labels to it.
- `labels_as_attributes(bool)` is `form-builder.validation.label_attributes`, `false` by default. A form's own `labels_as_attributes` wins.
- `timezone` is the application timezone, `app.timezone` in PHP, `UTC` by default. Date fields send it as `serverTimezone`, and validation reads dates in it. A name that is not an IANA timezone makes `render`, `props` and `validate` of a form with a date, date time or time field fail with `Error::Definition`, and so does a `date_timezone` other than an IANA name or `Date::BROWSER_TIMEZONE`.
- `date_display_format`, `date_timezone`, `validate_date_bounds(bool)`, `week_starts_on`, `week_numbers(bool)` and `marked_dates_url` are the `form-builder.dates` config: `display_format`, `timezone`, `validate_bounds`, `week_starts_on`, `week_numbers` and `marked_dates_route`. An empty text leaves an option unset.
- `masked_key_pattern` is `form-builder.key_value.masked_key_pattern`, `password|secret|token` by default: the key value fields mask the value of a row whose key matches it.
- `money_currency` is `form-builder.money.currency`, `EUR` by default, the currency of a money field that sets none.
- `translatable_locales` and `translatable_locale_names` are `form-builder.translatable.locales` and `locale_names`: the locales of a translatable field that sets none, and the names of locales in its validation messages.
- `wysiwyg_editor`, `wysiwyg_editor_options(editor, options)` and `wysiwyg_profile(name, features)` are the `form-builder.wysiwyg` config: `default-editor`, `editors.{editor}.options` and `profiles`. The defaults are those of the PHP config: the `quill` editor with its toolbar and the `email` profile. `wysiwyg_editor_options(editor, Value::Null)` removes the options of an editor, as an editor without an entry in the PHP config. A PHP entry that is not an array or has no `options` key sends empty options: give `json!([])` for that.
- `submit_icon` is `form-builder.submit_icon`, unset by default: the icon of a submit button that sets none.
- `recaptcha_site_key`, `recaptcha_secret_key` and `recaptcha_enabled(bool)` are the `form-builder.recaptcha` config: `site_key`, `secret_key` and `enabled`. Without them the provider reads `RECAPTCHA_SITE_KEY`, `RECAPTCHA_SECRET_KEY` and `RECAPTCHA_ENABLED` from the environment, as the PHP config does. `RECAPTCHA_ENABLED` is off for `false`, `(false)`, `0` and an empty value, as Laravel's `env()` reads it. A value set on the provider wins over the environment. The secret key never shows in `Debug` output. `recaptcha_enabled` is `true` by default.
- `recaptcha_default_action` and `recaptcha_default_score` are `form-builder.recaptcha.default_action` and `default_score`, `submit` and `0.5` by default.
- `settings().recaptcha_script()` is PHP's `FormBuilder::recaptchaJs()`: the script tag of Google's reCAPTCHA v3 with the site key, encoded as PHP's `rawurlencode()` does, or an empty text without a site key, with the site key `0` or with reCAPTCHA turned off, as PHP 1.26.6 does. Put it in the page head.

A form rendered without the provider uses these defaults.

## Usage

```rust
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;
use tranquil_tools_form_builder::{Email, FormConfig, FormDefinition, Number, Text, Toggle};

pub struct ProfileForm;

impl FormDefinition for ProfileForm {
    fn form(&self) -> FormConfig {
        FormConfig::new()
            .field(Text::make("name").label("Name").required(true).max_length(100))
            .field(Email::make("email").label("Email").required(true))
            .field(Number::make("age").label("Age").min_value(0).max_value(150))
            .field(Toggle::make("public").label("Public profile"))
            .field(Text::make("website").label("Website").when("public", true))
            .action("/profile")
            .method("PUT")
            .columns(2)
            .fill(json!({ "name": "Ada Lovelace" }))
    }
}

pub async fn profile(request: Request) -> laravel::Result<Page> {
    let form = ProfileForm.render(&request).await?;

    Ok(inertia::render("Profile", props! { form => form }))
}
```

```vue
<script setup lang="ts">
import { Form } from '@form-builder';
import type { FormSchema } from '@form-builder';

defineProps<{ form: FormSchema }>();
</script>

<template>
    <Form :schema="form" />
</template>
```

Validate the request with the same definition. The handler gets the validated values, or the error sends the browser back to the form with the messages, as PHP's `validate()` does:

```rust
pub async fn update_profile(request: Request) -> laravel::Result<Redirect> {
    let values = ProfileForm.validate(&request).await?;

    Ok(Redirect::to("/profile"))
}
```

`FormConfig::render(&request)` works without a definition too. A `FormDefinition` gives the form an `id` from its type name, as PHP derives it from the class name: `ProfileForm` becomes `profile_form`. `FormConfig::props(&settings, query)` renders without a request, for tests.

`MakeForm` is the `make:form` command. Laravel Rust has no package discovery, so the application registers it:

```rust
Application::configure().with_commands(|commands, _| {
    commands.add::<MakeForm>();
});
```

`cargo run -- make:form ContactForm` writes `src/forms/contact_form.rs`, and `make:form Admin/UserForm` writes `src/forms/admin/user_form.rs`. The command prints the `pub mod` line to add to the parent module. An application `stubs/form.stub` replaces the stub of the crate, with `{{ class }}` and `{{ name }}` as in PHP. `--force` overwrites an existing form.

### What is ported

The form options of `FormConfig`, with the props of `jsonSerialize()` in the same order:

- `id`, `action`, `method`, `class` or `classes`, `locale`, `reset_on_success`, `submit_on_change`, `validate_steps`, `step_param`, `error_bag` and `columns`, which is limited to 1 to 6 or a 12 column grid as in PHP.
- `fill` with any value that serializes to a map. A field with a dotted name, such as `user.name`, gets its value from the nested data.
- `labels_as_attributes`, which PHP does not send in the props. Validation uses it.
- `fill_from_query`: a `GET` form fills its fields from the query string, other methods when they opt in.
- The theme of the provider and schema version `1.20`.

The fields `Text`, `Textarea`, `Email`, `Password`, `Hidden`, `Number`, `Checkbox`, `Toggle`, `Color`, `Date`, `DateTime`, `Time`, `Select`, `Radio`, `Radios`, `Checkboxes`, `Tags`, `KeyValue`, `Money`, `Translatable`, `Wysiwyg`, `Display`, `Section`, `Step`, `File`, `Files`, `Repeater`, `Button`, `Submit`, `DeleteButton` and `Recaptcha`, with every option `BaseField` sends:

- `label`, `hide_label`, `placeholder`, `help`, `help_html`, `help_text`, `default`, `disabled`, `readonly`, `required`, `rules`, `mark_required`, `class`, `wrapper_class`, `input_class`, `column_span`, `column_span_full`, `column_width`, `theme` and `attributes`.
- `when(field, values)` and `condition(expression)`, PHP's two forms of `if()`. A field also hides when the field it depends on is hidden, as PHP's condition chain does.
- Text, email and password fields: `max_length`, `min_length`, `uppercase` and `suggestions`, and `input_type`, `email` and `password` on a text field. Text, email, password and number fields: `prepend`, `append`, `tooltip` and `autocomplete`.
- Password fields: `stored`, `removable` and `remove_flag`.
- Number fields: `min_value`, `max_value`, `unsigned`, `step`, `stepper` and the translated step labels.
- Checkbox and toggle fields: `value` and `false_value`. Checkbox fields: `checkbox_label` and `checked`. Toggle fields: `on`.
- Date and date time fields: `Date::BROWSER_TIMEZONE`, `range`, `enable_time`, `touch_picker`, `clearable`, `minute_step`, `hours`, `min_date`, `max_date`, `min_date_from`, `max_date_from`, `disabled_weekdays`, `disabled_dates`, `marked_dates`, `marked_dates_url`, `validate_bounds`, `week_starts_on`, `week_numbers`, `format`, `locale` and `timezone`, with the defaults of the provider. `DateTime::make` enables the time, and `enable_time(false)` removes it again, also after an earlier `enable_time(true)`, as PHP 1.27.3 does. `availability_rule()` and `bounds_rule(&settings)` return the rules PHP's `availabilityRule()` and `boundsRule()` return. `min_date_from("starts_at")` and `max_date_from("deadline_at")` send `minDateFrom` and `maxDateFrom`, so the renderer limits the calendar to the days on or after (or on or before) the current value of that field, as PHP 1.27.0 does. A name without text makes `render`, `props` and `validate` fail with `Error::Definition`.
- Time fields: `step`, `min`, `max` and `clearable`, with the `date_format:H:i` rule, the `nullable` rule unless the field is required, the quarter-hour step and the translated clear label. Calling `min` or `max` again replaces its `after_or_equal` or `before_or_equal` rule in place, so the last bound wins and the order of the rules stays the same, as in PHP 1.26.7.
- Select, radio and checkboxes fields: `options` as a list, a map or a list of rows, `option_label`, `option_value` and `searchable`. Radio and checkboxes fields: `inline`.
- Select fields: `multiple`, `option_groups`, `options_for` with the options per value of another field, `option_code`, `Select::separator()`, disabled options, `search_url`, `min_search_length`, `selected`, `clearable`, `unique_in_repeater` and the translated search, no results, choose and clear labels. `unique_in_repeater(true)` sends `uniqueInRepeater`, so the renderer hides an option that another row of the same repeater already chose in that field, as PHP 1.28.0 does. It adds no rule: add `distinct` to refuse a value chosen twice. `unique_in_repeater(false)` removes it again. Options given as a map send their `optionOrder`. In `option_groups` and `options_for`, a row in a map without a value sends its key under the `option_value` column, such as `{ "id": "7", "name": "Gold" }` for `"7": { "name": "Gold" }`, so the frontend can select it, as PHP 1.26.9 does. A separator row stays as it is, and rows in a list and plain options in a map are sent unchanged. A select that searches on the server cannot select several options or depend on a field, as in PHP.
- Radio fields: `value` and `false_value`, `description`, `tiles`, `link`, `link_target`, `open_links_in_new_tab` and `Radio::NEW_TAB`. Rows with a `description`, `help`, `disabled` or link are normalized, and a link with an unsafe scheme, such as `javascript:`, is dropped, as PHP's `isSafeHref()` does. `SafeHref::is_safe()` holds that check: it drops control characters and spaces around a link and tabs and newlines inside it first, as a browser does. `SafeHref::is_safe_file_url()` also allows `data:` urls of a raster image, for the file fields: `png`, `jpeg`, `gif`, `webp`, `avif`, `bmp` and `x-icon`, followed by `;` or `,`, after the same clean-up and in any case, as PHP 1.28.2 does. It refuses every other `data:` url, such as `data:image/svg+xml`, which can run a script. Separate radios with a `value` and the same name become one `radios` group in the form, at the place of the first one. The group keeps a `false` value and leaves out a `null` one, and marks a radio disabled only when its `disabled` value is truthy, as PHP 1.26.9 does. `Radios` is the same field as `Radio`, as in PHP.
- Checkboxes fields: `buttons`, `columns` and `select_all`.
- Tags fields: `emails`, `suggestions` and `max`.
- Money fields: `currency`, `locale`, `decimals`, `min_value`, `max_value` and `unsigned`. A money field sends its amounts in minor units, such as cents, with the decimals of its currency: `0` for `JPY` and the other zero-decimal currencies, `3` for `KWD` and the other three-decimal ones, `2` otherwise. A bound keeps its amount in major units and is converted when the rule and the schema are built, with the final currency and decimals, so `max_value(5).currency("JPY")` allows 5 yen, as PHP 1.26.10 does. A bound between two minor units rounds inwards: up for the minimum and down for the maximum, so `max_value(1.005)` gives 100 and `currency("JPY").min_value(5.5)` gives 6. The conversion rounds to 6 decimals first, so `max_value(19.99)` gives 1999. `MoneyBounds` is the rule PHP's `boundsRule()` returns, and `MoneyBounds::format(minor_units, locale)` names an amount with its currency, such as `€1,000.00` or `€ 1.000,00`.
- Translatable fields: `locales`, `locale_labels`, `default_locale`, `field`, `required`, `required_locales` and `stacked`. The field per locale is a text field unless `field` gives another one, such as `Textarea::make("")` or `Money::make("")`. Its name, condition and default are left out, as in PHP.
- Wysiwyg fields: `editor`, `options` and `profile`. Without `options` a field sends the provider's options of its own editor, so `editor("trix")` sends the options of `trix` and not those of the default editor, as PHP 1.26.11 does. An editor without options in the provider sends no `options`. Options set with `options()` win, before or after `editor()`. A profile sends its `features` and empty options unless the field sets its own.
- Display fields: `content` and `expression`. A display field sends no value: it has no rules, is never marked required, is left out of the defaults, the attributes and the validated values, and may use a reserved name, as in PHP.
- Section and step fields: `title`, `description`, `description_html`, `columns` and `fields` or `field` with the fields inside, also other sections. A section sends `rules: []` and is marked required only by `mark_required(true)`, as in PHP. Its fields are value fields of the form: they are filled from the data and the query, validated and returned as if they stood in the form itself, and separate radios inside a section become one group there. A field inside a hidden section is hidden too: every field in it gets the `exclude_unless` rules of the section's condition before its own, once for a field with the same condition as its section, as PHP 1.27.2 does, and a field that depends on a field inside a conditional section also inherits the section's condition, as PHP's condition chain does. A step is a section of type `step`: the renderer shows the steps one by one as a wizard, with `validate_steps` and `step_param` of the form.
- File and files fields: `accept` with the `accept` attribute and a `mimetypes` rule, `preview`, `multiple`, `removable` and `remove_flag`, and the current file: `current(url)` names it after the last part of the url's path, as PHP's `basename(parse_url($url, PHP_URL_PATH))` does, `current_as(url, name)` gives the name. A url that `SafeHref::is_safe_file_url()` refuses, such as `javascript:alert(1)` or `data:image/svg+xml;base64,...`, or an empty url leaves the current file out. `Files::make` is a multiple file field with `current_files`, a list of `CurrentFile` values with a `key`, `name`, `size` and `url`. A current file without a key gets its place in the list, one without a name the name of its url, and an unsafe url is left out of the file, as in PHP 1.26.4. `file_rules` gives the rules of every uploaded file, under `name.*`; a rule text is split on `|` there, as in PHP. The `mimetypes` rule of `accept` stays on a single file field. On a files field, or a file field with `multiple`, it goes on every file, under `name.*` after the `file_rules`, and the field's own `rules` in the schema leave it out, as in PHP 1.26.5. A second `accept` replaces the rule of the first. A file or files field with rules but without `required` or `nullable` gets `nullable` in front, so an optional file may stay empty, also in a repeater row. A field without rules keeps no rules. The `Upload` trait holds the options both fields share.
- Repeater fields: `fields` or `field` with the fields of a row, `add_action_label`, `item_label`, `inline`, `table`, `min`, `max`, `addable`, `deletable` and `reorderable`, with the `array` rule. `min` and `max` add `min:N` and `max:N` after the repeater's own rules, in the rules and in the schema `rules`, so the server checks the number of rows as PHP 1.26.5 does. Setting them again replaces the earlier value. The fields of a row follow their own condition chain, within the row. A repeater may hold another repeater.
- Key value fields: `key_label`, `value_label`, `key_placeholder`, `value_placeholder`, `masked_value_placeholder`, `masked_key_pattern`, `add_action_label`, `editable_keys`, `editable_values`, `addable`, `deletable`, `reorderable` and `readonly_value_keys`, with the `array` rule.
- Button, submit and delete button fields: `label_html`, `aria_label`, `label_expression`, `disabled_if`, `icon`, `variant`, `cancel_label`, `confirm_title`, `confirm_message` and `delete_url`, and `emit` on a button. `label_html` sends its HTML as `labelHtml` and the text without tags as `label`, as PHP's `strip_tags()` and `trim()` do. A submit button is labelled `Save` and a delete button `Delete`, with the confirmation title, message and cancel label of the PHP package, in English or Dutch. A confirmation gives any button the cancel label `Cancel` unless it has one. An empty text or `0` leaves an option out, as PHP's `array_filter()` does. A submit button without an icon gets the provider's `submit_icon`. A button without a name sends `name: null` and has no rules. A delete url that `SafeHref::is_safe()` refuses, such as `javascript:alert(1)`, is left out of the schema, as PHP 1.26.6 does. A button that emits an event needs a name for it, and a button with a delete url cannot emit one, also when that url is left out: both are definition errors, as in PHP. The `Clickable` trait holds the options the three share.
- Recaptcha fields: `action`, `min_score` and `site_key`, named `g-recaptcha-response` by default. The field sends `action` and `siteKey`, with the action and site key of the provider unless it sets its own, and its only rule is `recaptcha:action,score`: `rules` and `required` do not change it, as in PHP. It is never marked required unless `mark_required(true)` asks for it.

Reserved field names, reserved remove flags, Vue directives as attributes, column widths that are not a CSS length and disabled or marked dates that are not a `Y-m-d` date or not a real day, such as `2026-02-30`, are errors, as in PHP. A marked date or the end of a marked range is checked on its day too, also with a time after it, as PHP 1.28.1 does.

### Validation

- `get_rules(&settings)` is `getRules()`: every field's rules by name, with `bail` and `exclude_*` first, then the presence rules, as in PHP. A field with `when()` gets `exclude_unless` for its own condition and for the chain of fields it depends on. A field rule that repeats the `exclude_unless` of its section, step or repeater is dropped, the rest keeps its order, as PHP 1.27.2 does. A remove flag gets `nullable` and `boolean`, or `nullable` and `array` with `string` and `in` for the keys of its entries on a files field with `current_files`. The `in` rule of those keys serializes to `{}`, as PHP's `json_encode()` writes a `Rule::in()` object. A later field with the same name replaces the rules of an earlier one. A date field adds the `AvailableDate` rule for its disabled weekdays and dates, and the `DateBounds` rule for its `min_date`, `max_date`, `min_date_from` and `max_date_from` when it validates its bounds. A bound from another field reads that field from the posted input, from the same repeater row when the field is in one, and counts its calendar date only, so its day stays valid at any time. Next to a fixed bound the stricter one wins and names the date in the message, and an empty or unreadable other field leaves the fixed bound, as PHP 1.27.0 does. Both serialize to `available_date` and `date_bounds`, as PHP's `jsonSerialize()` does, and give the translated messages of the PHP package. `DateBounds` fails a value it cannot read as a date with Laravel's `date` message, as PHP 1.26.7 does. A readable value is a `Y-m-d` date, optionally followed by a space or `T`, an `H:i` time, seconds with a fraction of up to nine digits and a `Z` or `+02:00` offset. Relative texts such as `tomorrow` and values that are no text fail too. `null` and an empty text pass, also as the start or end of a range. A bound keeps working when it starts with a `Y-m-d` date: its time counts only when it has that shape, otherwise the bound compares on its date. A date time field with a timezone compares a bound with a time in that timezone, as the value is validated before it moves to the application timezone. A field in `Date::BROWSER_TIMEZONE` compares in the application timezone, as PHP 1.26.8 does. A select adds the `DependentOption` rule for `options_for`, which accepts only an option of the value the other field holds, and the `DisabledOption` rule for its disabled options. Both read the value of a row the same way: the `option_value` column, then `value`, then the key of a row in a map, as PHP 1.26.9 does. They serialize to the objects PHP's `jsonSerialize()` returns and fail with Laravel's `in` message. Like any rule object of Laravel, they skip a missing value and a blank text.
- A tags field is `nullable` unless it is required, an `array`, `max` when it has a maximum, and adds the rules of its entries under `name.*`: `string`, and `email:rfc` for an `emails` field. The label of a tags field names its entries in the messages, also when labels are not attributes, as PHP's `validationAttributes()` does.
- A money field is `nullable` unless it is required and an `integer`, and adds the `MoneyBounds` rule for its `min_value` and `max_value`. It serializes to `money_bounds:min,max`, as PHP's `jsonSerialize()` does, and gives the translated messages of the PHP package with the amount in major units and the currency. `MoneyBounds` checks every amount the `integer` rule accepts, also text with surrounding whitespace or a plus sign, a whole float and `true`, as PHP 1.26.10 does. A money field returns its value as a whole number of minor units, or `null` for an empty value. An amount that does not fit a 64-bit integer makes `validate` fail with `Error::Definition`. PHP 8.5 warns "not representable as an int" when it casts such an amount, and Laravel's error handler turns that warning into an `ErrorException`. A `min_value` or `max_value` that does not fit in minor units, such as `1e30`, is a definition error from `render` and `get_rules`, as PHP's `minValue()` fails with the same `ErrorException`.
- A translatable field is `required` or `nullable` and an `array`, and adds the rules of its field under `name.locale` for every locale: `required` for the required locales and `nullable` for the others. It returns a value for each of its own locales, normalized by its field, and leaves out other locales. A list posted instead of a map is left out of the validated values, as Laravel leaves out an `array` or `list` key with nested rules and returns only the nested keys it validated. Its locales are named in the messages as `Label (Locale name)`, also when labels are not attributes, as PHP's `validationAttributes()` does.
- A repeater adds the rules of the fields of a row under `name.*.field`, also the nested rules of a translatable, tags, files or repeater field, and the fields of a section in the row. A field without rules gets an empty rule list, such as `barrels.*.note => []`, so its value stays in the validated row, as in PHP 1.26.5. The form, a section and a repeater build their rules with one pass, as PHP's `FieldTree::rules()` does. A field of a row with `when()` gets `exclude_unless` on the field of the same row, such as `exclude_unless:barrels.*.kind,full`, and the conditions of the repeater itself. The crate expands these wildcard rules over the posted rows as Laravel does: every row gets the rules of every field, also a row without that field, and the `*` of an `exclude_*` rule becomes the key of the row. The values of a row come back with only the fields of the row, as Laravel's `validated()` returns only the validated keys of an `array` field with nested rules. The fields of a row, those of a section in the row included, are prepared and normalized as the fields of the form: a tags field splits its text and returns its entries, an `uppercase` field uppercases its value, a money field returns an integer or `null` and a date time field with a timezone returns its value in the application timezone, as PHP 1.26.5 does. With labels as attributes the labels of the fields of a row are attributes too, such as `barrels.*.kind => Kind`, so a message reads "The Kind field is required.". Without a label a message names the field by its path, such as `barrels.1.weight` or `barrels.first.in_section`, as Laravel names an expanded field. A field that a wildcard rule expands to, such as `barrels.first.in_section` from `barrels.*.in_section`, takes the label of its wildcard attribute, and without one its raw path, underscores included, as Laravel's `getDisplayableAttribute()` does for an implicit attribute. A null list without rules of its own, such as a files field posted as `null`, skips the rules of its entries, as Laravel finds no entries to validate.
- A wysiwyg field returns its HTML as it is posted. The PHP package does not sanitise it and neither does the crate: sanitise the HTML before you show it to others.
- `get_attributes(&settings)` is `getAttributes()`: the labels by field name when labels are attributes, and the attributes a tags or translatable field adds by itself. The fields of a repeater row follow their repeater with the row prefix, such as `barrels.*.kind` and `barrels.*.labels.*`, also those of a section or a nested repeater in the row, as in PHP 1.26.5.
- `validate(&request)` is `validate()`: it reads the request input, uppercases the value of an `uppercase` field and splits the text of a tags field on commas, semicolons and line breaks first, leaves out every field hidden by its condition and returns the validated values in the order of the fields. The simple fields return their values as posted, as PHP's `normalizeValues()` does for them. A tags field returns its entries trimmed, without blanks and duplicates. As Laravel's validator, the rules with a `*` come after the other rules, in the order of the fields, so the values and errors of entries and repeater rows come after the others. A date field with a time and a timezone returns its values in the application timezone, as `Y-m-d H:i:s`. A form with an `error_bag` puts its errors in that bag, so the Inertia `errors` prop and the renderer's `errorBag` work as in PHP.
- `validate(&request)` answers a precognitive request, as Laravel's `HandlePrecognitiveRequests` middleware does for PHP. This is how the renderer checks a step of a form with `validate_steps`, but `validate` answers it for every form, whether it has steps or not. A request is precognitive when it has the header `Precognition: true`, any other value is an ordinary request. `validate` then validates only the rules of the fields in `Precognition-Validate-Only`, a `*` in a name standing for one key or part of one, compared byte by byte as Laravel reads the header. A field inside a section or step is named by its own name. A header longer than 8192 bytes or with more than 1000 names is ignored, so such a request validates every field, and so does a precognitive request without the header. Invalid fields give `ValidationError::Failed` with the `422` of the errors, in the error bag of the form, and the headers `Precognition: true` and `Vary: Precognition`, as Laravel's middleware adds them. When they are valid, `validate` never returns the values: it returns `ValidationError::Failed` with a `204` and the headers `Precognition: true` and `Precognition-Success: true`, so a handler that propagates it with `?` stops there. Laravel does not run the handler of a precognitive request at all, Rust runs it up to `validate`: do not save, send or change anything before you call `validate`. Steps are only checked on a form whose method is not `GET`, and the action must be a `POST` route: the renderer posts the check with the form's method in `_method`, which Laravel Rust does not read.
- `validate_with_files(&request)` validates a form with file fields. It returns a `ValidatedForm`: `values()` holds the validated values without the files, `files()` the uploaded files by their path, such as `avatar`, `attachments.0` or `barrels.1.photo`, `file(path)` one of them and `files_of(field)` the files of a field. A repeater row that holds only files stays in the values as an empty map, so the rows keep their keys, as PHP keeps the row with its files. `validate(&request)` returns the values alone. The file rules read the uploaded file: `file`, `image`, `mimes` and `mimetypes`, which recognize the type by the contents of the file as Laravel does, `extensions`, which reads the name the browser sent, and `min`, `max` and `between`, which measure a file in kilobytes. A value that is not an uploaded file fails them, also a list of files: give a files field its rules with `file_rules`.
- `validate_input(&input, &settings)` validates a map without a request, for tests and jobs. It has no files.
- The `recaptcha:action,score` rule is implicit, as in PHP 1.26.6: it also checks a missing or `null` token. It posts the token with the secret key, and the client ip of the request as `remoteip`, to Google's `siteverify` endpoint, as PHP's `RecaptchaRule` does. It passes when Google answers a JSON object whose `success` is the boolean `true`, whose action matches unless the rule's action is empty or `0`, and whose `score` is a number not below the minimum. A missing score counts as `0`. A turned off reCAPTCHA passes without asking Google, also without a token. A missing secret key fails with "reCAPTCHA is not properly configured.". A token that is missing, `null`, not a text or only whitespace, or longer than 4096 bytes, fails without asking Google. An error status, an answer that is not a JSON object, a `success` such as `"true"` or `1`, a score as text, a failed connection and an answer that takes longer than 5 seconds fail too. Those failures say "The reCAPTCHA verification failed. Please try again.". The messages are in English or Dutch. Fake the endpoint in tests with `laravel::http::client::fake()`, as the crate's own tests do.
- `removal_requested(field, &values)` is `removalRequested()`: whether the remove flag of a password or file field is on, read as Laravel's `boolean()` reads it, or for a files field with `current_files` whether it names one of their keys. `removed_keys(field, &values)` is `removedKeys()`: the keys of the current files the remove flag names, in the order of the files.
- `FormDefinition::validate(&request)` builds the form and validates the request, `FormDefinition::validate_with_files(&request)` with its files.

The string rules map onto the rules of Laravel Rust: `accepted`, `alpha`, `alpha_dash`, `alpha_num`, `array`, `ascii`, `bail`, `between`, `boolean`, `confirmed`, `date`, `date_format`, `after`, `after_or_equal`, `before`, `before_or_equal`, `date_equals`, `decimal`, `declined`, `different`, `digits`, `digits_between`, `distinct`, `doesnt_end_with`, `doesnt_start_with`, `email`, `ends_with`, `extensions`, `exclude`, `exclude_if`, `exclude_unless`, `exclude_with`, `exclude_without`, `file`, `filled`, `gt`, `gte`, `hex_color`, `image`, `in`, `integer`, `ip`, `ipv4`, `ipv6`, `json`, `list`, `lowercase`, `lt`, `lte`, `mac_address`, `max`, `max_digits`, `mimes`, `mimetypes`, `min`, `min_digits`, `missing`, `multiple_of`, `not_in`, `nullable`, `numeric`, `present`, `prohibited`, `recaptcha`, `required`, `required_with`, `required_with_all`, `required_without`, `required_without_all`, `same`, `sometimes`, `starts_with`, `string`, `timezone`, `ulid`, `uppercase` and `uuid`. Another rule makes `validate` fail with `Error::Definition`, a `500`, instead of skipping the rule.

### Not ported yet

- `charset` on text fields, and rule objects other than `AvailableDate`, `DateBounds`, `DependentOption`, `DisabledOption` and `MoneyBounds`.
- The rules that have no Laravel Rust counterpart yet, such as `regex`, `url`, `required_if`, `required_unless` and `size`.
- PHP's extra `validate()` arguments for messages and attributes.
- `UsesForm`, `make:form-request` and the `--request` option of `make:form`, because Laravel Rust has no form requests. Validate in the handler instead.
- The `RecaptchaRule` object of PHP. The `recaptcha` string rule of the field does the same.
- The legacy `vue-form-builder` config.

## API differences from PHP

- **Named arguments and defaults become builders:** boolean options take their value, such as `required(true)` and `disabled(true)`.
- **Fields are typed:** `Text::make("title")` is a `Field<kind::Text>`, so options that do not belong to a field type do not compile. A field always has a name, except a button.
- **`if()` is split:** `when(field, value)` takes a value or a list of values, `condition(expression)` takes a JavaScript expression. A list or map inside the values is an error.
- **Help text is split:** `help` escapes its text, `help_html` sends HTML as it is, as PHP does for an `HtmlString`, and `help_text` is `helpText`.
- **Other renames:** `type()` is `input_type`, `removable(true, 'flag')` is `remove_flag("flag")`, `class(array)` on a form is `classes`.
- **Current files are split:** `current($url, $name)` is `current(url)` or `current_as(url, name)`, and PHP's `current(null)` is `current("")`. A files field takes its list as `current_files([CurrentFile::new().key("a").name("a.pdf")])`, the keys in the order of the list. PHP's `current()` takes a url that is not text and leaves it out, Rust only takes text. `accept` takes a list, such as `accept(["image/png"])`.
- **Files come apart from the values:** PHP's `validate()` returns the uploaded files among the values. Rust values are JSON, so `validate_with_files` returns them next to the values in a `ValidatedForm`, by their path.
- **Options are serialized:** `options`, `option_groups` and `options_for` take any `Serialize` value that serializes to a list or a map, such as `json!` or a list of your own rows, instead of an array or a `Collection`. A map whose keys are `0`, `1`, `2` and so on is a list, as in PHP. Another value is a definition error. A `HashMap` or `HashSet` serializes in a random order, so the options would change order between requests: use `json!`, a `Vec` of rows or a map with a fixed order, such as a `BTreeMap` (sorted) or an `IndexMap` (insertion order).
- **Choices are typed:** the option methods belong to the `Choice` trait and `inline` to the `Inline` trait, so a text field has no `options`.
- **Content field options:** `Display::content(Value::Null)` resets the content, as PHP's `content(null)` does. `Money::locale("")` sends `"locale": ""`, as PHP's `locale('')` does, and names its bounds in the application locale, where PHP's `NumberFormatter('')` uses the default locale of ICU (`intl.default_locale`, or the locale of the system). PHP's `locale(null)`, which leaves the locale out, has no counterpart. `Display::content` takes a text or a number, `Wysiwyg::options` any JSON value and `Translatable::locale_labels` and the provider's `translatable_locale_names` a list of `(locale, name)` pairs. `Translatable::field` takes a field, such as `Text::make("")`, instead of a field or a class name: the name of that field is ignored. `required(bool)` on a translatable field sets its required flag instead of adding a `required` rule, as PHP's `required()` does there.
- **An unknown wysiwyg profile is a definition error from `render` and `get_rules`:** PHP's `profile()` throws while the form is defined, Rust knows the profiles of the provider only then.
- **Sections take a name:** `Section::make("")` and `Step::make("")` send `name: null`, as PHP's `Section::make()` does. PHP's `Section::make('')`, which sends `""`, has no counterpart. `description` escapes its text and `description_html` sends HTML as it is, as PHP does for an `HtmlString`. A list of fields of different types, such as a text and a select, needs `field` per field or `.into()` on each, because a Rust list holds one type. The `Container` trait holds the section options.
- **Other choice renames:** `selected(value, label)` takes an empty label for the value as label, and `selected_with_code(value, label, code)` adds the code. `selected(Value::Null, "")` forgets the selection. `link(href, label, target)` is `link(href, label).link_target(target)`. `option_label` and `option_value` take the column, without PHP's defaults `name` and `id`. A tags field's `max` cannot be reset to none.
- **Dates are typed:** `disabled_dates` takes `DisabledDate` values, such as `"2026-12-25".into()`, `DisabledDate::between(from, to)`, `DisabledDate::starting(from)` and `DisabledDate::until(to)`. `marked_dates` takes `MarkedDate` values, such as `MarkedDate::between(from, to).variant("muted").label("Requested")`. Both take a `laravel::time::civil::Date` where PHP takes a date object.
- **Empty text instead of null:** `marked_dates_url("")` turns off the provider's url, as PHP's `markedDatesUrl(null)` does. A date field's `timezone("")` turns off the provider's timezone, as PHP's `timezone('')` does. PHP's `timezone(null)`, which goes back to the config, has no counterpart.
- **A url instead of a route:** the provider takes `marked_dates_url("/calendar/marked")` where PHP's config takes the name of a route, because Laravel Rust routes have no names.
- **The rules need the settings:** `get_rules(&settings)` takes the settings like `get_attributes`, because a date field only validates its bounds when the field or the provider asks for it.
- **Rules are texts:** `rules(["required", "max:5"])` takes a list. PHP splits a single `'required|max:5'` text on `|`, Rust does not. Of the rule objects, only the ones of this package are ported: pass them as `FieldRule::from(DependentOption::new(...))`. A tags field leaves out a rule that is already in its list. PHP compares rule objects by identity and keeps two equal `DependentOption` objects, Rust compares them by value and keeps one. Both validate the same.
- **Validation returns a result:** `validate` returns the validated values or a `ValidationError`, instead of throwing a `ValidationException`. Propagate it with `?` for the redirect back with the errors, or match `ValidationError::Invalid` to handle the errors yourself. The errors of a form with an error bag belong to the form of that name.
- **Lists instead of arrays:** `get_rules` returns a list of `(name, rules)` pairs and `get_attributes` a list of `(name, label)` pairs, in the order of PHP's arrays.
- **The remove flag reads values:** `removal_requested(field, &values)` takes the field name and the validated values or input, instead of a request.
- **Data is serialized:** `fill` takes any `Serialize` value that serializes to a map, instead of an array or a model. An empty map is sent as `[]`, as PHP sends an empty array.
- **Numbers are typed:** `min_value` and `max_value` take an integer or a float. A float in a rule, such as `min:1.5`, is written with 14 significant digits as PHP does, but without PHP's exponent notation for very large or small numbers.
- **Exact money bound rounding:** a money bound rounds to 6 decimals before it rounds inwards, as PHP 1.26.10 does. For about 4.5e9 to 9e9 minor units, a bound of roughly 45 million or more in major units, PHP 8.5's `round($x, 6)` returns float noise, such as `5000000000.000000954` for `5e9`, so PHP's minimum ends up 1 minor unit higher. The crate keeps the exact value there, so its minimum can be 1 minor unit lower than PHP's.
- **Large whole floats are integers:** the `integer` rule, and so the money bounds check, accepts a whole float of `1e15` or more up to the 64-bit integer range. PHP's `filter_var()` reads such a float as `1.0E+15` and refuses it.
- **The definition replaces the form class:** a `FormDefinition` with a `form(&self)` method replaces `AbstractForm` with `fields()` and `configure()`. Pass what PHP's `make(...$arguments)` gets as fields of the definition.
- **Definition errors come from `render`:** PHP throws an `InvalidArgumentException` while the form is defined or serialized. Rust returns `Error::Definition` from `render` and `props`.
- **The config is the provider:** see [Installation](#installation).
- **The query is read like PHP:** dots and spaces in a query name become `_`, `name[]` becomes a list and `name[key]` a map. At most 1000 variables are read, like PHP's `max_input_vars`.
- **Query values are not trimmed:** a Laravel app runs `TrimStrings` and `ConvertEmptyStringsToNull`, so PHP fills `?count=` as `null` and `?title=%20x` as `"x"`. Rust fills them as they are sent: `""` and `" x"`.
- **No reset to null:** PHP's `columns(null)` and `locale(null)` reset an option. Rust forms are built once, so leave the call out instead.
- **Buttons take a name apart:** `Button::make()`, `Submit::make()` and `DeleteButton::make()` have no name, as PHP's `make()` without arguments. `named("archive")` gives one. `label_html` takes the HTML as text, where PHP's `label()` takes an `HtmlString`, and a later `label` drops it again. `emit` exists only on `Button`, so a submit or delete button cannot emit an event. `icon("")` leaves out the provider's submit icon, as PHP's `icon('')` does.
- **Recaptcha names:** `Recaptcha::make()` is named `g-recaptcha-response` and `Recaptcha::named("captcha")` takes another name. `min_score` takes a float.
- **A script instead of a facade:** PHP's `FormBuilder::recaptchaJs()` is `settings().recaptcha_script()` on the provider or the settings.
- **`make:form` writes a module:** the name becomes a module file in snake case under `src/forms`, such as `src/forms/contact_form.rs` for `ContactForm` and `contact_form`, where PHP writes `app/Forms/ContactForm.php` in a namespace. A folder in the name becomes a folder in snake case. A name that is not a Rust identifier, such as `contact-form`, a name whose module or folder is a Rust keyword, such as `Type` or `Admin/mod/UserForm`, and a name that appears anywhere in the stub, such as `Text`, `FormConfig` or `Option`, fail with exit code `1`, because the form would not compile. An existing form without `--force` prints "Form already exists." and exits with `0`, as PHP does.
- **`FormField::to_schema` is one field on its own:** it renders a field without the condition chain of its form, as PHP's `toSchema()` before the form applies the chain. Render the form for the full props.

## Laravel Rust gaps

- **`database` alone does not compile:** `laravel-rust` with only the `database` feature fails to build until a driver feature is enabled. That is why this crate has the `sqlite`, `mysql` and `postgres` features.
- **No application locale or translator:** the provider sets the locale, and the crate bundles the English and Dutch field translations of the PHP package. Other locales fall back to English, as Laravel falls back to `en`.
- **No class names:** Rust has no reflection, so the form id comes from `std::any::type_name` of the definition.
- **No string rules:** Laravel Rust's validator takes typed rules, such as `Rule::required()`. The crate translates each string rule and its parameters, read as Laravel's `str_getcsv` reads them.
- **No exclusion rules:** Laravel Rust has no `exclude_*` rules, so the crate evaluates them against the posted values as Laravel does, with its loose comparison, before Laravel Rust validates the rest.
- **No type rules for untyped input:** Laravel Rust checks numbers, integers and booleans through the type of a field. The crate brings its own `numeric`, `integer`, `boolean` and `array` rules with Laravel's messages.
- **Sizes need a type:** Laravel Rust's `min_length` rejects a number and its `min_value` rejects text. The crate measures `min`, `max` and `between` as Laravel does: the value with a `numeric`, `integer` or `decimal` rule, the count with an `array` or `list` rule, and otherwise the length of the text, also for a number. `min_value`, `max_value` and `unsigned` add `numeric`, as PHP 1.26.2 does, so the bounds of a number field compare numbers.
- **No date comparison with a literal date:** Laravel Rust's `after`, `before` and friends compare with another field only, and its `date_format` takes `strftime` formats. The crate brings its own `date_format`, `after`, `after_or_equal`, `before`, `before_or_equal` and `date_equals` rules, which compare with a date or another field and read a `date_format` of the field first, as Laravel does. Their messages show the PHP format, such as `H:i`.
- **No `strtotime`:** Laravel reads dates with PHP's date parser. The crate reads `Y-m-d`, an optional time `H:i` or `H:i:s` after a space or a `T`, an optional zone, a time on its own for today, and `now`, `today`, `midnight`, `tomorrow` and `yesterday`. The zone may follow the time or the date, after spaces or without them: an offset such as `Z`, `+02:00` or `+0100`, `UTC` or `GMT` in any case, or an IANA name written as the database writes it, such as `Europe/Amsterdam`. Abbreviations such as `CET` are not read. Month and day `0` and a day or hour past its range roll over as in PHP, so `2026-10-00` is 30 September. A local time that a daylight saving change skips moves forward, and one that occurs twice takes the later moment, as Carbon does. Other texts, such as `next monday`, are no date for the crate, so a comparison treats them as unreadable and a date time field returns them unchanged. `DateBounds` does not use this reader to decide what it can read: it accepts only the strict shape of PHP 1.26.7, so this gap does not touch it. `date_format` reads the format characters `d`, `j`, `m`, `n`, `Y`, `y`, `H`, `G`, `i` and `s`. Another character makes `validate` fail with `Error::Definition`.
- **Messages are English:** Laravel Rust has no translator, so the validation messages are Laravel's English ones, whatever the locale. Labels as attributes still name the fields in your own language. The messages of the date rules come from the PHP package, in English and Dutch.
- **No models or collections as options:** PHP takes a `Collection` of models, through `Arrayable`. Laravel Rust has no `Arrayable`, so pass the rows of a query as a list of values that serialize to maps, such as the models themselves when they implement `Serialize`, or map them to `json!` rows. Laravel Rust has no `Collection` either: a list is the collection.
- **Entry rules are one level deep:** Laravel Rust validates the entries of a list or a map with `each_value`, so the crate turns a `name.*` rule into that. A deeper wildcard, such as `barrels.*.kind` of a repeater, has no counterpart, so the crate expands it over the posted values itself, as Laravel's `ValidationRuleParser` does, and replaces the `*` in the parameters of `exclude_*` rules with the keys of the row. Other rules keep a `*` in their parameters.
- **A cap on expanded rules:** Laravel expands a wildcard rule over every posted row without a limit. The crate stops at 20,000 expanded fields, such as 5,000 repeater rows of four fields, and fails with a `422` on the repeater: "The barrels field has more than 20000 values to validate." Rule lookups and exclusions use indexes, so a rule is not compared with every row. A `Precognition-Validate-Only` header still matches each field against its wildcard patterns of the same depth and first segment, up to the 1,000 patterns Laravel Rust's header limit allows. Laravel Rust refuses JSON nested deeper than 128 levels and form keys deeper than 64 levels with a `400`, so the crate walks the input no deeper than that.
- **No dynamic upload input:** Laravel Rust hands out an uploaded file only through a typed struct that `request.validate()` decodes. The crate decodes the request into a type of its own that implements Laravel Rust's hidden `laravel::validation::__private::Project` trait. That trait is not public API and may change in any release, so `Cargo.toml` pins `laravel-rust` to `=0.1.5`: test the uploads before raising that pin. The decode is guided by the names of the file fields, so a file posted under another name is ignored. It then puts a placeholder for every file into the input and checks the file rules itself. A single file posted to a multiple file field, or a field of a repeater row that holds a file where the crate expects a list, fails with Laravel Rust's `invalid` message.
- **Types by contents:** Laravel Rust recognizes the type of an upload by its contents with the `infer` crate, where PHP uses `finfo`. Binary formats such as PNG, JPEG, GIF, WebP, PDF and ZIP are recognized alike. Text formats are not: `infer` sees no type in an SVG, a CSV or a text file, so `mimetypes:image/svg+xml` or `mimes:csv` refuses them. Use `extensions` for those, which reads the name the browser sent.
- **Upload sizes are limited by the host:** Laravel Rust reads a multipart body once, before validation, and writes its files to temporary files. The `max` rule of a file field runs after that, so it does not protect the server against large uploads. Set Laravel Rust's `LimitUploads` and `LimitBody` middleware, 16 MB and 2 MB by default, or the limits of the web server in front of the app, to the largest upload the forms accept. The crate reads the files of that body through `request.validate()` and does not read the body again.
- **A posted upload marker is removed:** the crate marks each uploaded file in the input with a key that starts with a NUL character. It removes that key from posted JSON first, so a request cannot pose as an upload. Laravel Rust refuses a multipart field name with a NUL character with a `400`.
- **Uploads only in a multipart request:** a JSON request has no files, so a file field there holds a JSON value and fails its file rules, as in PHP.
- **Empty texts in the parity fixture:** the PHP fixture validates without Laravel's `ConvertEmptyStringsToNull`, so PHP skips a choice rule on `""`. A Laravel Rust app converts the empty text to `null` first, as a Laravel app does, so the scenarios do not post empty texts to a choice or a tags entry.
- **No `intl`:** PHP formats the money bounds in messages with `NumberFormatter` and names locales with `Locale::getDisplayLanguage()`. The crate brings the currency symbols and patterns of ICU 74 for the `en`, `en-US`, `en-GB`, `nl`, `nl-NL` and `nl-BE` locales. Another locale gets the format PHP uses without `intl`, such as `€1,000.00`, where ICU would give for example `1.000,00 €` for `de`. A locale that `NumberFormatter` refuses, such as one that is too long, gets that format in PHP 1.26.10 too. A translatable locale without a translation and without a name of its own, such as `pt_BR`, is named after its language as ICU does only when that language is one of the 23 in `locales.json` and the application locale is English or Dutch, such as `Portuguese` or `Portugees`. An unknown language, also with a region, is named by its code in upper case, such as `XX_YY` for `xx_YY`, as PHP 1.27.3 does. Every other locale is named by its code in upper case, such as `PT_BR` with a German application locale, where ICU would name it in that language, or `TL_PH`, where ICU would say `Tagalog`.
- **No form requests:** see [Not ported yet](#not-ported-yet).
- **No precognition middleware:** Laravel Rust has no `HandlePrecognitiveRequests`, so `validate` reads the `Precognition` headers itself. Every route that validates a form answers a precognitive request, without a middleware to opt in, and the handler runs until it calls `validate`, where PHP never runs the controller.
- **No method spoofing:** Laravel Rust routes a request by its HTTP method and does not read `_method`. The step check of a `PUT`, `PATCH` or `DELETE` form arrives as a `POST`, so give a form with steps that are checked on the server the method `POST`.
- **Commands are registered by the application:** Laravel Rust has no package discovery and a provider cannot add a console command, so the application adds `MakeForm` with `with_commands`. It also has no module discovery: add the `pub mod` line `make:form` prints yourself.
- **The HTTP client needs an application:** the recaptcha rule asks Google through `laravel::http::client`, which only works inside a running Laravel Rust application. Outside an application, such as `validate_input` in a plain `#[test]`, the rule fails the token without asking Google. Use `#[laravel::test]` to verify tokens in tests.
- **The HTTP client must be registered:** `laravel::http::client` panics when the application has no `laravel::http::client::Client` instance. A Laravel Rust application registers one by default. The crate cannot check for it first, because the container lookup it needs is not public API, so an application that removes the client makes the recaptcha rule panic.
- **No connect timeout per request:** Laravel Rust sets a connect timeout only on the whole `Client`. The recaptcha rule sets a timeout of 5 seconds on its own request, which includes connecting, and leaves the application's client as it is.
- **Fakes are application wide:** `laravel::http::client::fake()` fakes every outgoing request of the application while its guard lives, also those of other requests handled at the same time. Laravel Rust has no fake for one request.
- **The recaptcha message has the provider locale:** Laravel Rust has no translator, so the message is translated to the locale of the provider when the form is validated. PHP 1.26.6 translates it in the locale of the request. PHP's inline custom messages and a `validation.recaptcha` line, which win over the reason, have no counterpart, see [Not ported yet](#not-ported-yet).
- **The environment is read in the config phase:** the provider reads `RECAPTCHA_*` in `config` and merges them with its own options in `register`, as Laravel Rust has no `env()` call from a config file.
- **No Vue option:** `laravel new --rust` scaffolds React only. The Vue setup in `demo/` is hand-made.

## Tests and parity

`tests/parity.rs` renders every scenario in `tests/fixtures/scenarios.json` through the Laravel Rust router. It compares the props with `tests/fixtures/php-props.json`, which `tranquil-tools/laravel-form-builder` 1.28.1 produced. The comparison includes object key order. There are no differences.

It also posts every input in `tests/fixtures/validation-scenarios.json` as JSON. It compares the rules, the attributes, the error bag, the errors and the validated values with `tests/fixtures/php-validation.json`, from the same PHP release. There are no differences there either.

The scenarios cover a form with every form and field option, the money, translatable, wysiwyg and display fields with every option, a wysiwyg field with an editor other than the default, a bare form, conditions and their chains, the profile, booking and shipment forms of the demo, the query fill of `GET` and `POST` forms with and without `fill_from_query`, date, date time and time fields with every option, and the select, radio, checkboxes, tags and key value fields with every option: options as a list, a map, rows and groups, dependent and disabled options, rows in a map without a value in groups and dependent options, separate radios grouped into one, also with a `false` value and a falsy `disabled` value, multiple values, tags as text and as a list, and key value maps. They also cover sections with and without a condition, nested sections, a section that hides fields with conditions of their own, fields that depend on a field inside a hidden section, radios, tags and a display field inside a section, and steps with `validate_steps`, `step_param` and a step in the query. The file scenarios cover file and files fields with current files, unsafe and image data urls, a cleared current file, remove flags with and without keys, accepted types and file rules, a second `accept`, `accept` before `multiple`, an optional file with rules, and files fields posted as `null` with `required` and with an `array` rule. The repeater scenarios cover every repeater option, conditions within a row and their chain, a nested repeater, a dependent select in a row, a select unique in its repeater, a file, tags, a section and a display field in a row, and a repeater hidden by its condition. A rows scenario covers `min` and `max` set twice, a field without rules, a section with a condition inside a section in a row, a money, date time, file and translatable field in a row and a nested repeater with a label, with and without labels as attributes. A loose rows scenario has a file with a condition and `accept` in a row, and posts rows that are not maps, such as `"x"` and `null`. The button scenarios cover every button option, the translated defaults, HTML labels, the provider's submit icon and safe and unsafe delete urls. The recaptcha scenarios cover the field with every option and the provider defaults, and the demo contact form. Their validation inputs answer for Google with a faked `siteverify` in both PHP and Rust: accepted, refused, a wrong action, a low score, a score on the minimum, a missing score, a score as text, a truthy, textual or missing `success`, a JSON list or text as answer, an error status, an answer that is not JSON, a failed connection, and a missing, `null`, `"0"`, whitespace, list, map, numeric or boolean token. The `unconfigured_recaptcha` inputs validate without a secret key. They compare the request sent to Google too. The validation inputs post valid choices, unknown and disabled choices, choices that do not belong to the value of the field they depend on, empty and missing values, lists and maps, money amounts below, above and between their bounds in several currencies and locales, bounds set before the currency and between two minor units, amounts with whitespace, a plus sign, a whole float or `true`, a locale that `NumberFormatter` refuses, dependent option rows with their value under `value` or as the key of a map, dates that cannot be read, such as relative text, a number, a nested list or an hour or offset out of range, bounds with a time in the field's timezone and in the browser timezone, a bound with an hour without a leading zero, time bounds set twice, missing and extra translations, HTML, and sections and steps whose condition hides fields that are required, files and remove flags posted as JSON, and repeater rows with hidden, missing, invalid and unknown fields, a row that is not a map, rows as a map, too few and too many rows, and rows that are normalized. The scenarios whose name starts with `themed_` run with a theme, without the required indicator, with the `nl` locale, the `Europe/Amsterdam` timezone, every date option of the provider and the money, translatable and wysiwyg options of the provider. The date fixtures use fixed dates, so they do not depend on the day the fixture is made.

```shell
cargo test
```

Set `PHP_PROPS_FILE` and `PHP_VALIDATION_FILE` to compare with a second pair of PHP fixtures as well, such as the ones the pipeline just generated. The forms do not use the database yet. Set `TEST_DATABASE_URL` to run the tests with a MySQL, MariaDB or PostgreSQL connection, as the pipeline does.

The CI pipeline generates the fixtures from `tranquil-tools/laravel-form-builder` 1.28.1 first. It then runs `cargo fmt`, `cargo clippy` and the tests on SQLite, MySQL 8.4 and PostgreSQL 17. Each test job compares with both the committed and the generated fixture.

### Regenerating the PHP fixture

`tests/fixtures/dump-php-props.php` builds the same forms with the PHP package. It writes the props of every scenario and the validation of every posted input. Run it from an empty directory with the PHP package and Testbench installed, on a PHP with the `intl` extension. Without `intl` PHP formats money bounds and locale names differently, so the script refuses to run. The committed fixtures come from ICU 74.2 and the pipeline uses ICU 76.1. Both give the same output for every scenario:

```shell
mkdir /tmp/php-fixture && cd /tmp/php-fixture
composer require orchestra/testbench tranquil-tools/laravel-form-builder:1.28.1
php /path/to/laravel-form-builder-rust/tests/fixtures/dump-php-props.php
```

Without arguments it overwrites `tests/fixtures/php-props.json` and `tests/fixtures/php-validation.json`. Pass one or two paths to write them somewhere else.

## Demo

`demo/` is a Laravel Rust + Inertia + Vue app. It shows four forms from `demo/src/forms.rs`, the same definitions the parity test uses:

- The profile form at `/profile`, in sections, with a city select that depends on the country, a tags field, and a public profile section that only shows while the profile is public, with a required website, an hourly rate as a money field and an email signature as a wysiwyg field.
- The booking form at `/booking`, a wizard in steps that checks each step on the server with `validate_steps`. The page passes `remember` to `<Form>`, so the values and the step, kept in the url as `?step=who`, survive a refresh. The extras step only shows for a stay of a week or more.
- The shipment form at `/shipment`, with a required PDF manifest, photos as a files field and barrels as a repeater. A barrel asks for its weight only when it is full. Save validates the uploaded files with `validate_with_files`.
- The contact form at `/contact`, with a recaptcha field, a submit button with an icon, a preview button that emits an event and a delete button that asks for confirmation and sends a `DELETE`. Google publishes no test keys for reCAPTCHA v3, so the demo never asks Google: the page stubs `window.grecaptcha` to answer `demo-token`, and `send_contact` fakes `siteverify` to accept only that token, for as long as it validates. That fake is application wide in Laravel Rust, so a `siteverify` call of another request at the same moment gets the demo answer too. Only this handler asks Google, so the demo is not affected, but never fake Google like this in a real application. Set any `RECAPTCHA_SITE_KEY` and `RECAPTCHA_SECRET_KEY` in `.env`, as `.env.example` does. With `laravel-vue-form-builder` 1.29.3 the form waits for the token before it posts, so the first save passes.

The demo needs `laravel-vue-form-builder` as a sibling checkout of this repository:

- `demo/vite.config.ts` resolves `@form-builder` to `../../laravel-vue-form-builder`. Set `VUE_FORM_BUILDER_PATH` to use another location.
- `demo/resources/css/app.css` has a Tailwind `@source` pointing at that same sibling path. Edit it by hand when the package lives elsewhere.

```shell
cd demo
cp .env.example .env
cargo run -- key:generate
npm install
npx vite build
cargo run -- serve
```

Then open `http://127.0.0.1:8000/profile`, `http://127.0.0.1:8000/booking`, `http://127.0.0.1:8000/shipment` or `http://127.0.0.1:8000/contact`. Save validates the form: invalid values come back with their messages under the fields, valid values redirect back to the form.

## Releasing

Releases are tagged on `main` without a `v`, such as `0.1.0`, after the version in `Cargo.toml` and the heading in `CHANGELOG.md` match. A tag matching `X.Y.Z` adds a manual `publish-crate` job to its pipeline. It fails when the tag differs from the `version` in `Cargo.toml` and otherwise runs `cargo publish --locked --features sqlite`.

Set a masked `CARGO_REGISTRY_TOKEN` CI/CD variable, from a crates.io token with the `publish-new` and `publish-update` scopes, before the first publish.

## License

MIT. See [LICENSE.md](LICENSE.md).
