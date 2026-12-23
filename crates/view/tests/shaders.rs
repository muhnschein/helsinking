use std::fs;
use std::path::Path;

#[test]
fn shaders_have_no_loops_because_phone_drivers_refuse_them_over_uniforms() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
    let mut seen = 0;
    for entry in fs::read_dir(folder).expect("shader folder") {
        let path = entry.expect("shader file").path();
        let text = fs::read_to_string(&path).expect("shader text");
        let looping = text
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .find(|word| matches!(*word, "for" | "while" | "loop"));
        assert_eq!(looping, None, "{}", path.display());
        seen += 1;
    }
    assert!(seen >= 3);
}
