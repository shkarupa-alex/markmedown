
use crate::converter::Context;
use crate::converter::dom_context::DomContext;
use crate::options::ConversionOptions;
use crate::converter::block::table::scanner::scan_table;

use crate::converter::block::table::cell::{collect_table_cells, get_colspan_rowspan};
use crate::converter::utility::content::{normalized_tag_name};
use std::borrow::Cow;

pub fn handle_table(
    node_handle: &tl::NodeHandle,
    parser: &tl::Parser,
    output: &mut String,
    options: &ConversionOptions,
    ctx: &Context,
    dom_ctx: &DomContext,
    depth: usize,
) -> bool {
    let scan = scan_table(node_handle, parser, dom_ctx);
    
    // Requirement 2: Handle Nested Tables & Layout Tables
    
    // Case A: We are inside a table cell. Markdown doesn't support nested tables.
    // We MUST unwrap this table to text/content to preserve the integrity of the parent table.
    if ctx.in_table_cell {
        if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
             for child in tag.children().top().iter() {
                 if let Some(node) = child.get(parser) {
                     match node {
                         tl::Node::Tag(_) => {
                             crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
                         }
                         tl::Node::Raw(bytes) => {
                             let text = bytes.as_utf8_str();
                             if !text.trim().is_empty() {
                                 crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
                             }
                         }
                         _ => {}
                     }
                 }
             }
        }
        return true;
    }

    // Case B: We contain a nested table, and we look like a Layout table (no header).
    // Better to unwrap the Parent (us) and let the Child render as a table.
    if scan.has_nested_table && !scan.has_header {
        // Render parent table as div (block container) or just content.
        // Ensure block spacing
        if !output.ends_with("\n\n") {
            if output.ends_with('\n') {
                output.push('\n');
            } else {
                output.push_str("\n\n");
            }
        }
        
        if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
             for child in tag.children().top().iter() {
                 if let Some(node) = child.get(parser) {
                     match node {
                         tl::Node::Tag(_) => {
                             crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
                         }
                         tl::Node::Raw(bytes) => {
                             let text = bytes.as_utf8_str();
                             // Skip whitespace-only text nodes between table elements (formatting)
                             if !text.trim().is_empty() {
                                 crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
                             }
                         }
                         _ => {}
                     }
                 }
             }
        }

        // Ensure block spacing after
        if !output.ends_with("\n\n") {
             if output.ends_with('\n') {
                output.push('\n');
            } else {
                output.push_str("\n\n");
            }
        }
        return true;
    }

    // Requirement 7: Densify Tables
    // We treat all leaf tables as potential data tables to be densified if they have content.
    if !scan.has_text && !scan.has_span && scan.link_count == 0 {
         // Skip empty tables or layout-looking tables without text?
         // If generic `handle_table` skipped them, we should too.
         return false; // Let default handler verify if it should skip or render list
    }
    
    // Check if it's a layout table that should be converted to list (default behavior)
    // BUT user wanted to "handle rowspan/colspan" (Densify).
    // If we return false here, `builder.rs` might convert it to a List if it has spans.
    // If we want to forcing Table rendering for spans, we must handle it here.
    // So we proceed to densify.

    build_dense_table(node_handle, parser, output, options, ctx, dom_ctx, depth)
}

