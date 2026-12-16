fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=res/canto.rc");
        println!("cargo:rerun-if-changed=../../assets/CantoMode.ico");
        println!("cargo:rerun-if-changed=../../assets/EngMode.ico");
        println!("cargo:rerun-if-changed=../../assets/CantoInput.ico");
        embed_resource::compile("res/canto.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
