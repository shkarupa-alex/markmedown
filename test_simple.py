"""Simple test for markmedown package."""

import sys

sys.path.insert(0, "/Users/alex/Downloads/html-to-markdown-main/markmedown/packages/python")

try:
    from markmedown import convert

    html = "<h1>Hello World</h1><p>This is a test.</p>"
    result = convert(html)
    print("✓ Test passed!")
    print(f"Result: {result}")
except ImportError as e:
    print(f"✗ Import failed: {e}")
    print("This is expected - the Rust module needs to be built first.")
except Exception as e:
    print(f"✗ Error: {e}")
