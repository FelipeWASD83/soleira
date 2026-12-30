//! The icon, the manifest and the version of the program.
use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-link-arg-bins=/EXPORT:RTSSHooksCompatibility,DATA");
    println!("cargo:rerun-if-changed=soleira.manifest");
    println!("cargo:rerun-if-changed=../../assets/soleira.ico");
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let comma = version.split('.').map(|n| n.parse::<u16>().unwrap_or(0)).chain(std::iter::repeat(0)).take(4).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
    let path = |p: &str| dir.join(p).to_string_lossy().replace('\\', "\\\\");
    let rc = format!(
        "1 ICON \"{}\"\n1 24 \"{}\"\n1 VERSIONINFO\nFILEVERSION {comma}\nPRODUCTVERSION {comma}\nFILEOS 0x40004\nFILETYPE 0x1\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904b0\"\n  BEGIN\n{} END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n",
        path("../../assets/soleira.ico"),
        path("soleira.manifest"),
        [("CompanyName", "Desktop Glow"), ("FileDescription", "Soleira"), ("FileVersion", &version), ("InternalName", "Soleira"), ("OriginalFilename", "Soleira.exe"), ("ProductName", "Soleira"), ("ProductVersion", &version)].map(|(k, v)| format!("   VALUE \"{k}\", \"{v}\"\n")).concat()
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("soleira.rc");
    std::fs::write(&out, rc).unwrap();
    embed_resource::compile(&out, embed_resource::NONE).manifest_optional().unwrap();
}
