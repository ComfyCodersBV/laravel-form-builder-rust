# Changelog

All notable changes to `tranquil-tools-form-builder` will be documented in this file.

## 0.5.0 - 2026-12-07
* `size:n` is ported, with Laravel's messages. It measures the value as `min` and `max` do: the number with a `numeric`, `integer` or `decimal` rule, the count with an `array` or `list` rule, the kilobytes of an upload, and otherwise the length of the text, also for a number. The measure must equal `n`. A `size` without a number is a definition error.
* `url` and `url:scheme,...` are ported with the pattern of Laravel's `Str::isUrl()` and its message, as Laravel Rust's own `url` rule accepts `http` and `https` only. A number, a boolean, a list or a map fails, as in Laravel.
* `regex:/pattern/modifiers` and `not_regex:/pattern/modifiers` are ported, with Laravel's message. The pattern keeps its PCRE delimiters and modifiers and is translated to the `regex` crate that Laravel Rust brings, so `\d` and `\w` are ASCII only without `u`, `$` also matches before a final line break, and `[` in a class is a plain character, as in PHP. A comma stays part of the pattern, as Laravel reads the whole text after `regex:`. POSIX classes such as `[:alpha:]` are Unicode with `u`, as in PHP. A pattern the `regex` crate cannot express, such as look-ahead, a back reference or a possessive quantifier, is a definition error, and so is what PCRE refuses, such as `\u`, `[\w-z]` or `a{70000}`. The README lists what still differs.
* A `charset` is read with the same translation of PHP's pattern `/^[0-9]*$/u`, so `\d`, `\w` and `\s` match Unicode as with PHP's `u`, a `/` is escaped as PHP escapes it, and `&&`, `--` and `~~` are plain characters. Before this the `regex` crate read the class as it is, so `a-z&&0-9` was an intersection.
* A zone before the time, such as `2026-12-07 UTC 14:30` or `2026-12-07 +01:00 14:30`, was read and then dropped, so the `date` rule, `before`, `after` and the other date comparisons compared the time in the application timezone. The zone now counts, as in PHP's `strtotime`. Zone abbreviations that PHP knows, such as `CET`, `cest` and `EST`, are read in any case with PHP's fixed offsets, offsets such as `+2`, `+130` and `GMT+01:00` are read, a `T` after spaces, as in `2026-12-07 T14:30`, starts the time, a second zone is ignored as in PHP, and an IANA name may have PHP's case, such as `Europe/london`, where only the database spelling was read. `europe/london` and `EUROPE/LONDON` still fail, as in PHP.
* The parity fixture covers `size` on texts, numbers with `integer` and `numeric`, and lists and maps with `array`, `url` with and without schemes on forty addresses, numbers, booleans, lists and maps, `regex` and `not_regex` with other delimiters, modifiers, ASCII and Unicode classes, a comma, comments, quoted text, counted repetitions, POSIX classes and numbers, a `charset` with `&&`, a `/` and `\d`, and zones before the time, abbreviations and zone names in other cases.

## 0.4.1 - 2026-12-07
* The parity fixture comes from PHP 1.31.0. Its props and validation are the same as those of PHP 1.28.2.
* PHP 1.29.0 can sanitise the html of a wysiwyg field on the server, opt in with `Wysiwyg::sanitize()`, `Wysiwyg::sanitizer()` or `form-builder.wysiwyg.sanitize`. It is off by default, so props and validation did not change. The crate does not sanitise, and the README now says so instead of claiming that PHP does not either: sanitise the html in your handler.
* PHP 1.30.0 and 1.31.0 change `UsesForm` form requests: normalized `validated()` and `safe()`, input preparation before the rules run, and a generated `make:form-request` that uses `UsesForm`. They also add `FormConfig::prepareInput()`. Laravel Rust has no form requests, so there is nothing to port, and `validate(&request)` already prepares the input and returns the normalized values.

