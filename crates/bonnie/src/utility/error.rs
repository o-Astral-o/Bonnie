//! The one error type for the whole tool. Hand-rolled: add a variant per failure that callers
//! want to tell apart, and a `From` for each library error that flows through `?`.
use std::fmt;

pub type TemplateResult<T> = Result<T, TemplateError>;

#[derive(Debug)]
pub enum TemplateError {
    Io(std::io::Error),
    Utf8(std::string::FromUtf8Error),
    Texture(porter_texture::TextureError),
    Model(porter_model::ModelError),
    Animation(porter_animation::AnimationError),
    Audio(porter_audio::AudioError),
    /// Bytes that don't match the structure being read.
    InvalidData(String),
    /// A format or variant that is recognised but not handled yet.
    Unsupported(String),
    /// Something that should be there isn't (an asset, a file, a key).
    NotFound(String),
    /// Anything else, with a message.
    String(String),
}

impl TemplateError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::InvalidData(message.into())
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::Unsupported(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::Utf8(err) => write!(f, "UTF-8 error: {err}"),
            Self::Texture(err) => write!(f, "Texture error: {err:?}"),
            Self::Model(err) => write!(f, "Model error: {err:?}"),
            Self::Animation(err) => write!(f, "Animation error: {err:?}"),
            Self::Audio(err) => write!(f, "Audio error: {err:?}"),
            Self::InvalidData(message) => write!(f, "Invalid data: {message}"),
            Self::Unsupported(message) => write!(f, "Unsupported: {message}"),
            Self::NotFound(message) => write!(f, "Not found: {message}"),
            Self::String(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for TemplateError {}

impl From<std::io::Error> for TemplateError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<std::string::FromUtf8Error> for TemplateError {
    fn from(value: std::string::FromUtf8Error) -> Self {
        Self::Utf8(value)
    }
}

impl From<porter_texture::TextureError> for TemplateError {
    fn from(value: porter_texture::TextureError) -> Self {
        Self::Texture(value)
    }
}

impl From<porter_model::ModelError> for TemplateError {
    fn from(value: porter_model::ModelError) -> Self {
        Self::Model(value)
    }
}

impl From<porter_animation::AnimationError> for TemplateError {
    fn from(value: porter_animation::AnimationError) -> Self {
        Self::Animation(value)
    }
}

impl From<porter_audio::AudioError> for TemplateError {
    fn from(value: porter_audio::AudioError) -> Self {
        Self::Audio(value)
    }
}

impl From<String> for TemplateError {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for TemplateError {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}
