"""Markmedown - Enhanced HTML to Markdown Converter.

Customized version of html-to-markdown with:
- Improved nested table handling
- Enhanced colspan/rowspan table conversion
- Unwrap links without href and remove images without src
- Always add spaces between inline blocks and their neighbors
"""

from markmedown._markmedown import (
    convert,
    convert_async,
    convert_with_metadata,
    convert_with_metadata_async,
)

from markmedown._markmedown import (
    ConversionOptions,
    ConversionOptionsUpdate,
    Metadata,
    MetadataUpdate,
    VisitResult,
)

from markmedown._markmedown import (
    HtmlVisitor,
    AsyncHtmlVisitor,
    NodeContext,
    NodeType,
)

__all__ = [
    "convert",
    "convert_async",
    "convert_with_metadata",
    "convert_with_metadata_async",
    "ConversionOptions",
    "ConversionOptionsUpdate",
    "Metadata",
    "MetadataUpdate",
    "VisitResult",
    "HtmlVisitor",
    "AsyncHtmlVisitor",
    "NodeContext",
    "NodeType",
]

__version__ = "2.24.1"
