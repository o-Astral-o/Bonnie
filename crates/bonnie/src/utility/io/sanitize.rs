use crate::prelude::*;

/// A trait used to clean paths, file names, or strings.
pub trait SanitizeExt {
    type T;

    /// Sanitizes a path, file name, or string and replaces invalid characters with "_".
    fn sanitized(&self) -> Self::T;
}

impl SanitizeExt for Path {
    type T = PathBuf;

    fn sanitized(&self) -> Self::T {
        let mut path = PathBuf::with_capacity(self.as_os_str().len());

        for component in self.components() {
            if let Component::Normal(part) = component {
                path.push(sanitize(part.to_string_lossy()));
            } else {
                path.push(component);
            }
        }

        path
    }
}

impl SanitizeExt for PathBuf {
    type T = PathBuf;

    fn sanitized(&self) -> Self::T {
        self.as_path().sanitized()
    }
}

impl SanitizeExt for &str {
    type T = String;

    fn sanitized(&self) -> Self::T {
        sanitize(self)
    }
}

impl SanitizeExt for String {
    type T = String;

    fn sanitized(&self) -> Self::T {
        sanitize(self)
    }
}

fn sanitize<S: AsRef<str>>(name: S) -> String {
    let name = name.as_ref();

    const REPLACEMENT: &str = "_";

    // TODO: Do we need to replace `@` for UE
    let result: Cow<str> = if name.contains("::") {
        Cow::Owned(name.replace("::", REPLACEMENT))
    } else {
        Cow::Borrowed(name)
    };

    porter_utils::SanitizeExt::sanitized(&result.as_ref())
}

#[test]
fn test_sanitize() {
    let names = [
        "valid-name_123",
        "invalid:name",
        "another/invalid|name",
        "./exported_files/game/*lol/haha::aaa",
    ];

    let expected = [
        "valid-name_123",
        "invalid_name",
        "another\\invalid_name",
        ".\\exported_files\\game\\_lol\\haha_aaa",
    ];

    for (name, expected_sanitized) in names.iter().zip(expected.iter()) {
        assert_eq!(
            name.as_path().sanitized().display().to_string(),
            *expected_sanitized
        );
    }
}
