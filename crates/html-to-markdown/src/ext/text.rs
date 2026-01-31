
use crate::converter::Context;
use crate::converter::dom_context::DomContext;
use crate::options::ConversionOptions;
use crate::converter::main_helpers::is_inline_element;
use crate::converter::utility::siblings::{previous_sibling_is_inline_tag, next_sibling_is_inline_tag};
use crate::text;

/// Process text node with extensions:
/// 1. Replace all newlines with spaces (except in code/pre)
/// 2. Split inline nodes with spaces
/// 3. Ignore original formatting/indentation
pub fn process_text_node(
    raw: &str,
    node_handle: &tl::NodeHandle,
    parser: &tl::Parser,
    output: &mut String,
    options: &ConversionOptions,
    ctx: &Context,
    depth: usize,
    dom_ctx: &DomContext,
) -> bool {
    // Basic entity decoding
    let decoded = text::decode_html_entities_cow(raw);
    if decoded.is_empty() {
        return true;
    }

    if ctx.in_code {
        return false;
    }

    let no_newlines = decoded.replace(['\r', '\n'], " ");
    let is_whitespace_only = no_newlines.trim().is_empty();
    
    if is_whitespace_only {
        let prev_inline = previous_sibling_is_inline_tag(node_handle, parser, dom_ctx);
        let next_inline = next_sibling_is_inline_tag(node_handle, parser, dom_ctx);
        
        if prev_inline && next_inline {
            if !output.ends_with(' ') {
                output.push(' ');
            }
        }
        return true; 
    }

    let parts: Vec<&str> = no_newlines.split_whitespace().collect();
    let normalized = parts.join(" ");

    if normalized.is_empty() {
        return true;
    }

    let needs_leading_space = !output.ends_with(' ') && 
        (previous_sibling_is_inline_tag(node_handle, parser, dom_ctx) || char_is_whitespace(decoded.chars().next()));

    let needs_trailing_space = next_sibling_is_inline_tag(node_handle, parser, dom_ctx) || char_is_whitespace(decoded.chars().last());
    
    if needs_leading_space {
        output.push(' ');
    }
    
    let escaped = text::escape(
        &normalized,
        options.escape_misc,
        options.escape_asterisks,
        options.escape_underscores,
        options.escape_ascii,
    );
    
    output.push_str(&escaped);
    
    if needs_trailing_space && !output.ends_with(' ') {
        output.push(' ');
    }

    true
}

fn char_is_whitespace(c: Option<char>) -> bool {
    c.map_or(false, |c| c.is_whitespace())
}

/// Check if we should insert a space before the current element.
/// This is used when there is NO text node between elements (e.g. `<b>A</b><i>B</i>`).
pub fn should_insert_space_before(
    node_handle: &tl::NodeHandle,
    parser: &tl::Parser,
    dom_ctx: &DomContext,
) -> bool {
    // Check if current is inline
    let node = node_handle.get(parser).unwrap();
    if let tl::Node::Tag(tag) = node {
        let tag_name = tag.name().as_utf8_str();
        if !is_inline_element(&tag_name) {
            return false;
        }
        
        // Check if previous sibling is inline
        if previous_sibling_is_inline_tag(node_handle, parser, dom_ctx) {
            return true;
        }
    }
    false
}
