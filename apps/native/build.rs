// <wtl> project: orca | file: apps/native/build.rs | author: watchthelight </wtl>
//! Writes the program's resources: its icon, its version information and its manifest.
//!
//! The Tauri bundler used to add these to the 2.5 program. This program has no bundler, so the
//! resource compiler does it here (tauri-winres, which is in the tree already for Tauri's own
//! build). The version information is what Explorer's Details tab and the release's `verify`
//! job read: product name Orca and the workspace version. The icon is the one the Tauri program
//! carried. The manifest depends on version 6 of the common controls, which the tray menu's
//! crate (muda, under tray-icon) needs: it imports from comctl32 what only version 6 has, and a
//! program without that dependency loads version 5 and does not start
//! (`STATUS_ENTRYPOINT_NOT_FOUND`). It also declares the program per-monitor DPI aware, and
//! names Windows 10 and 11 as supported. The resource goes into the tests too, which link the
//! same code and need the common controls.

use std::path::PathBuf;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="org.watchthelight.orca" version="1.0.0.0" processorArchitecture="*"/>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let icon = manifest_dir.join("../desktop/src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let icon = icon.canonicalize().expect("the icon file is in the repository");
    // The resource compiler wants forward slashes, and no extended-length prefix.
    let icon = icon.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");

    let mut resource = tauri_winres::WindowsResource::new();
    resource
        .set("ProductName", "Orca")
        .set("FileDescription", "Orca")
        .set("InternalName", "Orca")
        .set("OriginalFilename", "Orca.exe")
        .set("CompanyName", "watchthelight")
        .set("LegalCopyright", "Copyright (c) 2026 watchthelight")
        .set_icon(&icon)
        .set_manifest(MANIFEST);
    resource.compile_for_everything().expect("the resource step failed");
}
