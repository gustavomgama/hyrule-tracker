pub mod mem;
pub mod nx2saria;
pub mod player;
pub mod rekarina;
pub mod source;
pub mod tables;

pub use mem::{find_processes, memory_access, open_process, GameProcess, Mem, OpenError, Region};
pub use nx2saria::{ApiRead, ApiSettings, NX2SARIA_PORT};
pub use player::{LivePlayer, PlayerReader, PlayerStage};
pub use rekarina::{read_rekarina_tables, RekarinaTables};
pub use source::{spawn, LiveCommand, LiveEvent, LiveHandle, LiveOptions};

pub(crate) fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}
