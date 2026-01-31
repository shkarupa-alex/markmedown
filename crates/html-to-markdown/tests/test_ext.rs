use std::fs;
use std::path::Path;
use html_to_markdown_rs::convert;

#[test]
fn test_ext_features() {
    let base_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test_ext");
    let test_dirs = [
        "ext_format_independence",
        "ext_nested_tables",
        "ext_line_breaks",
        "ext_sanitize",
        "ext_link_blocks",
        "ext_inline_nodes",
        "ext_table_densify",
    ];

    for dir in test_dirs {
        let dir_path = base_path.join(dir);
        if !dir_path.exists() {
            continue;
        }

        for entry in fs::read_dir(dir_path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            
            if path.extension().map_or(false, |ext| ext == "html") {
                let html = fs::read_to_string(&path).unwrap();
                let expected_path = path.with_extension("md");
                
                if !expected_path.exists() {
                   // Skip if no paired md file
                   continue;
                }
                
                let expected = fs::read_to_string(&expected_path).unwrap();
                // Normalize newlines relative to OS
                let expected = expected.replace("\r\n", "\n");

                let result = convert(&html, None).expect("Conversion failed");
                let result = result.replace("\r\n", "\n");

                assert_eq!(
                    result.trim(), 
                    expected.trim(), 
                    "Mismatch in {:?}\nActual:\n---\n{}\n---\nExpected:\n---\n{}\n---", 
                    path.file_name().unwrap(), 
                    result, 
                    expected
                );
            }
        }
    }
}
