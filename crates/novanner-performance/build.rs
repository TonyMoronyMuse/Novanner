//! 0.8.1: el helper elevado también lleva icono y metadatos
//! completos (antes no llevaba ninguno: un exe sin versión ni
//! compañía que pide elevación es justo lo que la heurística
//! de Defender mira mal; ver apps/shell/build.rs). El recurso
//! se enlaza solo en los binarios de este paquete.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/brand/novanner.ico");
    println!("cargo:rerun-if-changed=build.rs");
    // Solo Windows tiene recursos PE; en Linux no se compila nada.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resources = winresource::WindowsResource::new();
    if cfg!(not(windows)) {
        resources.set_toolkit_path("/");
    }
    resources.set_icon("../../assets/brand/novanner.ico");
    resources.set("ProductName", "Novanner by TonyMorony");
    resources.set("CompanyName", "TonyMorony");
    resources.set(
        "FileDescription",
        "Novanner by TonyMorony: ayudante de Rendimiento/Gaming (basado en Bear Performance, MIT)",
    );
    resources.set("InternalName", "novanner-performance-helper");
    resources.set("OriginalFilename", "novanner-performance-helper.exe");
    resources.set(
        "LegalCopyright",
        "TonyMorony. Basado en Bear Performance de Bear Client/Saayk (MIT)",
    );
    resources.set(
        "Comments",
        "Ayudante de codigo abierto: https://github.com/TonyMoronyMuse/Novanner",
    );
    if let Err(error) = resources.compile() {
        println!("cargo:warning=no se pudieron incrustar los recursos: {error}");
    }
}
