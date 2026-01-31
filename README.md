# Markmedown

Enhanced HTML to Markdown converter powered by Rust.

This is a customized fork of [html-to-markdown](https://github.com/kreuzberg-dev/html-to-markdown) with the following enhancements:

## Custom Features

- **Improved nested table handling** - Better logic for processing nested tables
- **Enhanced colspan/rowspan tables** - Advanced conversion for complex table structures
- **Smart link/image unwrapping** - Automatically removes links without href and images without src
- **Consistent inline spacing** - Always adds spaces between inline blocks and their neighbors

## Installation

```bash
pip install markmedown
```

## Usage

```python
from markmedown import convert, ConversionOptions

html = """
<html>
<body>
    <h1>Hello World</h1>
    <p>This is <strong>bold</strong> text.</p>
</body>
</html>
"""

markdown = convert(html)
print(markdown)
```

## Contributing

This project is based on the excellent [html-to-markdown](https://github.com/kreuzberg-dev/html-to-markdown) project. 

## License

MIT License
