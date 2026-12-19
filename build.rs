fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/tcron.ico");
        res.set("ProductName", "Tcron");
        res.set("FileDescription", "Tcron - cronómetro y cuenta atrás para estudiar");
        res.set("LegalCopyright", "Tcron");
        if let Err(e) = res.compile() {
            println!("cargo:warning=no se pudo incrustar el icono: {e}");
        }
    }
}
