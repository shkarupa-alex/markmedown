# Markmedown Development Guide

## Project Structure

```
markmedown/
├── Cargo.toml                    # Rust workspace
├── crates/
│   ├── html-to-markdown/         # Core converter (patched)
│   ├── html-to-markdown-py/      # Python bindings (PyO3)
│   └── html-to-markdown-bindings-common/
├── packages/
│   └── python/
│       ├── pyproject.toml        # Python package config
│       └── markmedown/
│           ├── __init__.py
│           └── _markmedown.pyi   # Type stubs
├── README.md
└── DEVELOPMENT.md               # This file
```

## Setup Development Environment

1. Install Rust:
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. Clone the repository and initialize submodules:
   ```bash
   git clone <repository-url>
   cd markmedown
   git submodule update --init --recursive
   ```

3. Install Python 3.10+ and Maturin:
   ```bash
   pip install maturin[patchelf]
   ```

4. Build the package:
   ```bash
   maturin develop --manifest-path crates/html-to-markdown-py/Cargo.toml --release
   ```

## Testing

```bash
# Run Rust tests (includes extended tests using test_ext/ data)
cargo test --workspace

# Run basic smoke test (requires built python package)
python3 test_simple.py

# Run Python tests (after building)
pytest packages/python/tests/
```

## Publishing to PyPI

```bash
# Build wheels and source distribution
maturin publish --manifest-path crates/html-to-markdown-py/Cargo.toml

# Or build locally first
maturin build --release
# Files will be in target/wheels/
```

## Customization Checklist

### 1. Nested Tables (change logic)
**File:** `crates/html-to-markdown/src/converter/block/table/builder.rs`
- Modify table scanning and conversion logic
- Handle nested `<table>` elements differently

### 2. Colspan/Rowspan (change conversion)
**Files:** 
- `crates/html-to-markdown/src/converter/block/table/cell.rs`
- `crates/html-to-markdown/src/converter/block/table/cells.rs`

### 3. Unwrap links/images (without href/src)
**Option A: Use Visitor Pattern (Recommended)**
Create a custom visitor in your Python code:
```python
from markmedown import HtmlVisitor, VisitResult

class CustomVisitor(HtmlVisitor):
    def visit_link(self, ctx, href, text, title):
        if not href:
            return VisitResult::Custom(text)
        return VisitResult::Continue
    
    def visit_image(self, ctx, src, alt, title):
        if not src:
            return VisitResult::Skip
        return VisitResult::Continue
```

**Option B: Patch Rust**
Modify link/image handlers in inline module.

### 4. Spaces between inline blocks
**File:** `crates/html-to-markdown/src/converter/inline/`
- Modify inline element handlers to always add spaces
- Or add new option in `crates/html-to-markdown/src/options/conversion.rs`

## Updating Vendor Submodule

To update the base `html-to-markdown` code from the upstream repository:

```bash
# Go to the submodule directory
cd vendor/html-to-markdown

# Fetch and checkout the desired version (e.g., main)
git fetch origin
git checkout origin/main

# Return to root and commit the change
cd ../..
git add vendor/html-to-markdown
git commit -m "Update vendor submodule reference"
```

Note: This project is structured as a fork where core modifications are kept in `crates/html-to-markdown` (specifically in `src/ext`). The `vendor` submodule serves as a reference point for the original upstream code.

## CI/CD

Consider adding GitHub Actions for:
- Running tests on push
- Building wheels for multiple platforms
- Publishing to PyPI on tag
