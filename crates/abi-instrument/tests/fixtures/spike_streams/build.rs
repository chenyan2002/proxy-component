// `thread.new-indirect` takes a relay thread's start function from the module's exported
// funcref table, which wit-component looks for as `__indirect_function_table`.
fn main() {
    println!("cargo:rustc-cdylib-link-arg=--export-table");
}
