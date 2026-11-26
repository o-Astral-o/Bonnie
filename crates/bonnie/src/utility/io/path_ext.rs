use crate::prelude::*;

pub trait PathExt {
    fn append_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf;
}

impl PathExt for Path {
    fn append_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf {
        let ext = extension.as_ref();

        let mut result = self.to_path_buf();

        match self.extension() {
            Some(old_ext) => {
                let final_ext = format!("{}.{}", old_ext.display(), ext.display());
                result.set_extension(final_ext);
            }
            None => {
                result.set_extension(ext);
            }
        }

        result
    }
}

pub trait StringPathExt {
    fn as_path(&self) -> &Path;
    fn to_path(&self) -> PathBuf;
    fn file_stem(&self) -> TemplateResult<&str>;
    fn file_name(&self) -> TemplateResult<&str>;

    /// Return the file name with everything after the first '.' removed.
    /// Examples: "archive.tar.gz" -> "archive", ".gitignore" -> "".
    fn file_name_purge_extensions(&self) -> String;

    /// Return the whole path with everything after the first '.' of its file name removed.
    ///
    /// The directories the name carries are kept, which is what separates this from
    /// [`StringPathExt::file_name_purge_extensions`]. Both separators are recognised, since the
    /// titles spell their paths with whichever the tools that built them used.
    ///
    /// Examples: `weapons/colt45/shot_00.wav` -> `weapons/colt45/shot_00`,
    /// `archive.tar.gz` -> `archive`.
    fn purge_extensions(&self) -> String;
}

impl<T> StringPathExt for T
where
    T: AsRef<str> + ?Sized,
{
    fn as_path(&self) -> &Path {
        Path::new(self.as_ref())
    }

    fn to_path(&self) -> PathBuf {
        PathBuf::from(self.as_ref())
    }

    fn file_stem(&self) -> TemplateResult<&str> {
        self.as_path()
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| TemplateError::from("String has no file stem"))
    }

    fn file_name(&self) -> TemplateResult<&str> {
        self.as_path()
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| TemplateError::from("String has no file name"))
    }

    fn file_name_purge_extensions(&self) -> String {
        // Prefer the UTF-8 fast path to avoid allocation; fall back to to_string_lossy for non-UTF-8.
        if let Some(os_name) = self.as_path().file_name() {
            if let Some(s) = os_name.to_str() {
                match s.find('.') {
                    Some(0) => String::new(),
                    Some(idx) => s[..idx].to_string(),
                    None => s.to_string(),
                }
            } else {
                let s = os_name.to_string_lossy();
                match s.find('.') {
                    Some(0) => String::new(),
                    Some(idx) => s[..idx].to_string(),
                    None => s.into_owned(),
                }
            }
        } else {
            String::new()
        }
    }

    fn purge_extensions(&self) -> String {
        let name = self.as_ref();
        // Scanned rather than taken through `Path`, so a backslash separates on every host and
        // not just Windows: these are the title's own paths, not the running system's.
        let file_name = name.rfind(['/', '\\']).map_or(0, |index| index + 1);

        match name[file_name..].find('.') {
            Some(0) => name[..file_name].to_string(),
            Some(index) => name[..file_name + index].to_string(),
            None => name.to_string(),
        }
    }
}
