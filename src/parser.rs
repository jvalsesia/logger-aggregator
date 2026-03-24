use nom::{
    bytes::complete::{tag, take_until, take_while1},
    character::complete::space1,
    IResult,
};

use crate::types::{LogEntry, LogLevel};

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
pub enum ParseError {
    /// The line does not match the expected structure.
    Malformed,
    /// The structure was valid but the level token is not recognised.
    UnknownLevel(String),
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Malformed => write!(f, "malformed log line"),
            ParseError::UnknownLevel(s) => write!(f, "unknown log level: {s}"),
        }
    }
}

impl std::error::Error for ParseError {}

// ---------------------------------------------------------------------------
// nom combinator (zero-copy: all slices borrow from `input`)
// ---------------------------------------------------------------------------

/// Internal nom parser. Returns (timestamp, level_str, service, message).
/// No allocations — every &str is a slice into the original input.
fn nom_parse(input: &str) -> IResult<&str, (&str, &str, &str, &str)> {
    // 1. Timestamp — runs until the first whitespace.
    let (input, timestamp) = take_while1(|c: char| !c.is_whitespace())(input)?;
    let (input, _) = space1(input)?;

    // 2. Level token — runs until the next whitespace.
    let (input, level_str) = take_while1(|c: char| !c.is_whitespace())(input)?;
    let (input, _) = space1(input)?;

    // 3. Service name — content inside "[…]".
    let (input, _) = tag("[")(input)?;
    let (input, service) = take_until("]")(input)?;
    let (input, _) = tag("]")(input)?;
    let (input, _) = space1(input)?;

    // 4. Message — everything that remains (no allocation, just a slice).
    let message = input;

    Ok(("", (timestamp, level_str, service, message)))
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Parse a single, newline-stripped log line into a zero-copy [`LogEntry`].
///
/// Returns [`ParseError::Malformed`] when the structural shape is wrong and
/// [`ParseError::UnknownLevel`] when the level token is not one of the five
/// recognised values (TRACE / DEBUG / INFO / WARN / ERROR).
pub fn parse_log_line(input: &str) -> Result<LogEntry<'_>, ParseError> {
    let (_, (timestamp, level_str, service, message)) =
        nom_parse(input).map_err(|_| ParseError::Malformed)?;

    let level = LogLevel::from_str(level_str)
        .ok_or_else(|| ParseError::UnknownLevel(level_str.to_owned()))?;

    Ok(LogEntry { timestamp, level, service, message })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::LogLevel;

    // --- Happy-path tests ---------------------------------------------------

    #[test]
    fn parses_info_line() {
        let line = "2026-03-23T14:45:01Z INFO [auth_service] User login successful: id=9928";
        let entry = parse_log_line(line).unwrap();
        assert_eq!(entry.timestamp, "2026-03-23T14:45:01Z");
        assert_eq!(entry.level, LogLevel::Info);
        assert_eq!(entry.service, "auth_service");
        assert_eq!(entry.message, "User login successful: id=9928");
    }

    #[test]
    fn parses_warn_line() {
        let line = "2026-03-23T14:45:05Z WARN [db_pool] Connection latency exceeding 50ms";
        let entry = parse_log_line(line).unwrap();
        assert_eq!(entry.level, LogLevel::Warn);
        assert_eq!(entry.service, "db_pool");
    }

    #[test]
    fn parses_error_line() {
        let line = "2026-03-23T14:45:10Z ERROR [api_gateway] 500 Internal Server Error on /v1/upload";
        let entry = parse_log_line(line).unwrap();
        assert_eq!(entry.level, LogLevel::Error);
        assert_eq!(entry.service, "api_gateway");
        assert_eq!(entry.message, "500 Internal Server Error on /v1/upload");
    }

    #[test]
    fn parses_debug_line() {
        let line = "2026-03-23T14:46:00Z DEBUG [cache] Cache miss for key=user:9928";
        let entry = parse_log_line(line).unwrap();
        assert_eq!(entry.level, LogLevel::Debug);
    }

    #[test]
    fn parses_trace_line() {
        let line = "2026-03-23T14:46:01Z TRACE [runtime] poll called on future";
        let entry = parse_log_line(line).unwrap();
        assert_eq!(entry.level, LogLevel::Trace);
    }

    // Zero-copy: slices must point into the original buffer, not new heap memory.
    #[test]
    fn slices_point_into_original_buffer() {
        let line = "2026-03-23T14:45:01Z INFO [auth_service] login ok";
        let entry = parse_log_line(line).unwrap();
        // The timestamp slice must be a sub-slice of `line`.
        let line_start = line.as_ptr() as usize;
        let line_end   = line_start + line.len();
        let ts_start   = entry.timestamp.as_ptr() as usize;
        assert!(ts_start >= line_start && ts_start < line_end,
            "timestamp slice does not point into the original buffer");
    }

    // --- Malformed-line tests -----------------------------------------------

    #[test]
    fn rejects_empty_input() {
        assert_eq!(parse_log_line(""), Err(ParseError::Malformed));
    }

    #[test]
    fn rejects_missing_service_brackets() {
        let line = "2026-03-23T14:45:01Z INFO auth_service login ok";
        assert_eq!(parse_log_line(line), Err(ParseError::Malformed));
    }

    #[test]
    fn rejects_missing_message() {
        // No space + message after the closing bracket.
        let line = "2026-03-23T14:45:01Z INFO [auth_service]";
        assert_eq!(parse_log_line(line), Err(ParseError::Malformed));
    }

    #[test]
    fn rejects_unknown_level() {
        let line = "2026-03-23T14:45:01Z VERBOSE [svc] msg";
        assert_eq!(
            parse_log_line(line),
            Err(ParseError::UnknownLevel("VERBOSE".to_owned()))
        );
    }

    #[test]
    fn rejects_only_timestamp() {
        assert_eq!(parse_log_line("2026-03-23T14:45:01Z"), Err(ParseError::Malformed));
    }
}
