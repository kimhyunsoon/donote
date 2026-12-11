/// 원격 페이지가 부를 수 있는 명령. capabilities/remote.json 이 이 명령들의 allow 권한을 준다.
const COMMANDS: &[&str] = &[
    "desktop_front",
    "desktop_notify",
    "desktop_badge",
    "desktop_autostart",
    "desktop_set_autostart",
    "desktop_open_file",
    "desktop_open_folder",
    "desktop_version",
    "desktop_check_update",
    "desktop_clipboard_files",
    "desktop_take_file",
];

fn main() {
    // exe 리소스와 창 아이콘은 icons/ 에서 오고, icons/ 는 source.svg 에서 만들어진다.
    println!("cargo:rerun-if-changed=icons/source.svg");
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri 빌드 설정을 읽지 못했어요");
}
