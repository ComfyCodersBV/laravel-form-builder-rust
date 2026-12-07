use laravel::validation::Rule;
use laravel::validation::regex::{Regex, RegexBuilder};

use super::compiled::compiled;

const MESSAGE: &str = "The :attribute field must be a valid URL.";

const PROTOCOLS: &str = r"aaa|aaas|about|acap|acct|acd|acr|adiumxtra|adt|afp|afs|aim|amss|android|appdata|apt|ark|attachment|aw|barion|beshare|bitcoin|bitcoincash|blob|bolo|browserext|calculator|callto|cap|cast|casts|chrome|chrome-extension|cid|coap|coap\+tcp|coap\+ws|coaps|coaps\+tcp|coaps\+ws|com-eventbrite-attendee|content|conti|crid|cvs|dab|data|dav|diaspora|dict|did|dis|dlna-playcontainer|dlna-playsingle|dns|dntp|dpp|drm|drop|dtn|dvb|ed2k|elsi|example|facetime|fax|feed|feedready|file|filesystem|finger|first-run-pen-experience|fish|fm|ftp|fuchsia-pkg|geo|gg|git|gizmoproject|go|gopher|graph|gtalk|h323|ham|hcap|hcp|http|https|hxxp|hxxps|hydrazone|iax|icap|icon|im|imap|info|iotdisco|ipn|ipp|ipps|irc|irc6|ircs|iris|iris\.beep|iris\.lwz|iris\.xpc|iris\.xpcs|isostore|itms|jabber|jar|jms|keyparc|lastfm|ldap|ldaps|leaptofrogans|lorawan|lvlt|magnet|mailserver|mailto|maps|market|message|mid|mms|modem|mongodb|moz|ms-access|ms-browser-extension|ms-calculator|ms-drive-to|ms-enrollment|ms-excel|ms-eyecontrolspeech|ms-gamebarservices|ms-gamingoverlay|ms-getoffice|ms-help|ms-infopath|ms-inputapp|ms-lockscreencomponent-config|ms-media-stream-id|ms-mixedrealitycapture|ms-mobileplans|ms-officeapp|ms-people|ms-project|ms-powerpoint|ms-publisher|ms-restoretabcompanion|ms-screenclip|ms-screensketch|ms-search|ms-search-repair|ms-secondary-screen-controller|ms-secondary-screen-setup|ms-settings|ms-settings-airplanemode|ms-settings-bluetooth|ms-settings-camera|ms-settings-cellular|ms-settings-cloudstorage|ms-settings-connectabledevices|ms-settings-displays-topology|ms-settings-emailandaccounts|ms-settings-language|ms-settings-location|ms-settings-lock|ms-settings-nfctransactions|ms-settings-notifications|ms-settings-power|ms-settings-privacy|ms-settings-proximity|ms-settings-screenrotation|ms-settings-wifi|ms-settings-workplace|ms-spd|ms-sttoverlay|ms-transit-to|ms-useractivityset|ms-virtualtouchpad|ms-visio|ms-walk-to|ms-whiteboard|ms-whiteboard-cmd|ms-word|msnim|msrp|msrps|mss|mtqp|mumble|mupdate|mvn|news|nfs|ni|nih|nntp|notes|ocf|oid|onenote|onenote-cmd|opaquelocktoken|openpgp4fpr|pack|palm|paparazzi|payto|pkcs11|platform|pop|pres|prospero|proxy|pwid|psyc|pttp|qb|query|redis|rediss|reload|res|resource|rmi|rsync|rtmfp|rtmp|rtsp|rtsps|rtspu|s3|secondlife|service|session|sftp|sgn|shttp|sieve|simpleledger|sip|sips|skype|smb|sms|smtp|snews|snmp|soap\.beep|soap\.beeps|soldat|spiffe|spotify|ssh|steam|stun|stuns|submit|svn|tag|teamspeak|tel|teliaeid|telnet|tftp|tg|things|thismessage|tip|tn3270|tool|ts3server|turn|turns|tv|udp|unreal|urn|ut2004|v-event|vemmi|ventrilo|videotex|vnc|view-source|wais|webcal|wpid|ws|wss|wtai|wyciwyg|xcon|xcon-userid|xfire|xmlrpc\.beep|xmlrpc\.beeps|xmpp|xri|ymsgr|z39\.50|z39\.50r|z39\.50s";

const IPV4_PART: &str = r"(?:25[0-5]|(?:[1-9]|1[0-9]|2[0-4])?[0-9])";

pub(crate) fn url_rule(protocols: &[String]) -> Result<Rule, String> {
    let protocols = match protocols {
        [] => PROTOCOLS.to_owned(),
        protocols => protocols.join("|"),
    };

    compiled(format!("url:{protocols}"), || {
        compile(&protocols).map(|pattern| Rule::from(pattern).message(MESSAGE))
    })
}

fn compile(protocols: &str) -> Result<Regex, String> {
    RegexBuilder::new(&pattern(protocols))
        .case_insensitive(true)
        .ignore_whitespace(true)
        .size_limit(1 << 26)
        .build()
        .map_err(|error| format!("names protocols that do not form a regular expression: {error}"))
}

fn pattern(protocols: &str) -> String {
    format!(
        r"\A
        (?:{protocols})://
        (((?:[_.\pL\pN-]|%[0-9A-Fa-f]{{2}})+:)?((?:[_.\pL\pN-]|%[0-9A-Fa-f]{{2}})+)@)?
        (
            (?:
                (?:
                    (?:[\pL\pN\pS\pM\-_]+\.)+
                    (?:
                        (?:xn--[a-z0-9-]+)
                        |
                        (?:[\pL\pN\pM]+)
                    )
                )
                    |
                [a-z0-9\-_]+
            )\.?
                |
            \d{{1,3}}\.\d{{1,3}}\.\d{{1,3}}\.\d{{1,3}}
                |
            \[ {ipv6} \]
        )
        (:[0-9]+)?
        (?:/ (?:[\pL\pN\-._~!$&'()*+,;=:@]|%[0-9A-Fa-f]{{2}})* )*
        (?:\? (?:[\pL\pN\-._~!$&'\[\]()*+,;=:@/?]|%[0-9A-Fa-f]{{2}})* )?
        (?:\# (?:[\pL\pN\-._~!$&'()*+,;=:@/?]|%[0-9A-Fa-f]{{2}})* )?
        \n?\z",
        ipv6 = ipv6_pattern(),
    )
}

fn ipv6_pattern() -> String {
    let group = "[0-9a-f]{1,4}";
    let ipv4 = format!(r"(?:{IPV4_PART}\.){{3}}{IPV4_PART}");
    let tail = format!("(?:{group}:{group}|{ipv4})");
    let forms = [
        format!("(?:{group}:){{6}}{tail}"),
        format!("::(?:{group}:){{5}}{tail}"),
        format!("(?:{group})?::(?:{group}:){{4}}{tail}"),
        format!("(?:(?:{group}:){{0,1}}{group})?::(?:{group}:){{3}}{tail}"),
        format!("(?:(?:{group}:){{0,2}}{group})?::(?:{group}:){{2}}{tail}"),
        format!("(?:(?:{group}:){{0,3}}{group})?::{group}:{tail}"),
        format!("(?:(?:{group}:){{0,4}}{group})?::{tail}"),
        format!("(?:(?:{group}:){{0,5}}{group})?::{group}"),
        format!("(?:(?:{group}:){{0,6}}{group})?::"),
    ];

    format!("(?:{})", forms.join("|"))
}
