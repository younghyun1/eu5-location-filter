//! About dialog links and opening them outside the application.

use crate::AppError;
use crate::app::i18n::Text;

/// Links in the About dialog.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Link {
    /// Author's GitHub profile.
    Github,
    /// cyhdev.com.
    Website,
    /// Author's LinkedIn profile.
    Linkedin,
}

impl Link {
    /// Every link in dialog order.
    pub(crate) const ALL: [Self; 3] = [Self::Github, Self::Website, Self::Linkedin];

    /// Target URL; always HTTPS, which both openers require.
    #[must_use]
    pub(crate) const fn url(self) -> &'static str {
        match self {
            Self::Github => "https://github.com/younghyun1",
            Self::Website => "https://cyhdev.com",
            Self::Linkedin => "https://www.linkedin.com/in/young-hyun-chi-553431376/",
        }
    }

    /// Button label.
    #[must_use]
    pub(crate) const fn title(self) -> Text {
        match self {
            Self::Github => Text::AboutLinkGithub,
            Self::Website => Text::AboutLinkWebsite,
            Self::Linkedin => Text::AboutLinkLinkedin,
        }
    }
}

/// Opens a link: on desktop with the platform opener (`open` on macOS, `rundll32` with the
/// URL protocol handler on Windows, `xdg-open` elsewhere), in the browser with
/// `window.open(url, "_blank")`, which the frame sandbox allows as a popup.
///
/// # Errors
///
/// Returns `AppError::Ui` when the opener cannot be started or the browser refuses the popup.
pub(crate) fn open(link: Link) -> Result<(), AppError> {
    open_url(link.url())
}

/// Browser build: the host bridge owns `window.open` and refuses non-HTTPS targets.
#[cfg(all(feature = "web", target_family = "wasm"))]
fn open_url(url: &str) -> Result<(), AppError> {
    crate::app::host::open_url(url)
}

/// Desktop build: starts the platform opener with no inherited streams and reaps it on a short
/// lived thread, so the update loop never blocks and the child never lingers as a zombie.
#[cfg(feature = "desktop")]
fn open_url(url: &str) -> Result<(), AppError> {
    use std::process::Stdio;

    if !url.starts_with("https://") {
        return Err(AppError::Ui(format!(
            "refusing to open a non-HTTPS link: {url}"
        )));
    }
    let mut command = opener_command(Opener::host(), url);
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| AppError::Ui(format!("starting {program} for {url} failed: {error}")))?;
    let reaper = std::thread::Builder::new()
        .name(String::from("link-opener"))
        .spawn(move || {
            // The opener's exit status carries nothing the interface could act on.
            let _status = child.wait();
        });
    match reaper {
        Ok(_handle) => Ok(()),
        Err(error) => Err(AppError::Ui(format!(
            "could not wait for {program}: {error}"
        ))),
    }
}

/// How a desktop system opens a URL with its default browser.
#[cfg(feature = "desktop")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Opener {
    /// `open <url>`.
    MacOs,
    /// `rundll32 url.dll,FileProtocolHandler <url>`.
    Windows,
    /// `xdg-open <url>`, on Linux and other Unix desktops.
    Xdg,
}

#[cfg(feature = "desktop")]
impl Opener {
    /// The opener of the system this build runs on.
    const fn host() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Xdg
        }
    }
}

/// Command that opens `url`. The URL is always one argument of a program started directly, so
/// no shell ever parses it.
#[cfg(feature = "desktop")]
fn opener_command(opener: Opener, url: &str) -> std::process::Command {
    use std::process::Command;

    match opener {
        Opener::MacOs => {
            let mut command = Command::new("open");
            command.arg(url);
            command
        }
        Opener::Windows => {
            // Windows has no opener program on the path. `cmd /C start` would work but parses
            // its argument as a command line, where an `&` in a URL starts a second command,
            // and it flashes a console window. The URL protocol handler of `url.dll`, run
            // through `rundll32`, takes the URL as it is and has no window of its own.
            let mut command = Command::new("rundll32");
            command.args(["url.dll,FileProtocolHandler", url]);
            command
        }
        Opener::Xdg => {
            let mut command = Command::new("xdg-open");
            command.arg(url);
            command
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Link;
    use crate::app::i18n::Text;

    #[test]
    fn every_link_is_an_https_url_with_its_own_label() {
        for link in Link::ALL {
            assert!(link.url().starts_with("https://"), "{link:?}");
        }
        let titles: Vec<Text> = Link::ALL.iter().map(|link| link.title()).collect();
        assert_eq!(
            titles,
            [
                Text::AboutLinkGithub,
                Text::AboutLinkWebsite,
                Text::AboutLinkLinkedin
            ]
        );
    }

    #[test]
    fn urls_are_distinct() {
        for (index, link) in Link::ALL.iter().enumerate() {
            for other in &Link::ALL[index + 1..] {
                assert_ne!(link.url(), other.url());
            }
        }
    }

    /// Program and arguments of the command an opener builds for `url`.
    #[cfg(feature = "desktop")]
    fn command_line(opener: super::Opener, url: &str) -> Vec<String> {
        let command = super::opener_command(opener, url);
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|part| part.to_string_lossy().into_owned())
            .collect()
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn each_system_opens_a_url_with_its_own_program() {
        use super::Opener;

        let url = Link::Website.url();
        assert_eq!(command_line(Opener::MacOs, url), ["open", url]);
        assert_eq!(command_line(Opener::Xdg, url), ["xdg-open", url]);
        assert_eq!(
            command_line(Opener::Windows, url),
            ["rundll32", "url.dll,FileProtocolHandler", url]
        );
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn the_host_opener_matches_the_build_target() {
        use super::Opener;

        let expected = if cfg!(target_os = "macos") {
            Opener::MacOs
        } else if cfg!(target_os = "windows") {
            Opener::Windows
        } else {
            Opener::Xdg
        };
        assert_eq!(Opener::host(), expected);
        // The program for this target is the first word of what would be started.
        let program = match expected {
            Opener::MacOs => "open",
            Opener::Windows => "rundll32",
            Opener::Xdg => "xdg-open",
        };
        let line = command_line(Opener::host(), Link::Github.url());
        assert_eq!(line.first().map(String::as_str), Some(program));
    }

    #[cfg(feature = "desktop")]
    #[test]
    fn link_urls_need_no_quoting_on_a_command_line() {
        // `rundll32` reads the rest of its command line raw, so a URL that the process
        // launcher had to quote would reach the handler with the quotes in it.
        for link in Link::ALL {
            assert!(
                link.url()
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() && byte != b'"'),
                "{link:?}"
            );
        }
    }
}
