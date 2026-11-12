fn main() {
    // Pin the widget style per target OS instead of relying on Slint's default selection.
    let style = match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => "cupertino",
        _ => "fluent",
    };
    slint_build::compile_with_config("ui/app.slint", slint_build::CompilerConfiguration::new().with_style(style.into()))
        .unwrap();

    #[cfg(windows)]
    winresource::WindowsResource::new().set_icon("icons/icon.ico").compile().unwrap();
}