## 0.4.0 - 2026-12-07
* The `date` rule accepts a time after the date, as Laravel's `date` rule does: `2026-12-07 14:30`, `2026-12-07T14:30`, `2026-12-07 14:30:00`, an ISO date time with seconds, a fraction and a `Z` or `+01:00` offset, and a zone name such as `Europe/Amsterdam`. The day must be a real calendar day, so `2026-02-30` fails. A text without a date, such as `14:30`, `now` or `tomorrow`, fails, as in Laravel. Before this the rule only accepted `Y-m-d`, so a date time field needed `date_format` or `DateBounds` instead.
* `in` on a field with an `array` rule checks every entry of a posted list or map, as Laravel does: each entry must be in the list, compared as text, and a nested list fails. Before this a list always failed `in`, so a multiple select or checkboxes field could not use `in`. Without an `array` rule a list still fails, as in Laravel.
* `required_if:field,value,...` and `required_unless:field,value,...` are ported, with Laravel's messages. They compare the posted value of the other field as Laravel does: `true` and `false` against a boolean or a field with a `boolean` rule, `null` against a missing or null field, and otherwise loosely, so `1` matches `"1"` and `"1.0"`. `required_if` passes when the other field is missing. A `*` in the other field name is replaced with the keys of the repeater row, as for the `exclude_*` rules. A rule without a field name and a value is a definition error.
* `charset("0-9")` on a text, email or password field sends `charset` and adds the new `Charset` rule, which serializes to `{"charset": "0-9"}` and fails a value outside `^[0-9]*$` with Laravel's `regex` message, as PHP's `Text::charset()` does. An empty value passes. A second `charset` replaces the first. A charset that is empty or does not compile is a definition error. The class is read by the `regex` crate, which differs from PCRE in a few ways, see the README.
* The README no longer says Laravel Rust has no method spoofing. Its `SpoofMethods` middleware reads `_method`, but not from a JSON body and in a multipart body only before the first file, so the step check and the save of a `PUT` or `PATCH` form with a file arrive as a `POST`.
* The parity fixture covers the `date` rule with times and zones, `after` and `after_or_equal` on date times, `in` on lists, maps, nested lists and numbers, with and without an `array` rule, `required_if` and `required_unless` against texts, numbers, booleans, null, a missing field, a list and a repeater row, and text and email fields with a `charset`, also in the props.

## 0.3.1 - 2026-12-07
* `marked_dates` passed a date whose `Y-m-d` part is not a real day, such as `2026-02-30`, `2026-02-30 10:00` or `2026-13-01`, unchanged to the renderer, while `disabled_dates` and the min and max date rules refuse such a date. A marked date or range end that is not a real calendar day is now a definition error, as PHP 1.28.1 does.
* `SafeHref::is_safe_file_url()` allowed every `data:image/` url, so a `data:image/svg+xml` url, which can run a script, stayed as the current url of a file or files field. It now only allows the raster types `png`, `jpeg`, `gif`, `webp`, `avif`, `bmp` and `x-icon`, followed by `;` or `,`, after the same clean-up as `SafeHref::is_safe()` and in any case, as PHP 1.28.2 does. A file field leaves a refused current file out, a files field keeps its name without the url.
* The parity fixture comes from PHP 1.28.2 and covers an svg `data:` url on a file and a files field. Its other props and validation are the same as those of PHP 1.28.0.

## 0.3.0 - 2026-12-07
* `Select::unique_in_repeater(true)` sends `uniqueInRepeater: true`, so the renderer hides an option from a select in a repeater row once another row chose it in the same field, as PHP 1.28.0 does. It adds no rule: add `distinct` to refuse a value chosen twice. `unique_in_repeater(false)` removes the flag.
* The parity fixture comes from PHP 1.28.0 and covers a select unique in its repeater and one whose flag is removed again.

## 0.2.1 - 2026-12-07
* A field with the same condition as its section, step or repeater, or whose condition chain repeats the condition of an enclosing section, no longer gets the same `exclude_unless` rule twice in `get_rules`. A child rule that repeats an enclosing `exclude_unless` is dropped, the rest keeps its order, as PHP 1.27.2 does. Rules without duplicates are unchanged.
* `enable_time(false)` removes `enableTime` from the schema, the same as `range(false)` and `touch_picker(false)`. Before this it left an earlier `enable_time(true)` in place, so `DateTime::make("at").enable_time(false)` still showed a time picker, as PHP 1.27.3 fixes too.
* A translatable locale without a known name is named after its code in upper case: `xx` gives "XX" and `xx_YY` gives "XX_YY", as PHP 1.27.3 does. Before this an unknown language with a region became "Xx". Known languages keep their name.
* The parity fixture comes from PHP 1.27.3 and covers a date time field with `enable_time(false)` and a translatable locale `xx_YY`.

