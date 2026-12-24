//! The errors of the file provider — the exceptions of `blackcube/fileprovider` and the ones of League Flysystem it
//! lets through, each under the name and with the message the PHP gives it. Where the PHP ends a message with the
//! warning of the function that failed (`file_get_contents(...): Failed to open stream: ...`), the message ends here
//! with what the system answered.

use std::fmt;

/// Why the file provider refuses. The list grows with what the provider learns to do: a `match` on it keeps an arm
/// for the errors to come, and [`FileProviderError::name`] tells any of them.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum FileProviderError {
    /// No filesystem is registered under the alias — `UnknownFilesystemException`.
    UnknownFilesystem(String),
    /// No filesystem is registered at all — the `RuntimeException` of `FileProvider::findPathFilesystem()` —, or a
    /// `CacheFile` is told no folder or no URL — the one of `CacheFile::cacheFile()`.
    Runtime(String),
    /// A path holds a character that is not to be in a path — `CorruptedPathDetected`.
    CorruptedPathDetected(String),
    /// A path climbs above the root of its filesystem — `PathTraversalDetected`.
    PathTraversalDetected(String),
    /// A visibility is neither `public` nor `private` — `InvalidVisibilityProvided`.
    InvalidVisibilityProvided(String),
    /// `UnableToReadFile`.
    UnableToReadFile(String),
    /// `UnableToWriteFile`.
    UnableToWriteFile(String),
    /// `UnableToDeleteFile`.
    UnableToDeleteFile(String),
    /// `UnableToDeleteDirectory`.
    UnableToDeleteDirectory(String),
    /// `UnableToCreateDirectory`.
    UnableToCreateDirectory(String),
    /// `UnableToMoveFile`.
    UnableToMoveFile(String),
    /// `UnableToCopyFile`.
    UnableToCopyFile(String),
    /// The MIME type, the size, the date or the visibility of a file cannot be told — `UnableToRetrieveMetadata`.
    UnableToRetrieveMetadata(String),
    /// `UnableToSetVisibility`.
    UnableToSetVisibility(String),
    /// `UnableToListContents`: a symbolic link met by a listing is one of its reasons, where the PHP chains a
    /// `SymbolicLinkEncountered`.
    UnableToListContents(String),
    /// Whether a file is there cannot be told — `UnableToCheckFileExistence`.
    UnableToCheckFileExistence(String),
    /// Whether a directory is there cannot be told — `UnableToCheckDirectoryExistence`.
    UnableToCheckDirectoryExistence(String),
    /// A filesystem is given neither credentials nor a key and a secret — `InvalidConfigurationException`.
    InvalidConfiguration(String),
    /// What an S3 refused and that no error of Flysystem wraps — the `S3Exception` the PHP lets through when the
    /// placeholder of a directory cannot be deleted.
    S3(String),
    /// An image driver that is not known, or not available — the `InvalidArgumentException` of
    /// `ImageManagerFactory`.
    InvalidArgument(String),
    /// An image, a watermark or a colour that cannot be read — the `DecoderException` of Intervention Image.
    Decoder(String),
    /// A width or a height below 1 — the `GeometryException` of Intervention Image.
    Geometry(String),
    /// A size of zero the PHP divides by — `DivisionByZeroError`.
    DivisionByZero(String),
    /// A quality an encoder refuses, a canvas without a width or a height — the `ValueError` of GD —, the empty
    /// name of an attribute to set on an SVG — the one of `DOMElement::setAttribute()`.
    Value(String),
    /// An offset left out beside the other one — the `TypeError` of the PHP.
    Type(String),
    /// A format the image driver does not write — the `NotSupportedException` of Intervention Image.
    NotSupported(String),
    /// An image that cannot be written — the `EncoderException` of Intervention Image.
    Encoder(String),
    /// An attribute to set on an SVG whose name is not one XML takes — the `DOMException` of
    /// `DOMElement::setAttribute()`.
    Dom(String),
}

impl FileProviderError {
    /// No filesystem under this alias.
    pub fn unknown_filesystem(alias: &str) -> FileProviderError {
        FileProviderError::UnknownFilesystem(format!("Unknown filesystem alias: {alias}"))
    }

