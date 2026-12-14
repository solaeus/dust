#[macro_export]
macro_rules! function_wrapper {
    ($content:expr) => {{ concat!("fn main() {", $content, "}") }};
}
