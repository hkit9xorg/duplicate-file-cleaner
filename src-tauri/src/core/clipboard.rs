//! Clipboard file that cua Windows: CF_HDROP + "Preferred DropEffect".
//!
//! - Ctrl+C ghi CF_HDROP kem DropEffect = 1 (DROPEFFECT_COPY).
//! - Ctrl+X ghi CF_HDROP kem DropEffect = 2 (DROPEFFECT_MOVE).
//! - Doc clipboard lay danh sach file + drop effect de biet copy hay cut.
//!
//! Nho do nguoi dung copy/cut trong app roi dan thang ra Explorer (va
//! nguoc lai). Tren he dieu hanh khac cac ham tra loi ro rang.

/// Ket qua doc clipboard file.
#[derive(Debug, Clone)]
pub struct ClipboardFiles {
    pub paths: Vec<String>,
    pub is_cut: bool,
}

/// Ghi danh sach file that vao clipboard Windows.
pub fn set_files(paths: &[String], is_cut: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::set_files(paths, is_cut)
    }
    #[cfg(not(windows))]
    {
        let _ = (paths, is_cut);
        Err("Copy/Cut file thật (CF_HDROP) chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Doc danh sach file + trang thai cut/copy tu clipboard Windows.
pub fn get_files() -> Result<ClipboardFiles, String> {
    #[cfg(windows)]
    {
        imp::get_files()
    }
    #[cfg(not(windows))]
    {
        Err("Dán file thật (CF_HDROP) chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Ghi text (duong dan) vao clipboard.
pub fn set_text(text: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::set_text(text)
    }
    #[cfg(not(windows))]
    {
        let _ = text;
        Err("Clipboard text qua backend chỉ hỗ trợ trên Windows.".to_string())
    }
}

/// Xoa clipboard (dung sau khi cut-paste thanh cong toan bo).
pub fn clear() -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::clear()
    }
    #[cfg(not(windows))]
    {
        Err("Clipboard chỉ hỗ trợ trên Windows.".to_string())
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::path::PathBuf;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };

    use super::ClipboardFiles;

    /// Dinh dang clipboard chuan cho danh sach file.
    const CF_HDROP: u32 = 15;
    /// Dinh dang clipboard chuan cho text Unicode.
    const CF_UNICODETEXT: u32 = 13;
    const DROPEFFECT_COPY: u32 = 1;
    const DROPEFFECT_MOVE: u32 = 2;

    /// Cau truc DROPFILES cua Win32 (shellapi.h).
    #[repr(C)]
    struct DropFiles {
        p_files: u32,
        pt_x: i32,
        pt_y: i32,
        f_nc: i32,
        f_wide: i32,
    }

    /// Mo clipboard va tu dong dong khi roi khoi scope.
    struct ClipboardGuard;

    impl ClipboardGuard {
        fn open() -> Result<Self, String> {
            // SAFETY: OpenClipboard(None) gan clipboard voi task hien tai;
            // guard dam bao CloseClipboard duoc goi mot lan.
            unsafe { OpenClipboard(None) }
                .map_err(|e| format!("Không mở được clipboard Windows: {e}"))?;
            Ok(Self)
        }
    }

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            // SAFETY: clipboard dang mo boi guard nay.
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    fn wide_null(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn preferred_drop_effect_format() -> Result<u32, String> {
        let name = wide_null("Preferred DropEffect");
        // SAFETY: name la chuoi UTF-16 ket thuc bang NUL, song den het loi goi.
        let format = unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) };
        if format == 0 {
            return Err("Không đăng ký được định dạng Preferred DropEffect.".to_string());
        }
        Ok(format)
    }

    /// Cap phat bo nho di dong (GMEM_MOVEABLE) va chep bytes vao.
    /// Thanh cong: quyen so huu chuyen cho clipboard sau SetClipboardData.
    fn alloc_and_copy(bytes: &[u8]) -> Result<HGLOBAL, String> {
        // SAFETY: cap phat dung kich thuoc, khoa, chep, mo khoa theo dung
        // giao thuc GlobalAlloc/GlobalLock cua Win32.
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len())
                .map_err(|e| format!("Không cấp phát được bộ nhớ clipboard: {e}"))?;
            let ptr = GlobalLock(handle) as *mut u8;
            if ptr.is_null() {
                let _ = GlobalFree(handle);
                return Err("Không khóa được bộ nhớ clipboard.".to_string());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            let _ = GlobalUnlock(handle);
            Ok(handle)
        }
    }

    fn absolute_path(path: &str) -> String {
        let clean = dup_core::long_path::strip_extended_length_prefix(path);
        let buf = PathBuf::from(&clean);
        if buf.is_absolute() {
            clean
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(buf).to_string_lossy().into_owned()
        } else {
            clean
        }
    }

    pub fn set_files(paths: &[String], is_cut: bool) -> Result<(), String> {
        if paths.is_empty() {
            return Err("Chưa chọn file nào để copy/cut.".to_string());
        }

        // Dong goi DROPFILES + danh sach duong dan UTF-16, ket thuc bang
        // hai ky tu NUL lien tiep.
        let header = DropFiles {
            p_files: std::mem::size_of::<DropFiles>() as u32,
            pt_x: 0,
            pt_y: 0,
            f_nc: 0,
            f_wide: 1,
        };
        let mut payload: Vec<u8> = Vec::new();
        // SAFETY: DropFiles la repr(C) chua toan so nguyen, doc bytes an toan.
        let header_bytes = unsafe {
            std::slice::from_raw_parts(
                &header as *const DropFiles as *const u8,
                std::mem::size_of::<DropFiles>(),
            )
        };
        payload.extend_from_slice(header_bytes);
        for path in paths {
            for unit in absolute_path(path).encode_utf16() {
                payload.extend_from_slice(&unit.to_le_bytes());
            }
            payload.extend_from_slice(&0u16.to_le_bytes());
        }
        payload.extend_from_slice(&0u16.to_le_bytes());

        let effect: u32 = if is_cut {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        };

        // Cap phat ca hai khoi truoc khi xoa clipboard cu, tranh mat du
        // lieu cu neu cap phat that bai giua chung.
        let files_mem = alloc_and_copy(&payload)?;
        let effect_mem = match alloc_and_copy(&effect.to_le_bytes()) {
            Ok(mem) => mem,
            Err(e) => {
                // SAFETY: files_mem chua giao cho clipboard.
                unsafe {
                    let _ = GlobalFree(files_mem);
                }
                return Err(e);
            }
        };
        let effect_format = match preferred_drop_effect_format() {
            Ok(format) => format,
            Err(e) => {
                // SAFETY: ca hai khoi chua giao cho clipboard.
                unsafe {
                    let _ = GlobalFree(files_mem);
                    let _ = GlobalFree(effect_mem);
                }
                return Err(e);
            }
        };

        let _guard = ClipboardGuard::open()?;
        // SAFETY: clipboard dang mo; sau SetClipboardData thanh cong,
        // clipboard so huu bo nho nen khong duoc GlobalFree nua.
        unsafe {
            if let Err(e) = EmptyClipboard() {
                let _ = GlobalFree(files_mem);
                let _ = GlobalFree(effect_mem);
                return Err(format!("Không xóa được clipboard cũ: {e}"));
            }
            if let Err(e) = SetClipboardData(CF_HDROP, HANDLE(files_mem.0)) {
                let _ = GlobalFree(files_mem);
                let _ = GlobalFree(effect_mem);
                return Err(format!("Không ghi được CF_HDROP vào clipboard: {e}"));
            }
            if let Err(e) = SetClipboardData(effect_format, HANDLE(effect_mem.0)) {
                let _ = GlobalFree(effect_mem);
                return Err(format!(
                    "Đã ghi danh sách file nhưng không ghi được Preferred DropEffect: {e}"
                ));
            }
        }
        Ok(())
    }

    pub fn get_files() -> Result<ClipboardFiles, String> {
        let _guard = ClipboardGuard::open()?;
        // SAFETY: clipboard dang mo trong suot ham; moi GlobalLock deu co
        // GlobalUnlock tuong ung truoc khi guard dong clipboard.
        unsafe {
            if IsClipboardFormatAvailable(CF_HDROP).is_err() {
                return Err("Clipboard không chứa file nào để dán.".to_string());
            }
            let handle = GetClipboardData(CF_HDROP)
                .map_err(|e| format!("Không đọc được CF_HDROP từ clipboard: {e}"))?;
            let mem = HGLOBAL(handle.0);
            let size = GlobalSize(mem);
            let ptr = GlobalLock(mem) as *const u8;
            if ptr.is_null() || size < std::mem::size_of::<DropFiles>() {
                if !ptr.is_null() {
                    let _ = GlobalUnlock(mem);
                }
                return Err("Dữ liệu file trong clipboard không hợp lệ.".to_string());
            }
            let bytes = std::slice::from_raw_parts(ptr, size).to_vec();
            let _ = GlobalUnlock(mem);

            let paths = parse_drop_files(&bytes)?;
            if paths.is_empty() {
                return Err("Clipboard không chứa file nào để dán.".to_string());
            }

            // Doc Preferred DropEffect de biet cut (MOVE) hay copy.
            let mut is_cut = false;
            if let Ok(format) = preferred_drop_effect_format() {
                if IsClipboardFormatAvailable(format).is_ok() {
                    if let Ok(effect_handle) = GetClipboardData(format) {
                        let effect_mem = HGLOBAL(effect_handle.0);
                        let effect_ptr = GlobalLock(effect_mem) as *const u8;
                        if !effect_ptr.is_null() && GlobalSize(effect_mem) >= 4 {
                            let mut raw = [0u8; 4];
                            std::ptr::copy_nonoverlapping(effect_ptr, raw.as_mut_ptr(), raw.len());
                            is_cut = u32::from_le_bytes(raw) & DROPEFFECT_MOVE != 0;
                        }
                        if !effect_ptr.is_null() {
                            let _ = GlobalUnlock(effect_mem);
                        }
                    }
                }
            }

            Ok(ClipboardFiles { paths, is_cut })
        }
    }

    fn parse_drop_files(bytes: &[u8]) -> Result<Vec<String>, String> {
        if bytes.len() < std::mem::size_of::<DropFiles>() {
            return Err("Dữ liệu DROPFILES quá ngắn.".to_string());
        }
        let read_u32 = |offset: usize| -> u32 {
            u32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ])
        };
        let offset = read_u32(0) as usize;
        let f_wide = read_u32(16) != 0;
        if offset >= bytes.len() {
            return Err("Dữ liệu DROPFILES không hợp lệ (offset).".to_string());
        }
        let data = &bytes[offset..];
        let mut paths = Vec::new();
        if f_wide {
            let units: Vec<u16> = data
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            for part in units.split(|&u| u == 0) {
                if part.is_empty() {
                    break;
                }
                paths.push(String::from_utf16_lossy(part));
            }
        } else {
            for part in data.split(|&b| b == 0) {
                if part.is_empty() {
                    break;
                }
                paths.push(String::from_utf8_lossy(part).into_owned());
            }
        }
        Ok(paths)
    }

    pub fn set_text(text: &str) -> Result<(), String> {
        let wide = wide_null(text);
        let mut payload = Vec::with_capacity(wide.len() * 2);
        for unit in wide {
            payload.extend_from_slice(&unit.to_le_bytes());
        }
        let mem = alloc_and_copy(&payload)?;
        let _guard = ClipboardGuard::open()?;
        // SAFETY: clipboard dang mo; SetClipboardData thanh cong thi
        // clipboard so huu bo nho.
        unsafe {
            if let Err(e) = EmptyClipboard() {
                let _ = GlobalFree(mem);
                return Err(format!("Không xóa được clipboard cũ: {e}"));
            }
            if let Err(e) = SetClipboardData(CF_UNICODETEXT, HANDLE(mem.0)) {
                let _ = GlobalFree(mem);
                return Err(format!("Không ghi được text vào clipboard: {e}"));
            }
        }
        Ok(())
    }

    pub fn clear() -> Result<(), String> {
        let _guard = ClipboardGuard::open()?;
        // SAFETY: clipboard dang mo boi guard.
        unsafe { EmptyClipboard() }.map_err(|e| format!("Không xóa được clipboard: {e}"))
    }

    // Tranh canh bao unused cho c_void khi bien dich mot so cau hinh.
    #[allow(dead_code)]
    fn _assert_c_void(_: *mut c_void) {}
}