fn calculate_dense_table_width(
    node_handle: &tl::NodeHandle,
    parser: &tl::Parser,
    dom_ctx: &DomContext,
) -> usize {
    let mut occupied_until: Vec<usize> = Vec::new(); // Stores the row_idx until which a column is occupied
    let mut max_cols = 0;
    
    // Helper to get all rows from the table
    let mut all_rows = Vec::new();
    if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
        // Collect rows from thead, tbody, tfoot
        for child in tag.children().top().iter() {
             let name = dom_ctx.tag_name_for(*child, parser).unwrap_or_default();
             match name.as_ref() {
                 "thead" | "tbody" | "tfoot" => {
                     if let Some(tl::Node::Tag(section)) = child.get(parser) {
                         for row in section.children().top().iter() {
                             let row_name = dom_ctx.tag_name_for(*row, parser).unwrap_or_default();
                             if row_name == "tr" {
                                 all_rows.push(*row);
                             }
                         }
                     }
                 }
                 "tr" => all_rows.push(*child),
                 _ => {}
             }
        }
    }

    let total_rows = all_rows.len();

    for (row_idx, row_handle) in all_rows.iter().enumerate() {
        let mut col_idx = 0;
        let mut cells = Vec::new();
        collect_table_cells(row_handle, parser, dom_ctx, &mut cells);

        for cell in cells {
            // Skip occupied columns
            while col_idx < occupied_until.len() && occupied_until[col_idx] > row_idx {
                col_idx += 1;
            }
            
            let (mut colspan, mut rowspan) = get_colspan_rowspan(&cell, parser);

            // Check for explicit "0" attributes
            if let Some(tl::Node::Tag(tag)) = cell.get(parser) {
                 for (key, val) in tag.attributes().iter() {
                     if key.eq_ignore_ascii_case("rowspan") {
                         if let Some(v) = val {
                             if v.trim() == "0" { rowspan = 0; }
                         }
                     } else if key.eq_ignore_ascii_case("colspan") {
                         if let Some(v) = val {
                             if v.trim() == "0" { colspan = 0; }
                         }
                     }
                 }
            }

            // Treat colspan=0 as 1 for width estimation purposes
            let effective_colspan = if colspan == 0 { 1 } else { colspan };
            
            // Treat rowspan=0 as "rest of table" for this calculation
            let effective_rowspan = if rowspan == 0 { total_rows - row_idx } else { rowspan };

            // Mark columns as occupied
            for c in 0..effective_colspan {
                let target_col = col_idx + c;
                if target_col >= occupied_until.len() {
                    occupied_until.resize(target_col + 1, 0);
                }
                occupied_until[target_col] = occupied_until[target_col].max(row_idx + effective_rowspan);
            }
            
            col_idx += effective_colspan;
        }
        max_cols = max_cols.max(col_idx);
    }

    max_cols
}