    /// No filesystem at all. The PHP goes on with where its configuration is set (`params.php`): left out, as
    /// `@blackcube/fileprovider` leaves it out.
    pub fn no_filesystems() -> FileProviderError {
        FileProviderError::Runtime("No filesystems configured.".to_string())
    }

    /// `CacheFile` is told no folder to write in. As for [`FileProviderError::no_filesystems`], the PHP goes on with
    /// where its configuration is set: left out.
    pub fn cache_path_not_configured() -> FileProviderError {
        FileProviderError::Runtime("cachePath is not configured.".to_string())
    }

    /// `CacheFile` is told no URL its folder is served at.
    pub fn cache_url_not_configured() -> FileProviderError {
        FileProviderError::Runtime("cacheUrl is not configured.".to_string())
    }

    /// A character that is not to be in a path.
    pub fn corrupted_path(path: &str) -> FileProviderError {
        FileProviderError::CorruptedPathDetected(format!("Corrupted path detected: {path}"))
    }

    /// A path that climbs above its root.
    pub fn path_traversal(path: &str) -> FileProviderError {
        FileProviderError::PathTraversalDetected(format!("Path traversal detected: {path}"))
    }

    /// A visibility that is neither `public` nor `private`: the message names the constants of the PHP.
    pub fn invalid_visibility(provided: &str) -> FileProviderError {
        FileProviderError::InvalidVisibilityProvided(format!(
            "Invalid visibility provided. Expected either League\\Flysystem\\Visibility::PUBLIC or \
             League\\Flysystem\\Visibility::PRIVATE, received '{provided}'"
        ))
    }

    pub fn unable_to_read_file(location: &str, reason: &str) -> FileProviderError {
        let message = format!("Unable to read file from location: {location}. {reason}");

        FileProviderError::UnableToReadFile(message.trim_end().to_string())
    }

    pub fn unable_to_write_file(location: &str, reason: &str) -> FileProviderError {
        let message = format!("Unable to write file at location: {location}. {reason}");

        FileProviderError::UnableToWriteFile(message.trim_end().to_string())
    }

    pub fn unable_to_delete_file(location: &str, reason: &str) -> FileProviderError {
        let message = format!("Unable to delete file located at: {location}. {reason}");

        FileProviderError::UnableToDeleteFile(message.trim_end().to_string())
    }

    pub fn unable_to_delete_directory(location: &str, reason: &str) -> FileProviderError {
        let message = format!("Unable to delete directory located at: {location}. {reason}");

        FileProviderError::UnableToDeleteDirectory(message.trim_end().to_string())
    }

    pub fn unable_to_create_directory(dirname: &str, reason: &str) -> FileProviderError {
        let message = format!("Unable to create a directory at {dirname}. {reason}");

        FileProviderError::UnableToCreateDirectory(message.trim_end().to_string())
    }

    pub fn unable_to_move_file(source: &str, destination: &str, reason: &str) -> FileProviderError {
        FileProviderError::UnableToMoveFile(format!(
            "Unable to move file from {source} to {destination}, because {reason}"
        ))
    }

    pub fn unable_to_copy_file(source: &str, destination: &str, reason: &str) -> FileProviderError {
        FileProviderError::UnableToCopyFile(format!(
            "Unable to copy file from {source} to {destination}, because {reason}"
        ))
    }

    /// A copy that failed for a reason the message does not tell — `UnableToCopyFile::fromLocationTo()`.
    pub fn unable_to_copy_file_from_location_to(source: &str, destination: &str) -> FileProviderError {
        FileProviderError::UnableToCopyFile(format!("Unable to copy file from {source} to {destination}"))
    }

    /// A move that failed because of the copy or of the deletion it is made of: it takes their message —
    /// `UnableToMoveFile::fromLocationTo()`.
    pub fn unable_to_move_file_because_of(previous: &FileProviderError) -> FileProviderError {
        FileProviderError::UnableToMoveFile(previous.message().to_string())
    }

    pub fn unable_to_check_file_existence(path: &str) -> FileProviderError {
        FileProviderError::UnableToCheckFileExistence(format!("Unable to check existence for: {path}"))
    }

    pub fn unable_to_check_directory_existence(path: &str) -> FileProviderError {
        FileProviderError::UnableToCheckDirectoryExistence(format!("Unable to check existence for: {path}"))
    }

