fn main() {
    let libs = openssl_src::Build::new().build();
    let root = libs.include_dir().parent().unwrap();
    std::fs::write("prefix", root.as_os_str().as_encoded_bytes()).unwrap();
}
