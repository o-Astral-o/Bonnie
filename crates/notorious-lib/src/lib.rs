use std::path::PathBuf;
use libloading::Library;

type TransformFn = unsafe extern "C" fn(*const u8, usize, *mut u8, usize, *mut usize) -> i32;
pub struct Notorious {
    unpack: TransformFn,
    _lib: Library,
}

impl Notorious {
    // Load Notorious library & unpack function
    pub fn load() -> Result<Self, String> {
        let path = std::env::current_exe()
            .map(|exe| exe.with_file_name("notorious_lib.dll"))
            .unwrap_or_else(|_| PathBuf::from("notorious_lib.dll"));
        if !path.is_file() {
            return Err(format!("{} not found", path.display()));
        }

        let lib = unsafe { Library::new(&path) }.map_err(|e| e.to_string())?;
        let unpack: TransformFn =
            unsafe { *lib.get(c"nl_toc_unpack").map_err(|e| e.to_string())? };

        Ok(Self { unpack, _lib: lib })
    }

    // Unpack RPF9 Table of Contents
    pub fn unpack(&self, src: &[u8]) -> Result<Vec<u8>, i32> {
        let mut dst = vec![0u8; src.len()];
        let mut written = 0usize;
        let status = unsafe {
            (self.unpack)(src.as_ptr(), src.len(), dst.as_mut_ptr(), dst.len(), &mut written)
        };
        if status != 0 {
            return Err(status);
        }
        dst.truncate(written);
        Ok(dst)
    }
}