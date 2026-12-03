use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Cursor};
use std::path::Path;

const CONFIG_LINE_MAX: usize = 12_287;
const CONNECTOR_NAME_MAX: usize = 63;
const INLINE_RULES_MAX: usize = 8_191;
const PATH_MAX: usize = 4_095;
const HEADER_TEXT_MAX: usize = 255;
const MAX_HEADER_COUNT: usize = 256;
const MAX_HEADER_NAME_SIZE: usize = 256;
const MAX_HEADER_VALUE_SIZE: usize = 8_192;
const MAX_TOTAL_HEADER_BYTES: usize = 65_536;
const MAX_EVENT_JSON_BYTES: usize = 16_384;
const MAX_TRANSACTION_ID_LENGTH: usize = 128;
const MAX_RULE_ID_LENGTH: usize = 128;
const MAX_LOG_MESSAGE_LENGTH: usize = 1_024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyMode {
    None,
    Buffered,
    Streaming,
}

impl BodyMode {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "buffered" => Some(Self::Buffered),
            "streaming" => Some(Self::Streaming),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase4Mode {
    Off,
    Safe,
    Strict,
}

impl Phase4Mode {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "safe" => Some(Self::Safe),
            "strict" => Some(Self::Strict),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub line: Option<usize>,
    pub message: String,
}

impl ConfigError {
    fn new(line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(formatter, "configuration line {line}: {}", self.message),
            None => formatter.write_str(&self.message),
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeConfig {
    pub connector_name: String,
    pub enabled: bool,
    pub use_error_log: bool,
    pub rules_inline: Option<String>,
    pub rules_file: Option<String>,
    pub rules_remote_key: Option<String>,
    pub rules_remote_url: Option<String>,
    pub transaction_id: Option<String>,
    pub transaction_id_header: String,
    pub event_path: Option<String>,
    pub phase4_mode: Phase4Mode,
    pub late_intervention_timeout_ms: usize,
    pub default_block_status: u16,
    pub default_error_status: u16,
    pub unsupported_status: u16,
    pub request_body_mode: BodyMode,
    pub response_body_mode: BodyMode,
    pub max_header_count: usize,
    pub max_header_name_size: usize,
    pub max_header_value_size: usize,
    pub max_total_header_bytes: usize,
    pub max_event_json_bytes: usize,
    pub max_transaction_id_length: usize,
    pub max_rule_id_length: usize,
    pub max_log_message_length: usize,
}

impl RuntimeConfig {
    pub fn from_path(connector_name: &str, path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let file = File::open(path)
            .map_err(|error| ConfigError::new(None, format!("cannot open config: {error}")))?;
        Self::from_reader(connector_name, BufReader::new(file))
    }

    pub fn parse_str(connector_name: &str, input: &str) -> Result<Self, ConfigError> {
        Self::from_reader(connector_name, Cursor::new(input.as_bytes()))
    }

    pub fn from_reader<R: BufRead>(
        connector_name: &str,
        mut reader: R,
    ) -> Result<Self, ConfigError> {
        let mut config = Self {
            connector_name: checked_text(connector_name, CONNECTOR_NAME_MAX, "connector_name")?,
            enabled: false,
            use_error_log: true,
            rules_inline: None,
            rules_file: None,
            rules_remote_key: None,
            rules_remote_url: None,
            transaction_id: None,
            transaction_id_header: "x-request-id".to_owned(),
            event_path: None,
            phase4_mode: Phase4Mode::Off,
            late_intervention_timeout_ms: 0,
            default_block_status: 403,
            default_error_status: 500,
            unsupported_status: 501,
            request_body_mode: BodyMode::Buffered,
            response_body_mode: BodyMode::None,
            max_header_count: MAX_HEADER_COUNT,
            max_header_name_size: MAX_HEADER_NAME_SIZE,
            max_header_value_size: MAX_HEADER_VALUE_SIZE,
            max_total_header_bytes: MAX_TOTAL_HEADER_BYTES,
            max_event_json_bytes: MAX_EVENT_JSON_BYTES,
            max_transaction_id_length: MAX_TRANSACTION_ID_LENGTH,
            max_rule_id_length: MAX_RULE_ID_LENGTH,
            max_log_message_length: MAX_LOG_MESSAGE_LENGTH,
        };
        if config.connector_name.is_empty() {
            return Err(ConfigError::new(None, "connector name is required"));
        }

        let mut raw_line = Vec::new();
        let mut line_number = 0;
        while read_line_bounded(&mut reader, &mut raw_line)
            .map_err(|error| ConfigError::new(Some(line_number + 1), error.to_string()))?
        {
            line_number += 1;
            let line = std::str::from_utf8(&raw_line)
                .map_err(|_| ConfigError::new(Some(line_number), "configuration is not UTF-8"))?;
            if line.as_bytes().contains(&0) {
                return Err(ConfigError::new(
                    Some(line_number),
                    "configuration contains a NUL byte",
                ));
            }
            config.parse_line(line, line_number)?;
        }
        config.validate()?;
        Ok(config)
    }

    fn parse_line(&mut self, line: &str, line_number: usize) -> Result<(), ConfigError> {
        let line = trim_ascii(line);
        if line.is_empty() || line.starts_with('#') {
            return Ok(());
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| ConfigError::new(Some(line_number), "expected key=value"))?;
        let key = trim_ascii(key);
        let value = trim_ascii(value);
        if key.is_empty() || value.is_empty() {
            return Err(ConfigError::new(
                Some(line_number),
                "configuration key and value must be nonempty",
            ));
        }
        let invalid = |message: &str| ConfigError::new(Some(line_number), message);

        match key {
            "enabled" => {
                self.enabled = parse_bool(value).ok_or_else(|| invalid("invalid enabled value"))?
            }
            "use_error_log" => {
                self.use_error_log =
                    parse_bool(value).ok_or_else(|| invalid("invalid use_error_log value"))?
            }
            "rules_inline" => self.rules_inline = Some(checked_text(value, INLINE_RULES_MAX, key)?),
            "rules_file" => self.rules_file = Some(checked_text(value, PATH_MAX, key)?),
            "rules_remote_key" => {
                self.rules_remote_key = Some(checked_text(value, HEADER_TEXT_MAX, key)?)
            }
            "rules_remote_url" => self.rules_remote_url = Some(checked_text(value, PATH_MAX, key)?),
            "transaction_id" => {
                self.transaction_id = Some(checked_text(value, HEADER_TEXT_MAX, key)?)
            }
            "transaction_id_header" => {
                self.transaction_id_header = checked_text(value, HEADER_TEXT_MAX, key)?
            }
            "event_path" | "phase4_event_log" => {
                self.event_path = Some(checked_text(value, PATH_MAX, key)?)
            }
            "request_body_mode" => {
                self.request_body_mode =
                    BodyMode::parse(value).ok_or_else(|| invalid("invalid request_body_mode"))?
            }
            "response_body_mode" => {
                self.response_body_mode =
                    BodyMode::parse(value).ok_or_else(|| invalid("invalid response_body_mode"))?
            }
            "phase4_mode" => {
                self.phase4_mode =
                    Phase4Mode::parse(value).ok_or_else(|| invalid("invalid phase4_mode value"))?
            }
            "late_intervention_timeout" => {
                self.late_intervention_timeout_ms =
                    parse_decimal(value, false).ok_or_else(|| {
                        invalid("late_intervention_timeout must be nonnegative milliseconds")
                    })?
            }
            "max_header_count" => {
                self.max_header_count =
                    parse_bounded_limit(value, MAX_HEADER_COUNT, key, line_number)?
            }
            "max_header_name_size" => {
                self.max_header_name_size =
                    parse_bounded_limit(value, MAX_HEADER_NAME_SIZE, key, line_number)?
            }
            "max_header_value_size" => {
                self.max_header_value_size =
                    parse_bounded_limit(value, MAX_HEADER_VALUE_SIZE, key, line_number)?
            }
            "max_total_header_bytes" => {
                self.max_total_header_bytes =
                    parse_bounded_limit(value, MAX_TOTAL_HEADER_BYTES, key, line_number)?
            }
            "max_event_json_bytes" => {
                self.max_event_json_bytes =
                    parse_bounded_limit(value, MAX_EVENT_JSON_BYTES, key, line_number)?
            }
            "default_block_status" => {
                self.default_block_status = parse_status(value)
                    .filter(|status| is_block_status(*status))
                    .ok_or_else(|| invalid("invalid default_block_status value"))?
            }
            "default_error_status" => {
                self.default_error_status = parse_status(value)
                    .filter(|status| is_error_status(*status))
                    .ok_or_else(|| invalid("invalid default_error_status value"))?
            }
            "request_body_limit" | "response_body_limit" | "body_limit_action" => {
                return Err(invalid(
                    "body limit keys were removed; configure native ModSecurity body directives",
                ))
            }
            _ => return Err(invalid(&format!("unknown configuration key: {key}"))),
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if !valid_config_text(&self.connector_name, CONNECTOR_NAME_MAX) {
            return Err(ConfigError::new(None, "invalid connector name"));
        }
        if !valid_config_text(&self.transaction_id_header, HEADER_TEXT_MAX)
            || self
                .rules_inline
                .as_deref()
                .is_some_and(|value| !valid_config_text(value, INLINE_RULES_MAX))
            || self
                .rules_file
                .as_deref()
                .is_some_and(|value| !valid_config_text(value, PATH_MAX))
            || self
                .rules_remote_key
                .as_deref()
                .is_some_and(|value| !valid_config_text(value, HEADER_TEXT_MAX))
            || self
                .rules_remote_url
                .as_deref()
                .is_some_and(|value| !valid_config_text(value, PATH_MAX))
            || self
                .transaction_id
                .as_deref()
                .is_some_and(|value| !valid_config_text(value, HEADER_TEXT_MAX))
            || self
                .event_path
                .as_deref()
                .is_some_and(|value| !valid_config_text(value, PATH_MAX))
        {
            return Err(ConfigError::new(None, "invalid configuration text"));
        }
        if self
            .rules_file
            .as_deref()
            .is_some_and(path_has_parent_reference)
        {
            return Err(ConfigError::new(
                None,
                "rule file path must not contain parent references",
            ));
        }
        if self.rules_remote_key.is_some() || self.rules_remote_url.is_some() {
            return Err(ConfigError::new(
                None,
                "remote rule loading is disabled by security policy",
            ));
        }
        if self.enabled && self.rules_inline.is_none() && self.rules_file.is_none() {
            return Err(ConfigError::new(
                None,
                "enabled connector requires inline or file rules",
            ));
        }
        if !is_block_status(self.default_block_status)
            || !is_error_status(self.default_error_status)
            || !is_error_status(self.unsupported_status)
        {
            return Err(ConfigError::new(None, "invalid HTTP status configuration"));
        }
        if self.max_header_count == 0
            || self.max_header_count > MAX_HEADER_COUNT
            || self.max_header_name_size == 0
            || self.max_header_name_size > MAX_HEADER_NAME_SIZE
            || self.max_header_value_size == 0
            || self.max_header_value_size > MAX_HEADER_VALUE_SIZE
            || self.max_total_header_bytes == 0
            || self.max_total_header_bytes > MAX_TOTAL_HEADER_BYTES
            || self.max_event_json_bytes == 0
            || self.max_event_json_bytes > MAX_EVENT_JSON_BYTES
            || self.max_transaction_id_length == 0
            || self.max_transaction_id_length > MAX_TRANSACTION_ID_LENGTH
            || self.max_rule_id_length == 0
            || self.max_rule_id_length > MAX_RULE_ID_LENGTH
            || self.max_log_message_length == 0
            || self.max_log_message_length > MAX_LOG_MESSAGE_LENGTH
        {
            return Err(ConfigError::new(None, "invalid resource limits"));
        }
        if self
            .event_path
            .as_deref()
            .is_some_and(|path| !safe_event_path(path))
        {
            return Err(ConfigError::new(
                None,
                "event_path must be normalized and contain no unsafe path segments",
            ));
        }
        Ok(())
    }
}

fn checked_text(value: &str, max_bytes: usize, key: &str) -> Result<String, ConfigError> {
    if value.len() > max_bytes || value.contains('\0') {
        return Err(ConfigError::new(
            None,
            format!("configuration value too long: {key}"),
        ));
    }
    Ok(value.to_owned())
}

fn valid_config_text(value: &str, max_bytes: usize) -> bool {
    !value.is_empty() && value.len() <= max_bytes && !value.contains('\0')
}

fn read_line_bounded<R: BufRead>(reader: &mut R, line: &mut Vec<u8>) -> io::Result<bool> {
    line.clear();
    let mut read_any = false;
    loop {
        let (count, has_newline) = {
            let available = reader.fill_buf()?;
            if available.is_empty() {
                return Ok(read_any);
            }
            let count = available
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(available.len(), |index| index + 1);
            if line.len().saturating_add(count) > CONFIG_LINE_MAX {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "configuration line is too long",
                ));
            }
            line.extend_from_slice(&available[..count]);
            (count, available[count - 1] == b'\n')
        };
        reader.consume(count);
        read_any = true;
        if has_newline {
            return Ok(true);
        }
    }
}

fn trim_ascii(value: &str) -> &str {
    value.trim_matches(|character| matches!(character, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'))
}

fn parse_bool(value: &str) -> Option<bool> {
    if ["on", "true", "1", "yes"]
        .iter()
        .any(|token| value.eq_ignore_ascii_case(token))
    {
        Some(true)
    } else if ["off", "false", "0", "no"]
        .iter()
        .any(|token| value.eq_ignore_ascii_case(token))
    {
        Some(false)
    } else {
        None
    }
}

fn parse_decimal(value: &str, require_positive: bool) -> Option<usize> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let parsed = value.bytes().try_fold(0usize, |result, byte| {
        result
            .checked_mul(10)?
            .checked_add(usize::from(byte - b'0'))
    })?;
    if require_positive && parsed == 0 {
        None
    } else {
        Some(parsed)
    }
}

fn parse_bounded_limit(
    value: &str,
    ceiling: usize,
    key: &str,
    line: usize,
) -> Result<usize, ConfigError> {
    parse_decimal(value, true)
        .filter(|parsed| *parsed <= ceiling)
        .ok_or_else(|| ConfigError::new(Some(line), format!("invalid {key} value")))
}

fn parse_status(value: &str) -> Option<u16> {
    let status = parse_decimal(value, true)?;
    u16::try_from(status)
        .ok()
        .filter(|status| (100..=599).contains(status))
}

fn is_error_status(status: u16) -> bool {
    (400..=599).contains(&status)
}

fn is_block_status(status: u16) -> bool {
    matches!(
        status,
        400 | 401
            | 403
            | 404
            | 405
            | 406
            | 408
            | 409
            | 410
            | 413
            | 415
            | 418
            | 422
            | 425
            | 429
            | 451
            | 500
            | 501
            | 502
            | 503
            | 504
    )
}

pub fn path_has_parent_reference(path: &str) -> bool {
    path.split(|character| character == '/' || character == '\\')
        .any(|segment| segment == "..")
}

fn safe_event_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() < PATH_MAX + 1
        && !path.ends_with('/')
        && !path
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte == b'\\')
        && !path.contains("//")
        && path != "."
        && path != ".."
        && !path.split('/').any(|segment| matches!(segment, "." | ".."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_runtime_defaults_and_supported_options() {
        let config = RuntimeConfig::parse_str(
            "lighttpd",
            " # test\n enabled = YES \nrules_file = /etc/modsecurity/rules.conf\n\
             request_body_mode=streaming\nphase4_mode=safe\nlate_intervention_timeout=0\n\
             max_header_count=128\ndefault_block_status=418\n",
        )
        .unwrap();
        assert!(config.enabled);
        assert_eq!(config.request_body_mode, BodyMode::Streaming);
        assert_eq!(config.phase4_mode, Phase4Mode::Safe);
        assert_eq!(config.late_intervention_timeout_ms, 0);
        assert_eq!(config.max_header_count, 128);
        assert_eq!(config.default_block_status, 418);
        assert_eq!(config.response_body_mode, BodyMode::None);
    }

    #[test]
    fn accepts_final_line_without_newline() {
        let config =
            RuntimeConfig::parse_str("nginx", "rules_inline=SecRuleEngine DetectionOnly").unwrap();
        assert_eq!(
            config.rules_inline.as_deref(),
            Some("SecRuleEngine DetectionOnly")
        );
    }

    #[test]
    fn rejects_remote_rules_even_when_disabled() {
        let error =
            RuntimeConfig::parse_str("apache", "rules_remote_url=https://example.invalid/rules")
                .unwrap_err();
        assert!(error.message.contains("remote rule loading is disabled"));
    }

    #[test]
    fn rejects_parent_references_in_rule_paths() {
        assert!(RuntimeConfig::parse_str("apache", "rules_file=../rules.conf").is_err());
        assert!(RuntimeConfig::parse_str("apache", "rules_file=C:\\..\\rules.conf").is_err());
    }

    #[test]
    fn rejects_removed_engine_body_limit_keys() {
        let error = RuntimeConfig::parse_str("apache", "request_body_limit=4096").unwrap_err();
        assert!(error.message.contains("body limit keys were removed"));
    }

    #[test]
    fn rejects_zero_or_over_ceiling_connector_limits() {
        assert!(RuntimeConfig::parse_str("apache", "max_header_count=0").is_err());
        assert!(RuntimeConfig::parse_str("apache", "max_header_count=257").is_err());
    }

    #[test]
    fn public_validation_rejects_mutated_resource_limits() {
        let mut config = RuntimeConfig::parse_str("apache", "").unwrap();
        config.max_log_message_length = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn public_validation_rejects_empty_or_nul_config_text() {
        let mut config = RuntimeConfig::parse_str("apache", "").unwrap();
        config.transaction_id_header.clear();
        assert!(config.validate().is_err());

        config.transaction_id_header = "x-id\0suffix".to_owned();
        assert!(config.validate().is_err());
    }

    #[test]
    fn rejects_invalid_block_status_and_event_path_segments() {
        assert!(RuntimeConfig::parse_str("apache", "default_block_status=302").is_err());
        assert!(RuntimeConfig::parse_str("apache", "event_path=/var/log/../events.jsonl").is_err());
    }
}