## 0.2.0 - 2026-12-05
* `min_date_from` and `max_date_from` on a date or date time field send `minDateFrom` and `maxDateFrom`, so the renderer limits the calendar to the days on or after (or on or before) the current value of another field, as PHP 1.27.0 does. A name without text is a definition error.
* `DateBounds` with `validate_bounds` checks a bound from another field on the calendar date of that field's posted value, read from the same repeater row inside a repeater. Next to a fixed `min_date` or `max_date` the stricter bound wins and is named in the message. An empty or unreadable other field leaves the fixed bound or no limit.
* The parity fixture comes from PHP 1.27.0 and covers a bound from another field next to fixed bounds and inside a repeater row.

## 0.1.4 - 2026-12-04
* `Wysiwyg::editor` loads the provider's options of the chosen editor, as PHP 1.26.11 does. Before this `editor("trix")` kept the options of the default editor, so a Trix field got the Quill toolbar. An editor without options in the provider sends no `options`. Options set with `options()` win in either order.
* The parity fixture comes from PHP 1.26.11. A non-themed fixture run no longer creates an empty `trix` entry in the PHP config, so it matches a provider without `trix` options.

## 0.1.3 - 2026-12-04
* `options_for` reads the value of an option row the same way as a disabled option: the `option_value` column, then `value`, then the key of a row in a map, as PHP 1.26.9 does. Before this the `DependentOption` rule only read the `option_value` column, so rows that carry their value under `value` were refused for every choice.
* A row in a map without a value in `option_groups` or `options_for` sends its key under the `option_value` column, so the frontend can select it, as PHP 1.26.9 does. Separator rows, rows in a list and plain options in a map are unchanged.
* Separate radios grouped into one keep a radio with `value(false)`, and mark a radio disabled only when its `disabled` value is truthy, as PHP 1.26.9 does. Before this the `false` value was dropped and `"disabled": false` gave a disabled option.
* `Money::min_value` and `Money::max_value` keep the amount in major units and convert it to minor units when the rule and the schema are built, as PHP 1.26.10 does. Before this `max_value(5).currency("JPY")` allowed 500 yen instead of 5.
* A money bound between two minor units rounds inwards: up for the minimum, down for the maximum, after rounding to 6 decimals, as PHP 1.26.10 does. Before this `currency("JPY").max_value(5.5)` allowed 6 yen.
* `MoneyBounds` checks every amount the `integer` rule accepts, as PHP 1.26.10 does. Before this an amount with surrounding whitespace, a plus sign, a whole float or `true` skipped the bounds check and passed validation.
* The parity fixture comes from PHP 1.26.10.

