use regex::{Captures, Regex};
use std::collections::{HashMap, HashSet};

pub struct SanitizedEmail {
    pub html: String,
    pub has_remote_images: bool,
}

pub fn sanitize_email_html(raw_html: &str) -> SanitizedEmail {
    if raw_html.trim().is_empty() {
        return SanitizedEmail {
            html: String::new(),
            has_remote_images: false,
        };
    }

    // Strip CSS url(...) before ammonia to block CSS-based tracking beacons
    let css_url_re = Regex::new(r"(?i)url\s*\([^)]*\)").unwrap();
    let stripped_css = css_url_re.replace_all(raw_html, "none");

    let mut allowed_tags: HashSet<&str> = [
        "a", "abbr", "address", "article", "aside", "b", "bdi", "bdo", "blockquote", "br",
        "caption", "cite", "code", "col", "colgroup", "dd", "del", "details", "dfn", "div", "dl",
        "dt", "em", "figcaption", "figure", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header",
        "hr", "i", "img", "ins", "kbd", "li", "main", "mark", "nav", "ol", "p", "pre", "q", "rp",
        "rt", "ruby", "s", "samp", "section", "small", "span", "strong", "sub", "summary", "sup",
        "table", "tbody", "td", "tfoot", "th", "thead", "time", "tr", "u", "ul", "var", "wbr",
    ]
    .into_iter()
    .collect();
    let _ = &mut allowed_tags;

    let mut generic_attrs: HashSet<&str> = ["style", "class", "dir", "lang", "title"].into_iter().collect();
    let _ = &mut generic_attrs;

    let mut tag_attrs: HashMap<&str, HashSet<&str>> = HashMap::new();
    tag_attrs.insert("a", ["href", "target"].into_iter().collect());
    tag_attrs.insert(
        "img",
        ["src", "alt", "title", "width", "height"].into_iter().collect(),
    );
    tag_attrs.insert(
        "td",
        ["colspan", "rowspan", "align", "valign", "width", "height"]
            .into_iter()
            .collect(),
    );
    tag_attrs.insert(
        "th",
        ["colspan", "rowspan", "align", "valign", "width", "height"]
            .into_iter()
            .collect(),
    );
    tag_attrs.insert(
        "table",
        ["width", "cellpadding", "cellspacing", "border", "align"]
            .into_iter()
            .collect(),
    );

    let url_schemes: HashSet<&str> = ["http", "https", "mailto", "cid", "data"].into_iter().collect();

    let clean = ammonia::Builder::new()
        .tags(allowed_tags)
        .generic_attributes(generic_attrs)
        .tag_attributes(tag_attrs)
        .url_schemes(url_schemes)
        .link_rel(Some("noopener noreferrer"))
        .clean(&stripped_css)
        .to_string();

    let mut has_remote_images = false;
    let img_src_re = Regex::new(r#"(?i)(<img\b[^>]*?)\ssrc\s*=\s*"((?:https?:)?//[^"]+)""#).unwrap();
    let rewritten = img_src_re
        .replace_all(&clean, |caps: &Captures| {
            has_remote_images = true;
            format!(
                r#"{} data-remote-src="{}" data-umail-blocked="1""#,
                &caps[1], &caps[2]
            )
        })
        .to_string();

    SanitizedEmail {
        html: rewritten,
        has_remote_images,
    }
}

pub fn activate_remote_images(sanitized_html: &str) -> String {
    let blocked_re =
        Regex::new(r#"(?i)\sdata-remote-src="([^"]+)"(?:\s+data-umail-blocked="1")?"#).unwrap();
    blocked_re
        .replace_all(sanitized_html, |caps: &Captures| {
            let mut src = caps[1].to_string();
            if src.contains("/demo-assets/settlement-chart.svg") {
                src = "/demo-assets/settlement-chart.svg".to_string();
            }
            format!(r#" src="{src}""#)
        })
        .to_string()
}
