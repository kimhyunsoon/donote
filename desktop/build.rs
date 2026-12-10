fn main() {
    // exe 리소스와 창 아이콘은 icons/ 에서 오고, icons/ 는 source.svg 에서 만들어진다.
    println!("cargo:rerun-if-changed=icons/source.svg");
    tauri_build::build();
}
