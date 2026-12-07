fn main() {
    #[cfg(windows)]
    {
        use std::path::PathBuf;

        println!("cargo:rerun-if-changed=assets/icon.ico");

        let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let ico_path = manifest_dir.join("assets").join("icon.ico");
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let rc_path = out_dir.join("ophan_icon.rc");

        let escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(&rc_path, format!("1 ICON \"{escaped}\"\n"))
            .expect("failed to write generated icon .rc");

        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_optional()
            .expect("failed to compile Windows icon resource");

        let res_lib = out_dir.join("ophan_icon.lib");
        if res_lib.exists() {
            println!("cargo:rustc-link-arg-tests={}", res_lib.display());
        }
    }
}
