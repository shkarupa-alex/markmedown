use std::borrow::Cow;

use crate::converter::Context;
use crate::converter::dom_context::DomContext;
use crate::options::ConversionOptions;

pub fn handle_img(
    _node_handle: &tl::NodeHandle,
    tag: &tl::HTMLTag,
    _parser: &tl::Parser,
    output: &mut String,
    options: &ConversionOptions,
    ctx: &Context,
    _depth: usize,
    _dom_ctx: &DomContext,
) -> bool {
    #[cfg(feature = "metadata")]
    use std::collections::BTreeMap;
    
    // Requirement 4: Sanitization
    // If src is missing or empty, strip the tag (output nothing)
    let src_attr = tag.attributes().get("src").flatten();
    let is_valid_src = if let Some(val) = src_attr {
        !val.as_utf8_str().trim().is_empty()
    } else {
        false
    };

    if !is_valid_src {
        return true; // We handled it by doing nothing
    }

    // Get the raw src and apply URL encoding using markdown_safe_url
    let src = src_attr.map_or(Cow::Borrowed(""), |v| {
        let s = v.as_utf8_str();
        Cow::Owned(markdown_safe_url(&s))
    });

    // Get alt and sanitize (remove \n)
    let alt = tag
        .attributes()
        .get("alt")
        .flatten()
        .map_or(Cow::Borrowed(""), |v| {
            let s = v.as_utf8_str();
            Cow::Owned(sanitize_text_content(&s))
        });

    // Get title and sanitize (remove \n)
    let title = tag.attributes().get("title").flatten().map(|v| {
        sanitize_text_content(&v.as_utf8_str())
    });

    // Format the image markdown
    let keep_as_markdown = ctx.in_heading && ctx.heading_allow_inline_images;
    let should_use_alt_text =
        !keep_as_markdown && (ctx.convert_as_inline || (ctx.in_heading && !ctx.heading_allow_inline_images));

    if !options.skip_images {
        let img_text = format_image_markdown(&src, &alt, title.as_deref(), should_use_alt_text);
        output.push_str(&img_text);
    }

    #[cfg(feature = "metadata")]
    if ctx.metadata_wants_images {
        if let Some(ref collector) = ctx.metadata_collector {
            // Collect attributes
            let mut attributes_map = BTreeMap::new();
            let mut width: Option<u32> = None;
            let mut height: Option<u32> = None;
            
            for (key, value_opt) in tag.attributes().iter() {
                let key_str = key.to_string();
                if key_str == "src" {
                    continue;
                }
                
                let value = value_opt.map(|v| v.to_string()).unwrap_or_default();
                
                if key_str == "width" {
                    if let Ok(parsed) = value.parse::<u32>() {
                        width = Some(parsed);
                    }
                } else if key_str == "height" {
                    if let Ok(parsed) = value.parse::<u32>() {
                        height = Some(parsed);
                    }
                }
                
                attributes_map.insert(key_str, value);
            }
            
            let dimensions = match (width, height) {
                (Some(w), Some(h)) => Some((w, h)),
                _ => None,
            };

            // Don't add if src is empty (though we checked is_valid_src above, src might be empty string?)
            if !src.is_empty() {
                collector.borrow_mut().add_image(
                    src.to_string(),
                    if alt.is_empty() { None } else { Some(alt.to_string()) },
                    title.clone(),
                    dimensions,
                    attributes_map,
                );
            }
        }
    }

    true
}

/// Quote URL to be safe in markdown.
/// Logic based on Python:
/// 1. unquote(url) - decode percent-encoded chars
/// 2. strip and replace newlines
/// 3. quote special chars: ()[]<>'"\\ and whitespace
fn markdown_safe_url(url: &str) -> String {
    // Don't encode data URIs
    if url.trim_start().starts_with("data:") {
        return url.to_string();
    }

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

/// Remove or replace newlines and other control characters from text content.
fn sanitize_text_content(s: &str) -> String {
    // Handle literal \n (backslash + n) in attribute values
    let normalized = s.replace("\\n", " ");
    // Also handle actual newlines
    let normalized = normalized.replace('\n', " ");
    let normalized = normalized.replace('\r', " ");
    // Collapse multiple spaces
    let mut prev_space = false;
    let mut result = String::with_capacity(normalized.len());
    for c in normalized.chars() {
        if c == ' ' {
            if !prev_space {
                result.push(c);
                prev_space = true;
            }
        } else {
            result.push(c);
            prev_space = false;
        }
    }
    result.trim().to_string()
}

/// Format an image as Markdown syntax.
fn format_image_markdown(src: &str, alt: &str, title: Option<&str>, use_alt_only: bool) -> String {
    if use_alt_only {
        alt.to_string()
    } else {
        let mut buf = String::with_capacity(src.len() + alt.len() + 10);
        buf.push_str("![");
        buf.push_str(alt);
        buf.push_str("](");
        buf.push_str(src);
        if let Some(title_text) = title {
            if !title_text.is_empty() {
                buf.push_str(" \"");
                buf.push_str(title_text);
                buf.push('"');
            }
        }
        buf.push(')');
        buf
    }
}