fn build_dense_table(
    node_handle: &tl::NodeHandle,
    parser: &tl::Parser,
    output: &mut String,
    options: &ConversionOptions,
    ctx: &Context,
    dom_ctx: &DomContext,
    depth: usize,
) -> bool {
    let total_cols = calculate_dense_table_width(node_handle, parser, dom_ctx);
    // println!("DEBUG: Table total_cols = {}", total_cols);
    if total_cols == 0 || total_cols > 256 {
        // Treat massive tables as layout/content wrappers to prevent DoS or unreadable output
        if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
             for child in tag.children().top().iter() {
                 if let Some(node) = child.get(parser) {
                     match node {
                         tl::Node::Tag(_) => {
                             crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
                         }
                         tl::Node::Raw(bytes) => {
                             let text = bytes.as_utf8_str();
                             // Skip whitespace-only text nodes between table elements
                             if !text.trim().is_empty() {
                                 crate::converter::walk_node(child, parser, output, options, ctx, depth, dom_ctx);
                             }
                         }
                         _ => {}
                     }
                 }
             }
        }
        return true;
    }
    
    let mut thead_grid = Grid::new(total_cols);
    let mut tbody_grid = Grid::new(total_cols);
    let mut tfoot_grid = Grid::new(total_cols);

    // Scan table children in browser order?
    // Browser order of rendering: thead, tfoot, tbody?
    // User said: "snyachala thead, potom tbody ili tr v poryadke sledovaniya, potom tfoot".
    // Wait, typical browser: thead -> tbody -> tfoot.
    // But in HTML source, `tfoot` might appear before `tbody`.
    // We should collect them and process in specific order: Head, Body(s), Foot.
    
    // Collect sections
    let mut heads = Vec::new();
    let mut bodies = Vec::new();
    let mut foots = Vec::new();
    let mut caption = None;

    if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
        for child in tag.children().top().iter() {
            if let Some(tl::Node::Tag(child_tag)) = child.get(parser) {
                let name = normalized_tag_name(child_tag.name().as_utf8_str());
                match name.as_ref() {
                     "thead" => heads.push(*child),
                     "tfoot" => foots.push(*child),
                     "tbody" => bodies.push(*child),
                     "tr" => bodies.push(*child),
                     "caption" => caption = Some(*child),
                     _ => {}
                }
            }
        }
    }

    if let Some(caption_handle) = caption {
        let mut caption_text = String::new();
        crate::converter::walk_node(&caption_handle, parser, &mut caption_text, options, ctx, depth, dom_ctx);
        if !caption_text.trim().is_empty() {
             // Handle caption formatting (italics typically)
             // Default builder wraps in *, but walk_node(caption) calls handle_caption which wraps in *?
             // block/table/mod.rs handles caption.
             // If we called walk_node(&caption_handle), it dispatched to caption handler.
             // caption handler outputs with * already.
             if !output.ends_with("\n\n") {
                 if output.ends_with('\n') {
                    output.push('\n');
                } else {
                    output.push_str("\n\n");
                }
            }
            output.push_str(caption_text.trim());
            output.push_str("\n\n");
        }
    }

    // Process Head
    let mut head_rows = Vec::new();
    for head in heads {
        collect_rows(head, parser, &mut head_rows);
    }
    let head_count = head_rows.len();
    process_rows(head_rows, &mut thead_grid, parser, options, ctx, dom_ctx, 0, total_cols);
    
    // Process Body (and direct TRs) with offset to ensure unique origins
    let mut body_rows = Vec::new();
    for body in bodies {
         collect_rows(body, parser, &mut body_rows);
    }
    let body_count = body_rows.len();
    process_rows(body_rows, &mut tbody_grid, parser, options, ctx, dom_ctx, head_count, total_cols);

    // Process Foot with offset
    let mut foot_rows = Vec::new();
    for foot in foots {
        collect_rows(foot, parser, &mut foot_rows);
    }
    process_rows(foot_rows, &mut tfoot_grid, parser, options, ctx, dom_ctx, head_count + body_count, total_cols);
    
    // Build unified grid for deduplication
    let unified_width = thead_grid.width.max(tbody_grid.width).max(tfoot_grid.width);
    let mut unified_grid = Grid::new(unified_width);
    let mut section_markers: Vec<u8> = Vec::new(); // 0=head, 1=body, 2=foot
    
    // Add thead rows
    for row in &thead_grid.rows {
        let mut unified_row = row.clone();
        unified_row.resize(unified_width, None);
        unified_grid.rows.push(unified_row);
        section_markers.push(0);
    }
    // Add tbody rows
    for row in &tbody_grid.rows {
        let mut unified_row = row.clone();
        unified_row.resize(unified_width, None);
        unified_grid.rows.push(unified_row);
        section_markers.push(1);
    }
    // Add tfoot rows
    for row in &tfoot_grid.rows {
        let mut unified_row = row.clone();
        unified_row.resize(unified_width, None);
        unified_grid.rows.push(unified_row);
        section_markers.push(2);
    }
    unified_grid.width = unified_width;

    // Deduplicate rows (keeping section markers in sync) - IDENTITY based
    let mut i = 0;
    while i + 1 < unified_grid.rows.len() {
        let row_a_origins: Vec<Option<(usize, usize)>> = unified_grid.rows[i].iter()
            .map(|c| c.as_ref().map(|info| info.origin))
            .collect();
        let row_b_origins: Vec<Option<(usize, usize)>> = unified_grid.rows[i + 1].iter()
            .map(|c| c.as_ref().map(|info| info.origin))
            .collect();
        
        if row_a_origins == row_b_origins {
            unified_grid.rows.remove(i + 1);
            section_markers.remove(i + 1);
        } else {
            i += 1;
        }
    }
    
    // Deduplicate columns (identity-based comparison)
    unified_grid.deduplicate_columns();
    
    // Split back into sections
    thead_grid.rows.clear();
    tbody_grid.rows.clear();
    tfoot_grid.rows.clear();
    for (idx, row) in unified_grid.rows.into_iter().enumerate() {
        match section_markers.get(idx).copied().unwrap_or(1) {
            0 => thead_grid.rows.push(row),
            2 => tfoot_grid.rows.push(row),
            _ => tbody_grid.rows.push(row),
        }
    }
    let final_cols = unified_grid.width;
    thead_grid.width = final_cols;
    tbody_grid.width = final_cols;
    tfoot_grid.width = final_cols;
    
    // Normalize widths (safety)
    thead_grid.normalize_width(final_cols);
    tbody_grid.normalize_width(final_cols);
    tfoot_grid.normalize_width(final_cols);
    
    // Check for single-cell table (should be unwrapped per reference algorithm)
    let total_rows = thead_grid.rows.len() + tbody_grid.rows.len() + tfoot_grid.rows.len();
    if total_rows == 1 {
        // Find the single row
        let single_row = if !thead_grid.rows.is_empty() {
            &thead_grid.rows[0]
        } else if !tbody_grid.rows.is_empty() {
            &tbody_grid.rows[0]
        } else {
            &tfoot_grid.rows[0]
        };
        
        // Count non-empty cells (extract content from CellInfo)
        let non_empty_cells: Vec<&str> = single_row.iter()
            .filter_map(|c| c.as_ref())
            .map(|info| info.content.as_str())
            .filter(|s| !s.trim().is_empty())
            .collect();
        
        if non_empty_cells.len() <= 1 {
            // Unwrap single-cell table
            if let Some(content) = non_empty_cells.first() {
                if !output.ends_with("\n\n") {
                    if output.ends_with('\n') {
                        output.push('\n');
                    } else if !output.is_empty() {
                        output.push_str("\n\n");
                    }
                }
                output.push_str(content.trim());
                output.push_str("\n\n");
            }
            return true;
        }
    }

    // Convert to content rows for rendering
    let thead_content = thead_grid.to_content_rows();
    let tbody_content = tbody_grid.to_content_rows();
    let tfoot_content = tfoot_grid.to_content_rows();

    // Render markdown
    let mut rendered = String::new();
    if thead_content.is_empty() {
        if tbody_content.is_empty() {
             return true;
        }
        // Promote first row of body to header
        let row = &tbody_content[0];
        render_row(row, &mut rendered);
        render_separator(final_cols, &mut rendered);
        
        // Render remaining body rows (skip first which is now header)
        for row in tbody_content.iter().skip(1) {
            render_row(row, &mut rendered);
        }
    } else {
        // Only the first row of thead is the markdown header
        let head_row = &thead_content[0];
        render_row(head_row, &mut rendered);
        render_separator(final_cols, &mut rendered);
        
        // Remaining thead rows are rendered effectively as body rows (visually)
        for row in thead_content.iter().skip(1) {
             render_row(row, &mut rendered);
        }
        
        // Render all tbody rows
        for row in &tbody_content {
            render_row(row, &mut rendered);
        }
    }
    
    // Render Foot Rows (append to body usually in MD)
    for row in &tfoot_content {
        render_row(row, &mut rendered);
    }

    if !output.ends_with("\n\n") {
         if output.ends_with('\n') {
            output.push('\n');
        } else {
            output.push_str("\n\n");
        }
    }
    output.push_str(&rendered);
    if !output.ends_with('\n') {
        output.push('\n');
    }

    true
}