    /// Neither credentials nor a key and a secret.
    pub fn missing_credentials() -> FileProviderError {
        FileProviderError::InvalidConfiguration("Either credentials or key/secret pair must be provided".to_string())
    }

    /// What an S3 refused, as it tells it.
    pub fn s3(reason: &str) -> FileProviderError {
        FileProviderError::S3(reason.to_string())
    }

    pub fn unable_to_retrieve_mime_type(location: &str, reason: &str) -> FileProviderError {
        FileProviderError::unable_to_retrieve_metadata(location, "mime_type", reason)
    }

    pub fn unable_to_retrieve_file_size(location: &str, reason: &str) -> FileProviderError {
        FileProviderError::unable_to_retrieve_metadata(location, "file_size", reason)
    }

    pub fn unable_to_retrieve_last_modified(location: &str, reason: &str) -> FileProviderError {
        FileProviderError::unable_to_retrieve_metadata(location, "last_modified", reason)
    }

    pub fn unable_to_retrieve_visibility(location: &str, reason: &str) -> FileProviderError {
        FileProviderError::unable_to_retrieve_metadata(location, "visibility", reason)
    }

    /// A metadata that cannot be told: without a reason, the message ends with the space the PHP leaves there.
    pub fn unable_to_retrieve_metadata(location: &str, metadata_type: &str, reason: &str) -> FileProviderError {
        FileProviderError::UnableToRetrieveMetadata(format!(
            "Unable to retrieve the {metadata_type} for file at location: {location}. {reason}"
        ))
    }

    pub fn unable_to_set_visibility(filename: &str, reason: &str) -> FileProviderError {
        let message = format!("Unable to set visibility for file {filename}. {reason}");

        FileProviderError::UnableToSetVisibility(message.trim_end().to_string())
    }

    /// A listing that failed: the location as it was asked, the reason on its own paragraph.
    pub fn unable_to_list_contents(location: &str, deep: bool, reason: &str) -> FileProviderError {
        let listing = if deep == true { "deep" } else { "shallow" };

        FileProviderError::UnableToListContents(format!(
            "Unable to list contents for '{location}', {listing} listing\n\nReason: {reason}"
        ))
    }

    /// An image driver no name tells.
    pub fn unknown_driver(name: &str) -> FileProviderError {
        FileProviderError::InvalidArgument(format!("Unknown driver: {name}"))
    }

    /// An image driver that is known and that this build does not hold.
    pub fn driver_not_available(name: &str) -> FileProviderError {
        FileProviderError::InvalidArgument(format!("Driver \"{name}\" is not available"))
    }

    /// An image, a watermark or a colour that cannot be read.
    pub fn unable_to_decode_input() -> FileProviderError {
        FileProviderError::Decoder("Unable to decode input".to_string())
    }

    /// A width or a height below 1, as Intervention Image tells it.
    pub fn geometry(message: &str) -> FileProviderError {
        FileProviderError::Geometry(message.to_string())
    }

    /// A size of zero the PHP divides by.
    pub fn division_by_zero() -> FileProviderError {
        FileProviderError::DivisionByZero("Division by zero".to_string())
    }

    /// What GD refuses, as the PHP tells it.
    pub fn value(message: &str) -> FileProviderError {
        FileProviderError::Value(message.to_string())
    }

    /// `crop()` told an offset on x and none on y.
    pub fn crop_without_offset_y() -> FileProviderError {
        FileProviderError::Type(
            "Intervention\\Image\\Image::crop(): Argument #4 ($offset_y) must be of type int, null given".to_string(),
        )
    }

    /// A format the image driver does not write.
    pub fn unsupported_output_format(format: &str) -> FileProviderError {
        FileProviderError::NotSupported(format!("Unsupported output format: {format}"))
    }

    /// An image that cannot be written, with what the encoder tells.
    pub fn encoder(message: &str) -> FileProviderError {
        FileProviderError::Encoder(message.to_string())
    }

    /// An attribute to set on an SVG without a name.
    pub fn empty_attribute_name() -> FileProviderError {
        FileProviderError::Value(
            "DOMElement::setAttribute(): Argument #1 ($qualifiedName) must not be empty".to_string(),
        )
    }

