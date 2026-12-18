//! Model dung chung nam o crate loi `dup-core` de test duoc doc lap khong
//! can Tauri. Module nay chi re-export de giu cau truc thu muc theo dac ta.

pub use dup_core::models::{
    DeleteResult, DuplicateGroup, FileItem, FileOpError, FilePreview, PasteResult, ScanConfig,
    ScanFinished, ScanOutcome, ScanProgress, SensitiveConfig, SensitiveCounts, SensitiveFinding,
    SensitiveFinished, SensitiveOutcome, SensitiveProgress, SkippedFile,
};
