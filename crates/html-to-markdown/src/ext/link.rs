use crate::converter::Context;
use crate::converter::dom_context::DomContext;
use crate::options::ConversionOptions;

pub fn handle_link(
    _node_handle: &tl::NodeHandle,
    tag: &tl::HTMLTag,
    parser: &tl::Parser,
    output: &mut String,
    options: &ConversionOptions,
    ctx: &Context,
    depth: usize,
    dom_ctx: &DomContext,
) {
    #[cfg(feature = "metadata")]
    use std::collections::BTreeMap;
    // Get href attribute
    let href_attr = tag.attributes().get("href").flatten();
    let href_raw = href_attr
        .map(|v| v.as_utf8_str().to_string())
        .unwrap_or_default();
    let href_trimmed = href_raw.trim();

    // Requirement 4: Sanitization
    // If href is missing, empty, only "#", or starts with "javascript:", treat as plain text
    let is_invalid_href = href_trimmed.is_empty()
        || href_trimmed == "#"
        || href_trimmed.to_lowercase().starts_with("javascript:");

    if is_invalid_href {
        // Strip tag, render children as plain text
        for child in tag.children().top().iter() {
            crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
        }
        return;
    }

    // Collect link text - treat content as inline for links
    // but add space separation between block-level children
    let inline_ctx = Context {
        convert_as_inline: true,
        ..ctx.clone()
    };

    let mut link_text = String::new();
    let block_tags = ["div", "p", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "li", "blockquote", "pre", "table", "hr", "section", "article", "header", "footer", "nav", "aside"];
    
    for child in tag.children().top().iter() {
        // Check if this child is a block element
        let is_block = if let Some(tl::Node::Tag(child_tag)) = child.get(parser) {
            let name = crate::converter::utility::content::normalized_tag_name(child_tag.name().as_utf8_str());
            block_tags.contains(&name.as_ref())
        } else {
            false
        };
        
        // Add space before block element if we have content
        if is_block && !link_text.is_empty() && !link_text.ends_with(' ') && !link_text.ends_with('\n') {
            link_text.push(' ');
        }
        
        crate::converter::walk_node(child, parser, &mut link_text, options, &inline_ctx, depth, dom_ctx);
        
        // Add space after block element
        if is_block && !link_text.is_empty() && !link_text.ends_with(' ') && !link_text.ends_with('\n') {
            link_text.push(' ');
        }
    }
    
    // Normalize whitespace in link text (collapse multiple spaces/newlines)
    let link_text = normalize_whitespace(&link_text);

    // Sanitize and encode the URL using Python-style logic:
    // 1. First decode (unquote) the URL
    // 2. Then encode problematic characters
    let sanitized_url = markdown_safe_url(href_trimmed);

    // Get and sanitize title attribute
    let title = tag.attributes().get("title").flatten().map(|v| {
        let s = v.as_utf8_str();
        // Remove newlines from title
        s.replace("\\n", " ").replace('\n', " ").replace('\r', " ").trim().to_string()
    });

    // Format the link with optional title
    if !link_text.is_empty() {
        output.push('[');
        output.push_str(&link_text);
        output.push_str("](");
        output.push_str(&sanitized_url);
        if let Some(ref t) = title {
            if !t.is_empty() {
                output.push_str(" \"");
                output.push_str(t);
                output.push('"');
            }
        }
        output.push(')');
    }

    #[cfg(feature = "metadata")]
    if ctx.metadata_wants_links {
        if let Some(ref collector) = ctx.metadata_collector {
            let rel_attr = tag
                .attributes()
                .get("rel")
                .flatten()
                .map(|v| v.as_utf8_str().to_string());
            let mut attributes_map = BTreeMap::new();
            for (key, value_opt) in tag.attributes().iter() {
                let key_str = key.to_string();
                if key_str == "href" {
                    continue;
                }

                let value = value_opt.map(|v| v.to_string()).unwrap_or_default();
                attributes_map.insert(key_str, value);
            }
            // Use sanitized URL and normalized text
            collector
                .borrow_mut()
                .add_link(sanitized_url, link_text, title.clone(), rel_attr, attributes_map);
        }
    }
}

/// Normalize whitespace: collapse multiple spaces/newlines into single space, trim.
fn normalize_whitespace(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut prev_space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !prev_space {
                result.push(' ');
                prev_space = true;
            }
        } else {
            result.push(c);
            prev_space = false;
        }
    }
    result.trim().to_string()
}

/// Quote URL to be safe in markdown.
/// Logic based on Python:
/// 1. unquote(url) - decode percent-encoded chars
/// 2. strip and replace newlines
/// 3. quote special chars: ()[]<>'"\\ and whitespace
fn markdown_safe_url(url: &str) -> String {
    // Step 1: Decode percent-encoded sequences
    let decoded = percent_decode(url);
    
    // Step 2: Strip and replace newlines
    let cleaned = decoded.trim().replace('\n', " ").replace('\r', " ");
    
    // Step 3: Quote special characters
    let mut result = String::with_capacity(cleaned.len() * 2);
    for c in cleaned.chars() {
        match c {
            '(' | ')' | '[' | ']' | '<' | '>' | '\'' | '"' | '\\' => {
                result.push_str(&percent_encode_char(c));
            }
            c if c.is_whitespace() => {
                result.push_str("%20");
            }
            _ => result.push(c),
        }
    }
    result
}

/// Percent-decode a URL string.
fn percent_decode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        if chars[i] == '%' && i + 2 < len {
            let hex: String = [chars[i + 1], chars[i + 2]].iter().collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                // Only decode if it's a valid UTF-8 character
                if byte.is_ascii() {
                    result.push(byte as char);
                    i += 3;
                    continue;
                }
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

/// Percent-encode a single character.
fn percent_encode_char(c: char) -> String {
    let mut buf = [0u8; 4];
    let bytes = c.encode_utf8(&mut buf);
    let mut result = String::new();
    for byte in bytes.bytes() {
        result.push_str(&format!("%{:02X}", byte));
    }
    result
}
