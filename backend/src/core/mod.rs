// do 시리즈 앱들의 공통 사본 - 고칠 때 모든 앱에서 같이 고친다.
// 이 파일만 앱마다 모듈 목록이 다르다. multipart, static_files, webpush 는 그 기능을 쓰는 앱에만 둔다.
pub mod app;
pub mod config;
pub mod dates;
pub mod db;
pub mod js;
pub mod multipart;
pub mod password;
pub mod session;
pub mod static_files;
pub mod webpush;
