//! Gives the Windows program its icon and details. Does nothing on Linux and macOS.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/pista-local-ai.ico");
    #[cfg(windows)]
    {
        let mut details = winresource::WindowsResource::new();
        details
            .set_icon("assets/icons/pista-local-ai.ico")
            .set("ProductName", "Pista Local AI")
            .set("FileDescription", "Pista Local AI")
            .set("CompanyName", "RED-MLab")
            .set("LegalCopyright", "Copyright (c) 2026 RED-MLab, MIT License");
        if let Err(e) = details.compile() {
            println!("cargo:warning=The program will have no icon: {e}");
        }
    }
}