    /// An attribute to set on an SVG under a name XML does not take.
    pub fn invalid_attribute_name() -> FileProviderError {
        FileProviderError::Dom("Invalid Character Error".to_string())
    }

    /// The name of the error in the PHP, without its namespace.
    pub fn name(&self) -> &'static str {
        match self {
            FileProviderError::UnknownFilesystem(_) => "UnknownFilesystemException",
            FileProviderError::Runtime(_) => "RuntimeException",
            FileProviderError::CorruptedPathDetected(_) => "CorruptedPathDetected",
            FileProviderError::PathTraversalDetected(_) => "PathTraversalDetected",
            FileProviderError::InvalidVisibilityProvided(_) => "InvalidVisibilityProvided",
            FileProviderError::UnableToReadFile(_) => "UnableToReadFile",
            FileProviderError::UnableToWriteFile(_) => "UnableToWriteFile",
            FileProviderError::UnableToDeleteFile(_) => "UnableToDeleteFile",
            FileProviderError::UnableToDeleteDirectory(_) => "UnableToDeleteDirectory",
            FileProviderError::UnableToCreateDirectory(_) => "UnableToCreateDirectory",
            FileProviderError::UnableToMoveFile(_) => "UnableToMoveFile",
            FileProviderError::UnableToCopyFile(_) => "UnableToCopyFile",
            FileProviderError::UnableToRetrieveMetadata(_) => "UnableToRetrieveMetadata",
            FileProviderError::UnableToSetVisibility(_) => "UnableToSetVisibility",
            FileProviderError::UnableToListContents(_) => "UnableToListContents",
            FileProviderError::UnableToCheckFileExistence(_) => "UnableToCheckFileExistence",
            FileProviderError::UnableToCheckDirectoryExistence(_) => "UnableToCheckDirectoryExistence",
            FileProviderError::InvalidConfiguration(_) => "InvalidConfigurationException",
            FileProviderError::S3(_) => "S3Exception",
            FileProviderError::InvalidArgument(_) => "InvalidArgumentException",
            FileProviderError::Decoder(_) => "DecoderException",
            FileProviderError::Geometry(_) => "GeometryException",
            FileProviderError::DivisionByZero(_) => "DivisionByZeroError",
            FileProviderError::Value(_) => "ValueError",
            FileProviderError::Type(_) => "TypeError",
            FileProviderError::NotSupported(_) => "NotSupportedException",
            FileProviderError::Encoder(_) => "EncoderException",
            FileProviderError::Dom(_) => "DOMException",
        }
    }

    /// The message of the error.
    pub fn message(&self) -> &str {
        match self {
            FileProviderError::UnknownFilesystem(message)
            | FileProviderError::Runtime(message)
            | FileProviderError::CorruptedPathDetected(message)
            | FileProviderError::PathTraversalDetected(message)
            | FileProviderError::InvalidVisibilityProvided(message)
            | FileProviderError::UnableToReadFile(message)
            | FileProviderError::UnableToWriteFile(message)
            | FileProviderError::UnableToDeleteFile(message)
            | FileProviderError::UnableToDeleteDirectory(message)
            | FileProviderError::UnableToCreateDirectory(message)
            | FileProviderError::UnableToMoveFile(message)
            | FileProviderError::UnableToCopyFile(message)
            | FileProviderError::UnableToRetrieveMetadata(message)
            | FileProviderError::UnableToSetVisibility(message)
            | FileProviderError::UnableToListContents(message)
            | FileProviderError::UnableToCheckFileExistence(message)
            | FileProviderError::UnableToCheckDirectoryExistence(message)
            | FileProviderError::InvalidConfiguration(message)
            | FileProviderError::S3(message)
            | FileProviderError::InvalidArgument(message)
            | FileProviderError::Decoder(message)
            | FileProviderError::Geometry(message)
            | FileProviderError::DivisionByZero(message)
            | FileProviderError::Value(message)
            | FileProviderError::Type(message)
            | FileProviderError::NotSupported(message)
            | FileProviderError::Encoder(message)
            | FileProviderError::Dom(message) => message,
        }
    }
}

impl fmt::Display for FileProviderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.message())
    }
}

impl std::error::Error for FileProviderError {}
