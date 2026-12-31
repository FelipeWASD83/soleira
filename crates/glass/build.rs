//! Compiles the shaders here, so that the program does not carry a compiler.
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::{ID3DBlob, ID3DInclude};
use windows::core::PCSTR;

fn main() {
    println!("cargo:rerun-if-changed=src/glass.hlsl");
    let source = std::fs::read("src/glass.hlsl").unwrap();
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let bytes = |b: &ID3DBlob| unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec() };
    for (entry, target) in [("vs_full", "vs_5_0"), ("ps_desk", "ps_5_0"), ("ps_down", "ps_5_0"), ("ps_glass", "ps_5_0"), ("vs_mark", "vs_5_0"), ("ps_mark", "ps_5_0"), ("ps_busy", "ps_5_0")] {
        let (e, t) = (format!("{entry}\0"), format!("{target}\0"));
        let (mut code, mut errors) = (None, None);
        let done = unsafe {
            D3DCompile(source.as_ptr() as _, source.len(), PCSTR(c"glass.hlsl".as_ptr() as _), None, None::<&ID3DInclude>, PCSTR(e.as_ptr()), PCSTR(t.as_ptr()), D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors))
        };
        if done.is_err() {
            panic!("{entry}: {}", errors.map(|b| String::from_utf8_lossy(&bytes(&b)).into_owned()).unwrap_or_default());
        }
        std::fs::write(out.join(format!("{entry}.cso")), bytes(&code.unwrap())).unwrap();
    }
}
