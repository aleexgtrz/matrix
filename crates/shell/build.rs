//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/matriz.ico")
        .set_manifest_file("res/matriz.manifest")
        .set("ProductName", "Matriz")
        .set("FileDescription", "Matriz")
        .set("CompanyName", "Matriz contributors")
        .set("OriginalFilename", "matriz.exe")
        .set("InternalName", "matriz")
        .set("LegalCopyright", "Matriz contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
