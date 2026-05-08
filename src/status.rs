use console::{style, Color};

pub fn line(verb: &str, color: Color, message: impl AsRef<str>) {
    eprintln!("{:>12} {}", style(verb).fg(color).bold(), message.as_ref());
}

pub fn updating(message: impl AsRef<str>) {
    line("Updating", Color::Cyan, message);
}

pub fn downloading(message: impl AsRef<str>) {
    line("Downloading", Color::Cyan, message);
}

pub fn fresh(message: impl AsRef<str>) {
    line("Fresh", Color::Cyan, message);
}

pub fn compiling(message: impl AsRef<str>) {
    line("Compiling", Color::Green, message);
}

pub fn finished(message: impl AsRef<str>) {
    line("Finished", Color::Green, message);
}

pub fn running(message: impl AsRef<str>) {
    line("Running", Color::Green, message);
}

pub fn warn(message: impl AsRef<str>) {
    eprintln!(
        "{}: {}",
        style("warning").fg(Color::Yellow).bold(),
        message.as_ref()
    );
}

pub fn error(message: impl AsRef<str>) {
    eprintln!(
        "{}: {}",
        style("error").fg(Color::Red).bold(),
        message.as_ref()
    );
}
