fn main() {
    // Bundles the Tabler outline icons (data/icons/symbolic) into the binary.
    glib_build_tools::compile_resources(&["."], "icons.gresource.xml", "icons.gresource");
}
