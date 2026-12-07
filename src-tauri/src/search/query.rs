use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParsedSearchQuery {
    pub free_text: Vec<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub subject: Option<String>,
    pub filename: Option<String>,
    pub label: Option<String>,
    pub in_folder: Option<String>,
    pub after: Option<String>,
    pub before: Option<String>,
    pub newer_than: Option<String>,
    pub older_than: Option<String>,
    pub larger: Option<String>,
    pub smaller: Option<String>,
    pub has_attachment: bool,
    pub is_unread: bool,
    pub is_read: bool,
    pub is_starred: bool,
    pub is_important: bool,
}

/// Parses Gmail-style search queries supporting all common operators.
pub fn parse_search_query(input: &str) -> ParsedSearchQuery {
    let mut parsed = ParsedSearchQuery::default();
    for token in input.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if let Some(val) = lower.strip_prefix("from:") {
            parsed.from = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("to:") {
            parsed.to = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("subject:") {
            parsed.subject = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("filename:") {
            parsed.filename = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("label:") {
            parsed.label = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("in:") {
            parsed.in_folder = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("after:") {
            parsed.after = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("before:") {
            parsed.before = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("newer_than:") {
            parsed.newer_than = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("older_than:") {
            parsed.older_than = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("larger:") {
            parsed.larger = Some(val.to_string());
        } else if let Some(val) = lower.strip_prefix("smaller:") {
            parsed.smaller = Some(val.to_string());
        } else if lower == "has:attachment" {
            parsed.has_attachment = true;
        } else if lower == "is:unread" {
            parsed.is_unread = true;
        } else if lower == "is:read" {
            parsed.is_read = true;
        } else if lower == "is:starred" {
            parsed.is_starred = true;
        } else if lower == "is:important" {
            parsed.is_important = true;
        } else {
            parsed.free_text.push(token.to_string());
        }
    }
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_gmail_operators() {
        let q = parse_search_query(
            "from:ceo@company.com filename:pdf is:unread is:important newer_than:7d larger:1M label:finance in:inbox Q4 budget",
        );
        assert_eq!(q.from.as_deref(), Some("ceo@company.com"));
        assert_eq!(q.filename.as_deref(), Some("pdf"));
        assert!(q.is_unread);
        assert!(q.is_important);
        assert_eq!(q.newer_than.as_deref(), Some("7d"));
        assert_eq!(q.larger.as_deref(), Some("1m"));
        assert_eq!(q.label.as_deref(), Some("finance"));
        assert_eq!(q.in_folder.as_deref(), Some("inbox"));
        assert_eq!(q.free_text, vec!["Q4", "budget"]);
    }
}