## 0.1.2 - 2026-12-04
* The README links to the docs on docs.comfycoders.nl.
* The README says that the crate depends on `laravel-rust` 0.1.5 exactly, as its `Cargo.toml` pins it, instead of 0.1.4 and later.
* `DateBounds` fails a value it cannot read as a date with Laravel's `date` message, as PHP 1.26.7 does. A readable value is a `Y-m-d` date, optionally followed by a space or `T`, an `H:i` time, seconds with a fraction and a `Z` or `+02:00` offset. Relative text such as `tomorrow` or `2026-10-12 +1 day` and values that are no text, such as a number or a nested list, fail too. `null` and an empty text still pass, also as the start or end of a range.
* A bound keeps working when it starts with a `Y-m-d` date: its time counts only when it has that shape, otherwise the bound compares on its date.
* `validate_bounds` on a date time field with a `timezone` (or the provider's `date_timezone`) compares a bound with a time in the field's timezone instead of the application timezone, as PHP 1.26.7 does. A field in `Date::BROWSER_TIMEZONE` keeps comparing in the application timezone, as PHP 1.26.8 does.
* Calling `min` or `max` on a time field again replaces its `after_or_equal` or `before_or_equal` rule in place instead of adding a second one, as PHP 1.26.7 does.
* The parity fixture comes from PHP 1.26.8 and covers unreadable dates, bounds in the field's timezone and in the browser timezone, and time bounds set twice.

## 0.1.1 - 2026-12-04
* The crate metadata and the README link to the public GitHub repositories instead of the private GitLab ones, ahead of the first release on crates.io.

## 0.1.0 - 2026-12-03
* First release: a Laravel Rust port of the form options and simple fields of `tranquil-tools/laravel-form-builder`.
  It renders the same props as the PHP package 1.26.6, so the Vue renderer `laravel-vue-form-builder` displays them unchanged.
* `FormConfig` with `id`, `action`, `method`, `class`, `fill`, `locale`, `reset_on_success`, `submit_on_change`, `validate_steps`, `fill_from_query`, `labels_as_attributes`, `columns`, `step_param` and `error_bag`, and schema version `1.20`.
* `FormDefinition` derives the form id from its type name, as PHP does from the class name.
* The text, textarea, email, password, hidden, number, checkbox, toggle and color fields, with every option the PHP fields send.
* `when` and `condition` show a field only when another field holds a value, including the condition chain of the PHP package.
* `FormBuilderServiceProvider` sets the theme, the required indicator and the locale, the `form-builder` config of the PHP package.
* Definition errors, such as a reserved field name, come from `render` as `Error::Definition`.
* Validation through the validator of Laravel Rust: `get_rules`, `get_attributes`, `validate`, `validate_input` and `removal_requested`, with the rule order, the `exclude_unless` rules of conditions, the uppercase preparation, the labels as attributes and the error bag of the PHP package. `FormDefinition::validate` validates a request with a definition.
* `FormBuilderServiceProvider::labels_as_attributes` sets the default for every form.
* `min_value`, `max_value` and `unsigned` on a number field add `nullable` and `numeric`, as PHP 1.26.2 does, so the bounds compare numbers.
* The demo profile form saves through its validation and shows the messages under its fields.
* The date, date time and time fields, with every option the PHP fields send, the `AvailableDate` and `DateBounds` rules and their English and Dutch messages.
* The `date_format`, `after`, `after_or_equal`, `before`, `before_or_equal` and `date_equals` rules, compared as Laravel compares them, also with a literal date.
* A date time field with a timezone returns its values in the application timezone, as PHP's `normalizeValues()` does.
  A timezone that is not an IANA name is a definition error.
* `FormBuilderServiceProvider` sets the application timezone and the `form-builder.dates` config: `date_display_format`, `date_timezone`, `validate_date_bounds`, `week_starts_on`, `week_numbers` and `marked_dates_url`.
* `get_rules` takes the settings, as `get_attributes` does.
* The demo profile form has a birthday, a call time and a next call date time.
* The select, radio, radios, checkboxes, tags and key value fields, with every option the PHP fields send.
* The `DependentOption` and `DisabledOption` rules, so a select accepts only an option of the value the field it depends on holds, and no disabled option.
* Separate radios with a value and the same name become one `radios` group, as PHP's `Radio::normalize()` does.
* `SafeHref::is_safe()` checks radio links as PHP 1.26.4 does: it drops control characters and spaces around a link and tabs and newlines inside it before it checks the scheme, so `"java\tscript:alert(1)"` is not safe. `SafeHref::is_safe_file_url()` also allows `data:image/` urls, for the file fields.
* A tags field splits a text into entries before validation, validates every entry and returns its entries trimmed, without blanks and duplicates.
* `FormBuilderServiceProvider::masked_key_pattern` sets the default masked key pattern of the key value fields.
* The demo profile form has a country, a city that depends on it, contact checkboxes and interests as tags.
* The money field, with its currency, decimals, locale and bounds in minor units, and the `MoneyBounds` rule with its English and Dutch messages.
  The bounds are named with the currency symbols and patterns of ICU for the `en`, `en-US`, `en-GB`, `nl`, `nl-NL` and `nl-BE` locales.
* The translatable field, with its locales, required locales, the field per locale, its nested rules and the names of its locales in the messages.
* The wysiwyg field, with its editor, options and profiles.
* The display field, which shows content and sends no value.
* `FormBuilderServiceProvider` sets the `money`, `translatable` and `wysiwyg` config: `money_currency`, `translatable_locales`, `translatable_locale_names`, `wysiwyg_editor`, `wysiwyg_editor_options` and `wysiwyg_profile`.
* The demo profile form has an hourly rate as a money field and an email signature as a wysiwyg field.
* An `array` or `list` field with rules for its keys returns only the keys it validated, as Laravel does, so a translatable value posted as a list is left out.
* A money amount or bound that does not fit a 64-bit integer is a definition error. PHP 8.5 warns "not representable as an int" when it casts one, and Laravel's error handler turns that warning into an `ErrorException`.
* The section and step fields, with their title, description, columns and the fields inside, also nested sections.
  The fields inside are filled, validated and returned as fields of the form, a hidden section excludes them from validation, and the condition chain follows sections as in PHP.
* `validate` answers a precognitive request, such as the step check of a form with `validate_steps`, as Laravel's `HandlePrecognitiveRequests` middleware does: it validates only the fields in `Precognition-Validate-Only` and returns a `204` when they are valid, so a handler that calls `validate` before it saves does not save the form.
* A tags field with a label that its condition hides is left out of validation, instead of failing with a `500`.
* The demo profile form shows its fields in sections, with a public profile section that hides while the profile is private, and the demo has a booking wizard in steps that checks each step on the server.
* The `422` of an invalid precognitive request has the `Precognition: true` and `Vary: Precognition` headers, as in Laravel.
* The file and files fields, with `accept`, `preview`, `multiple`, `removable`, `remove_flag`, the current file and the current files of a files field, and `file_rules` for every uploaded file. An unsafe current url is left out, a `data:image/` url is kept.
* The repeater field, with the fields of a row, its options and the `name.*.field` rules of those fields, conditions within a row included.
* Wildcard rules are expanded over the posted values as Laravel's `ValidationRuleParser` does, so a repeater row returns only its validated fields and a precognitive request may name a row, such as `rows.1.name`, or all rows, such as `rows.*.name`.
* `validate_with_files` validates the uploaded files of a multipart request with the `file`, `image`, `mimes`, `mimetypes`, `extensions`, `min`, `max` and `between` rules, and returns them next to the values in a `ValidatedForm`.
* `removal_requested` reads the remove flag of a file field, and `removed_keys` returns the current files of a files field that the request removes.
* Rule lookups do not compare every rule with every repeater row, and validation stops at 20,000 expanded fields with a validation error.
* A repeater row that holds only files stays in the validated values as an empty map, and a posted upload marker is removed from the input.
* `laravel-rust` is pinned to `=0.1.5`, because the uploads use its private `Project` trait.
* The demo has a shipment form with a manifest upload, photos and barrels in a repeater.
* `accept` on a files field, or on a file field with `multiple`, puts its `mimetypes` rule on every file, under `name.*` after the `file_rules`, as PHP 1.26.5 does. A second `accept` replaces the rule of the first.
* A file or files field with rules but without `required` or `nullable` gets `nullable` in front, so an optional file may stay empty, also in a repeater row.
* A repeater row field without rules gets an empty rule list and stays in the validated row, and the fields of a section in a row get their rules, with conditions on the same row. The form, a section and a repeater build their rules with one pass, as PHP's `FieldTree::rules()` does.
* Repeater rows are prepared and normalized with the fields of the row, those of a section included: tags, a date time with a timezone and money come back as fields of the form do.
* `min` and `max` on a repeater add `min:N` and `max:N` after its own rules, so the server checks the number of rows.
* `get_attributes` names the fields of a repeater row with the row prefix, such as `barrels.*.kind`, and a message of an expanded field uses that label, or else the path of the field, as Laravel does.
* A null files field without rules of its own passes the rules of its files, as in Laravel.
* The button, submit and delete button fields, with every option the PHP fields send, their English and Dutch default labels and confirmation, and the provider's `submit_icon`.
* The recaptcha field and its `recaptcha:action,score` rule, which verifies the token with Google's `siteverify` as PHP's `RecaptchaRule` does, with its English and Dutch message. A token longer than 4096 bytes, an answer that takes longer than 5 seconds and a token outside a running application fail.
* `FormBuilderServiceProvider` sets the `form-builder.recaptcha` config: `recaptcha_site_key`, `recaptcha_secret_key`, `recaptcha_enabled`, `recaptcha_default_action` and `recaptcha_default_score`, and reads `RECAPTCHA_SITE_KEY`, `RECAPTCHA_SECRET_KEY` and `RECAPTCHA_ENABLED` from the environment. `recaptcha_script()` is PHP's `FormBuilder::recaptchaJs()`.
* The `make:form` command writes a form definition from a stub, which an application `stubs/form.stub` replaces. It refuses a name that would not compile: a Rust keyword as module or folder, or a name the stub uses.
* The demo has a contact form with a recaptcha field, a submit button, a button that emits an event and a delete button.
* The `recaptcha` rule is implicit, as in PHP 1.26.6: a missing, `null`, whitespace or non-text token fails with the `validation-failed` message without asking Google. With reCAPTCHA turned off a missing token still passes.
* A missing secret key fails with the `not-configured` message, in English or Dutch, as PHP 1.26.6 reports the real reason.
* An answer from Google fails unless it is a JSON object with `success` set to the boolean `true` and a `score` that is a number or missing, as PHP 1.26.6 checks it.
* An unsafe `delete_url` is left out of a button, a submit button and a delete button, as PHP 1.26.6 does. A button with an unsafe delete url still cannot emit an event.
* `recaptcha_script()` encodes the site key as PHP's `rawurlencode()` and leaves the tag out for the site key `0`, as PHP 1.26.6 does.
