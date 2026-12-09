#[cfg(not(target_arch = "wasm32"))]
pub mod buscador;
pub mod ffmpeg;
pub mod finder;
mod firma;
#[cfg(not(target_arch = "wasm32"))]
pub mod instalador;
pub mod ytdlp;

pub use finder::{resolver_binarios, BinaryPaths};
pub use ytdlp::YtDlpCommand;
