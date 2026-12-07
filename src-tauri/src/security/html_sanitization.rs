use ammonia::Builder;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct SanitizedHtml {
    pub html: String,
    pub blocked_remote_images: bool,
}

fn is_allowed_remote_image_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return false;
    };
    matches!(parsed.scheme(), "http" | "https")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.host_str().is_some()
}

/// Rewrites active `src="..."` attributes on `<img>` tags in already-sanitized HTML
/// into `data-remote-src="..."` so remote images cannot load until explicit user consent.
fn rewrite_img_src_to_data_remote(sanitized: &str) -> (String, bool) {
    let mut out = String::with_capacity(sanitized.len());
    let mut rest = sanitized;
    let mut blocked_any = false;

    while let Some(pos) = rest.to_ascii_lowercase().find("<img") {
        out.push_str(&rest[..pos]);
        let after_lt = &rest[pos..];
        let Some(gt_rel) = after_lt.find('>') else {
            out.push_str(after_lt);
            return (out, blocked_any);
        };
        let tag = &after_lt[..=gt_rel];
        let lower_tag = tag.to_ascii_lowercase();

        if let Some(src_idx) = find_attr_src(&lower_tag) {
            let after_eq = &tag[src_idx..];
            if let Some((quote_char, val_start, val_end)) = extract_attr_value(after_eq) {
                let raw_url = &after_eq[val_start..val_end];
                let decoded_url = raw_url.replace("&amp;", "&");
                let attr_prefix = &tag[..src_idx - 4]; // before `src=`
                let attr_suffix = &after_eq[val_end + usize::from(quote_char != '\0')..];

                if is_allowed_remote_image_url(&decoded_url) {
                    blocked_any = true;
                    out.push_str(attr_prefix);
                    out.push_str("data-remote-src=\"");
                    out.push_str(raw_url);
                    out.push('"');
                    out.push_str(attr_suffix);
                } else {
                    // Strip non-http(s) / malformed src
                    out.push_str(attr_prefix.trim_end());
                    out.push_str(attr_suffix);
                }
            } else {
                out.push_str(tag);
            }
        } else {
            out.push_str(tag);
        }

        rest = &after_lt[gt_rel + 1..];
    }
    out.push_str(rest);
    (out, blocked_any)
}

fn find_attr_src(lower_tag: &str) -> Option<usize> {
    let bytes = lower_tag.as_bytes();
    let mut i = 4; // skip "<img"
    while i + 4 <= bytes.len() {
        if bytes[i].is_ascii_whitespace() && lower_tag[i + 1..].starts_with("src=") {
            return Some(i + 5); // index right after `src=`
        }
        i += 1;
    }
    None
}

fn extract_attr_value(after_eq: &str) -> Option<(char, usize, usize)> {
    let mut chars = after_eq.char_indices();
    let (_, first) = chars.next()?;
    if first == '"' || first == '\'' {
        for (idx, ch) in chars {
            if ch == first {
                return Some((first, 1, idx));
            }
        }
        None
    } else {
        let end = after_eq
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .unwrap_or(after_eq.len());
        Some(('\0', 0, end))
    }
}

/// Sanitizes untrusted email HTML using `ammonia`.
/// Blocks JavaScript, iframes, forms, event handlers, and keeps remote images
/// inert in `data-remote-src` until the user explicitly consents.
pub fn sanitize_email_html(raw_html: &str, allow_remote_images: bool) -> SanitizedHtml {
    let mut builder = Builder::default();

    let mut tag_attrs: HashMap<&str, HashSet<&str>> = HashMap::new();
    tag_attrs.insert(
        "img",
        HashSet::from(["src", "alt", "width", "height", "title"]),
    );

    builder
        .link_rel(Some("noopener noreferrer nofollow"))
        .add_tags(["img"])
        .tag_attributes(tag_attrs)
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid"]));

    let cleaned = builder.clean(raw_html).to_string();

    if allow_remote_images {
        return SanitizedHtml {
            html: cleaned,
            blocked_remote_images: false,
        };
    }

    let (rewritten, blocked_remote_images) = rewrite_img_src_to_data_remote(&cleaned);
    SanitizedHtml {
        html: rewritten,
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
    fn blocks_https_and_http_images_into_data_remote_src_until_consent() {
        let dirty = r#"<p>Body</p><img src="https://cdn.example/logo.png" alt="Logo" /><img src="http://legacy.example/banner.jpg" />"#;
        let res = sanitize_email_html(dirty, false);
        assert!(res.blocked_remote_images);
        assert!(!res.html.contains(" src=\"http"));
        assert!(res
            .html
            .contains("data-remote-src=\"https://cdn.example/logo.png\""));
        assert!(res
            .html
            .contains("data-remote-src=\"http://legacy.example/banner.jpg\""));
    }

    #[test]
    fn blocks_tracking_pixels_by_default() {
        let dirty =
            r#"<p>Hi</p><img src="https://track.example/pixel.gif?id=123" width="1" height="1" />"#;
        let res = sanitize_email_html(dirty, false);
        assert!(res.blocked_remote_images);
        assert!(!res.html.contains(" src=\""));
        assert!(res
            .html
            .contains("data-remote-src=\"https://track.example/pixel.gif?id=123\""));
    }

    #[test]
    fn strips_javascript_file_and_malformed_image_urls() {
        let dirty = r#"<img src="javascript:alert(1)" /><img src="file:///C:/Windows/win.ini" /><img src="http://[invalid" />"#;
        let res = sanitize_email_html(dirty, false);
        assert!(!res.blocked_remote_images);
        assert!(!res.html.contains("javascript:"));
        assert!(!res.html.contains("file:"));
        assert!(!res.html.contains("data-remote-src"));
        assert!(!res.html.contains(" src="));
    }

    #[test]
    fn strips_malicious_attributes_on_image_tags() {
        let dirty = r#"<img src="https://cdn.example/pic.png" onerror="alert(1)" onload="steal()" /><script>evil()</script>"#;
        let res = sanitize_email_html(dirty, false);
        assert!(res.blocked_remote_images);
        assert!(!res.html.contains("onerror"));
        assert!(!res.html.contains("onload"));
        assert!(!res.html.contains("<script"));
        assert!(res
            .html
            .contains("data-remote-src=\"https://cdn.example/pic.png\""));
    }
}