fn collect_rows(
    section_handle: tl::NodeHandle,
    parser: &tl::Parser,
    rows: &mut Vec<tl::NodeHandle>,
) {
    if let Some(tl::Node::Tag(tag)) = section_handle.get(parser) {
        let name = normalized_tag_name(tag.name().as_utf8_str());
        if name == "tr" {
            rows.push(section_handle);
        } else {
            for child in tag.children().top().iter() {
                 if let Some(tl::Node::Tag(child_tag)) = child.get(parser) {
                      if normalized_tag_name(child_tag.name().as_utf8_str()) == "tr" {
                          rows.push(*child);
                      }
                 }
            }
        }
    }
}

fn process_rows(
    rows: Vec<tl::NodeHandle>,
    grid: &mut Grid,
    parser: &tl::Parser,
    options: &ConversionOptions,
    ctx: &Context,
    dom_ctx: &DomContext,
    row_offset: usize,  // Offset for globally unique origin row indices
    total_table_cols: usize,  // Pre-calculated total columns for colspan=0 expansion
) {
    let max_rows_in_section = rows.len();
    let mut current_row_idx = 0;

    for row_handle in rows {
        let mut cells = Vec::new();
        collect_table_cells(&row_handle, parser, dom_ctx, &mut cells);
        
        let row_idx = current_row_idx;
        let origin_row_idx = row_offset + row_idx;  // Globally unique
        current_row_idx += 1;
        
        grid.ensure_row(row_idx);
        
        let mut col_idx = 0;
        let num_cells = cells.len();
        
        for (cell_idx, cell_handle) in cells.into_iter().enumerate() {
            while grid.is_occupied(row_idx, col_idx) {
                col_idx += 1;
            }
            
            let (mut colspan, mut rowspan) = get_colspan_rowspan(&cell_handle, parser);
            
            // Explicitly check for "0"
            if let Some(tl::Node::Tag(tag)) = cell_handle.get(parser) {
                 for (key, val) in tag.attributes().iter() {
                     if key.eq_ignore_ascii_case("rowspan") {
                         if let Some(v) = val {
                             if v.trim() == "0" { rowspan = 0; }
                         }
                     } else if key.eq_ignore_ascii_case("colspan") {
                         if let Some(v) = val {
                             if v.trim() == "0" { colspan = 0; }
                         }
                     }
                 }
            }

            // Handle rowspan=0 (span until end of section)
            let remaining_rows = max_rows_in_section - row_idx;
            let real_rowspan = if rowspan == 0 {
                remaining_rows
            } else {
                rowspan.min(remaining_rows).max(1)
            };
            
            // Handle colspan=0: span to fill remaining columns in the row
            // If it's NOT the last cell in the row, it only takes 1 column.
            let real_colspan = if colspan == 0 {
                if cell_idx == num_cells - 1 {
                    if col_idx < total_table_cols {
                        total_table_cols - col_idx
                    } else {
                        1
                    }
                } else {
                    1
                }
            } else {
                colspan.max(1)
            };
            
            let mut cell_content = String::new();
            if let Some(tl::Node::Tag(tag)) = cell_handle.get(parser) {
                for child in tag.children().top().iter() {
                     let cell_ctx = Context {
                        in_table_cell: true,
                        ..ctx.clone()
                    };
                    crate::converter::walk_node(child, parser, &mut cell_content, options, &cell_ctx, 0, dom_ctx);
                }
            }
            
            let clean_content = clean_cell_content(&cell_content, options);
            let origin = (origin_row_idx, cell_idx);
            let is_first_row_of_table = origin_row_idx == 0;

            for r in 0..real_rowspan {
                for c in 0..real_colspan {
                    grid.ensure_row(row_idx + r);
                    
                    // Requirement: 
                    // 1. Always repeat for rowspans (vertical)
                    // 2. Repeat for colspans ONLY if it's an explicit colspan > 0
                    // 3. For colspan="0", don't repeat content horizontally after the first cell.
                    let is_colspan_zero = colspan == 0;
                    
                    let content = if (r == 0 && c == 0) || !is_colspan_zero || (r > 0 && c == 0) || is_first_row_of_table {
                        clean_content.clone()
                    } else {
                        String::new()
                    };
                    
                    grid.set(row_idx + r, col_idx + c, content, origin);
                }
            }
            
            col_idx += real_colspan;
        }
    }
}



