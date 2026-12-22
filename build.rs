fn main() {
    println!("cargo:rerun-if-changed=assets/icons/rustreader.ico");
    println!("cargo:rerun-if-changed=assets/icons/256x256/rustreader.png");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" {
        let out_dir = std::env::var("OUT_DIR").unwrap();
        let rc_path = std::path::Path::new(&out_dir).join("rustreader_res.rc");
        let obj_path = std::path::Path::new(&out_dir).join("rustreader_res.o");
        let ico_path = std::path::Path::new("assets/icons/rustreader.ico")
            .canonicalize()
            .unwrap();
        let ico_str = ico_path.display().to_string().replace('\\', "/");
        std::fs::write(&rc_path, format!("1 ICON \"{}\"\n", ico_str)).unwrap();

        let windres = if std::process::Command::new("x86_64-w64-mingw32-windres")
            .arg("--version")
            .output()
            .is_ok()
        {
            "x86_64-w64-mingw32-windres"
        } else {
            "windres"
        };

        if let Ok(status) = std::process::Command::new(windres)
            .args([
                rc_path.to_str().unwrap(),
                "-O",
                "coff",
                "-o",
                obj_path.to_str().unwrap(),
            ])
            .status()
        {
            if status.success() {
                println!("cargo:rustc-link-arg={}", obj_path.display());
            }
        }
    }
}
