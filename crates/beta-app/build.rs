use std::path::Path;

fn main() {
    // Translation catalogues are shared with beta-core (texts generated in Rust):
    // <workspace>/lang/<code>/LC_MESSAGES/beta-app.po. See docs/TRANSLATING.md.
    let lang_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lang");
    println!("cargo:rerun-if-changed={}", lang_dir.display());
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_bundled_translations(lang_dir)
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint build failed");
}
