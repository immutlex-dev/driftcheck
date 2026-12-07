//! Color-mode resolution and `Painter` SGR helper (adapted from Kagmus `ws-render`).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

#[must_use]
pub fn effective_color(mode: ColorMode) -> bool {
    use std::io::IsTerminal;
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => {
            if std::env::var_os("CLICOLOR_FORCE").is_some_and(|v| v == "1") {
                return true;
            }
            if std::env::var_os("NO_COLOR").is_some() {
                return false;
            }
            std::io::stdout().is_terminal()
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Painter {
    on: bool,
}

impl Painter {
    #[must_use]
    pub fn new(on: bool) -> Self {
        Self { on }
    }

    #[must_use]
    pub fn paint(self, sgr: &str, s: &str) -> String {
        if self.on {
            format!("\x1b[{sgr}m{s}\x1b[0m")
        } else {
            s.to_owned()
        }
    }

    #[must_use]
    pub fn red(self, s: &str) -> String {
        self.paint("31", s)
    }

    #[must_use]
    pub fn yellow(self, s: &str) -> String {
        self.paint("33", s)
    }

    #[must_use]
    pub fn cyan(self, s: &str) -> String {
        self.paint("36", s)
    }

    #[must_use]
    pub fn bold(self, s: &str) -> String {
        self.paint("1", s)
    }

    #[must_use]
    pub fn dim(self, s: &str) -> String {
        self.paint("2", s)
    }
}

#[cfg(test)]
mod tests {
    use super::{ColorMode, Painter, effective_color};

    #[test]
    fn effective_color_resolves_always_and_never() {
        assert!(effective_color(ColorMode::Always));
        assert!(!effective_color(ColorMode::Never));
        let _ = effective_color(ColorMode::Auto);
    }

    #[test]
    fn painter_off_is_a_passthrough() {
        let p = Painter::new(false);
        assert_eq!(p.red("x"), "x");
        assert_eq!(p.cyan("x"), "x");
        assert_eq!(p.bold("x"), "x");
    }

    #[test]
    fn painter_on_wraps_in_sgr() {
        let p = Painter::new(true);
        assert_eq!(p.red("x"), "\x1b[31mx\x1b[0m");
        assert_eq!(p.yellow("x"), "\x1b[33mx\x1b[0m");
        assert_eq!(p.cyan("x"), "\x1b[36mx\x1b[0m");
        assert_eq!(p.bold("x"), "\x1b[1mx\x1b[0m");
        assert_eq!(p.dim("x"), "\x1b[2mx\x1b[0m");
    }
}
