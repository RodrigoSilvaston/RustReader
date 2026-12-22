fn main() {
    let ico = std::path::Path::new("../../../assets/icons/rustreader.ico");
    if ico.exists() {
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let rc_path = std::path::Path::new(&out_dir).join("setup_res.rc");
        let obj_path = std::path::Path::new(&out_dir).join("setup_res.o");
        let ico_abs = ico.canonicalize().unwrap();
        std::fs::write(
            &rc_path,
            format!("1 ICON \"{}\"\n", ico_abs.display().to_string().replace('\\', "/")),
        )
        .unwrap();
        let windres = if std::process::Command::new("x86_64-w64-mingw32-windres")
            .arg("--version")
            .output()
            .is_ok()
        {
            "x86_64-w64-mingw32-windres"
        } else {
            "windres"
        };
        if let Ok(st) = std::process::Command::new(windres)
            .args([rc_path.to_str().unwrap(), "-O", "coff", "-o", obj_path.to_str().unwrap()])
            .status()
        {
            if st.success() {
                println!("cargo:rustc-link-arg={}", obj_path.display());
            }
        }
    }
}
