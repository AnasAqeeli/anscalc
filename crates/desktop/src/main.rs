slint::include_modules!();
mod ui;
fn main() -> Result<(), slint::PlatformError> {
    ui::run()
}
