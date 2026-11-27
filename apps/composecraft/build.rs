fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/cc-icon.ico");
    #[cfg(windows)]
    winres::WindowsResource::new().set_icon("../../assets/icons/cc-icon.ico").set("ProductName", "ComposeCraft").set("FileDescription", "ComposeCraft").compile().expect("Cannot embed ComposeCraft Windows icon");
}