fn clean_cell_content(raw: &str, options: &ConversionOptions) -> String {
    let normalized = if options.whitespace_mode == crate::options::WhitespaceMode::Normalized {
        crate::text::normalize_whitespace_cow(raw)
    } else {
        Cow::Borrowed(raw)
    };
    let escaped = crate::text::escape(
        normalized.as_ref(),
        options.escape_misc,
        options.escape_asterisks,
        options.escape_underscores,
        options.escape_ascii,
    );
    let final_text = if options.br_in_tables {
        escaped.to_string()
    } else {
        escaped.replace('\n', " ")
    };
    final_text.trim().to_string()
}

fn render_row(cells: &[Option<String>], output: &mut String) {
    output.push('|');
    for cell in cells {
        output.push(' ');
        if let Some(text) = cell {
            output.push_str(text);
        }
        output.push_str(" |");
    }
    output.push('\n');
}

fn render_separator(cols: usize, output: &mut String) {
    output.push('|');
    for _ in 0..cols {
        output.push_str(" --- |");
    }
    output.push('\n');
}

/// Cell information for tracking origins (used for deduplication)
#[derive(Clone, Debug, PartialEq, Eq)]
struct CellInfo {
    content: String,
    /// Original (row_idx, cell_idx) where this cell came from
    origin: (usize, usize),
}

