use ammonia::Builder;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct SanitizedHtml {
    pub html: String,
    pub blocked_remote_images: bool,
}

/// Sanitizes untrusted email HTML using `ammonia`.
/// Blocks JavaScript, iframes, forms, event handlers, and optionally strips external image sources.
pub fn sanitize_email_html(raw_html: &str, allow_remote_images: bool) -> SanitizedHtml {
    let mut blocked_remote_images = false;
    let mut builder = Builder::default();

    builder
        .link_rel(Some("noopener noreferrer nofollow"))
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid"]));

    if !allow_remote_images {
        // Detect if external image references exist so the UI can show a privacy banner
        let lower = raw_html.to_ascii_lowercase();
        if lower.contains("<img") && (lower.contains("http://") || lower.contains("https://")) {
            blocked_remote_images = true;
        }
        builder.rm_tags(["img"]);
    }

    let cleaned = builder.clean(raw_html).to_string();
    SanitizedHtml {
        html: cleaned,
        blocked_remote_images,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_script_and_event_handlers() {
        let dirty = r#"<p onclick="alert(1)">Hello</p><script>steal()</script><a href="javascript:alert(2)">Click</a>"#;
        let res = sanitize_email_html(dirty, false);
        assert!(!res.html.contains("<script"));
        assert!(!res.html.contains("onclick"));
        assert!(!res.html.contains("javascript:"));
        assert!(res.html.contains("Hello"));
    }

    #[test]
    fn blocks_remote_images_by_default() {
        let dirty = r#"<p>Body</p><img src="https://tracker.example/pixel.gif" />"#;
        let res = sanitize_email_html(dirty, false);
        assert!(res.blocked_remote_images);
        assert!(!res.html.contains("<img"));
    }
}
