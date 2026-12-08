use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::FilterType,
};
use std::{fs::File, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=Gemini_Generated_Image_b2nn85b2nn85b2nn.jpeg");
    println!("cargo:rerun-if-changed=assets/settings.rc");
    let windows = std::env::var("CARGO_CFG_TARGET_OS")? == "windows";
    if !windows && std::env::var_os("CARGO_FEATURE_DESKTOP").is_none() {
        return Ok(());
    }
    let output = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("OUT_DIR missing")?);
    let source = image::open("Gemini_Generated_Image_b2nn85b2nn85b2nn.jpeg")?;
    let side = source.width().min(source.height());
    let mut artwork = source
        .crop_imm(side / 6, side / 6, side * 2 / 3, side * 2 / 3)
        .to_rgba8();
    let width = artwork.width() as f32;
    let radius = width * 0.21;
    for (column, row, pixel) in artwork.enumerate_pixels_mut() {
        let horizontal = (column as f32).clamp(radius, width - radius);
        let vertical = (row as f32).clamp(radius, width - radius);
        if (column as f32 - horizontal).hypot(row as f32 - vertical) > radius {
            pixel.0 = [0, 0, 0, 0];
        }
    }
    let mut frames = Vec::new();
    for size in [16, 20, 24, 32, 48, 64, 128, 256] {
        let resized = image::imageops::resize(&artwork, size, size, FilterType::Lanczos3);
        if size == 32 {
            std::fs::write(output.join("tray.rgba"), resized.as_raw())?;
        }
        if size == 256 {
            resized.save(output.join("RustSystemMQTTor.png"))?;
        }
        frames.push(IcoFrame::as_png(
            resized.as_raw(),
            size,
            size,
            ExtendedColorType::Rgba8,
        )?);
    }
    let icon = output.join("RustSystemMQTTor.ico");
    IcoEncoder::new(File::create(&icon)?).encode_images(&frames)?;
    if !windows {
        return Ok(());
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon.to_str().ok_or("Invalid icon path")?)
        .set("ProductName", "RustSystemMQTTor")
        .set("FileDescription", "RustSystemMQTTor - System telemetry for Home Assistant")
        .set_manifest(r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware></windowsSettings></application>
</assembly>"#);
    if std::env::var("CARGO_CFG_TARGET_ENV")? == "gnu" {
        resource.set_windres_path("windres").set_ar_path("llvm-ar");
    }
    resource.append_rc_content(include_str!("assets/settings.rc"));
    resource.compile()?;
    Ok(())
}