struct Grid {
    rows: Vec<Vec<Option<CellInfo>>>,
    width: usize,
}

impl Grid {
    fn new(width: usize) -> Self {
        Self {
            rows: Vec::new(),
            width,
        }
    }

    fn ensure_row(&mut self, row_idx: usize) {
        while self.rows.len() <= row_idx {
            self.rows.push(vec![None; self.width]);
        }
    }

    fn is_occupied(&self, row: usize, col: usize) -> bool {
        if row >= self.rows.len() || col >= self.width {
            return false;
        }
        self.rows[row][col].is_some()
    }

    fn set(&mut self, row: usize, col: usize, content: String, origin: (usize, usize)) {
        self.ensure_row(row);
        
        if col >= self.width {
            let new_width = col + 1;
            for r in &mut self.rows {
                r.resize(new_width, None);
            }
            self.width = new_width;
        }
        
        self.rows[row][col] = Some(CellInfo { content, origin });
    }

    fn deduplicate(&mut self) {
        // Deduplicate based on origin identity, not content
        let mut i = 0;
        while i + 1 < self.rows.len() {
            let row_a_origins: Vec<Option<(usize, usize)>> = self.rows[i].iter()
                .map(|c| c.as_ref().map(|info| info.origin))
                .collect();
            let row_b_origins: Vec<Option<(usize, usize)>> = self.rows[i + 1].iter()
                .map(|c| c.as_ref().map(|info| info.origin))
                .collect();
            
            if row_a_origins == row_b_origins {
                self.rows.remove(i + 1);
            } else {
                i += 1;
            }
        }
    }
    
    fn normalize_width(&mut self, target_width: usize) {
        for row in &mut self.rows {
            row.resize(target_width, None);
        }
        self.width = target_width;
    }
    
    fn deduplicate_columns(&mut self) {
        if self.rows.is_empty() || self.width == 0 {
            return;
        }
        
        // Transpose: rows become columns, extract origins for comparison
        let mut columns: Vec<Vec<Option<(usize, usize)>>> = Vec::new();
        for col in 0..self.width {
            let column: Vec<Option<(usize, usize)>> = self.rows.iter()
                .map(|row| row.get(col).and_then(|c| c.as_ref()).map(|info| info.origin))
                .collect();
            columns.push(column);
        }
        
        // Find which columns to keep (dedup based on origin identity)
        let mut keep_cols: Vec<usize> = Vec::new();
        for (i, col) in columns.iter().enumerate() {
            if keep_cols.is_empty() {
                keep_cols.push(i);
            } else {
                let last_kept = keep_cols[keep_cols.len() - 1];
                if columns[last_kept] != *col {
                    keep_cols.push(i);
                }
            }
        }
        
        // Build new rows with only kept columns
        let new_width = keep_cols.len();
        let mut new_rows: Vec<Vec<Option<CellInfo>>> = Vec::new();
        for row in &self.rows {
            let new_row: Vec<Option<CellInfo>> = keep_cols.iter()
                .map(|&c| row.get(c).cloned().unwrap_or(None))
                .collect();
            new_rows.push(new_row);
        }
        
        self.rows = new_rows;
        self.width = new_width;
    }
    
    /// Extract content for rendering (drops origin info)
    fn to_content_rows(&self) -> Vec<Vec<Option<String>>> {
        self.rows.iter()
            .map(|row| row.iter().map(|c| c.as_ref().map(|info| info.content.clone())).collect())
            .collect()
    }
}
