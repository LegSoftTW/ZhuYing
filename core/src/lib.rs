//! 注英的判斷核心：Mac 與 Windows 的輸入法外殼共用這一份。
//!
//! - [`Engine`]：把按鍵串切成中文詞、英文字、數字與標點。
//! - [`Composer`]：組字區狀態、游標、候選字、補完推薦、打錯鍵的修正、送出時機。
//! - [`Session`]：一個輸入對象的按鍵流程，外殼只要轉交按鍵、照 [`Update`] 更新畫面。

pub mod compile;
mod composer;
mod correct;
mod data;
mod engine;
mod memory;
mod model;
mod predict;
mod session;
mod syllable;
mod symbols;

pub use composer::{Composer, MAX_KEYS};
pub use data::{Data, Entries, Entry};
pub use engine::Engine;
pub use memory::UserMemory;
pub use model::{Candidate, Correction, Key, Kind, Language, Segment, Suggestion};
pub use predict::Predictor;
pub use session::{CandidateView, KeyCode, KeyEvent, Marked, Options, Session, Update};
pub use syllable::{join, parse_reading, Syl};
