pub fn strip_control_chars(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

pub fn quote_posix(s: &str) -> String {
    let cleaned = strip_control_chars(s);
    let escaped = cleaned.replace('\'', "'\\''");
    format!("'{escaped}'")
}

pub fn wget_command(url: &str, filename: &str) -> String {
    format!("wget -O {} {}", quote_posix(filename), quote_posix(url))
}

pub fn curl_command(url: &str, filename: &str) -> String {
    format!(
        "curl -fL --output {} {}",
        quote_posix(filename),
        quote_posix(url)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_plain() {
        assert_eq!(quote_posix("abc"), "'abc'");
    }

    #[test]
    fn quote_apostrophe() {
        assert_eq!(quote_posix("it's"), "'it'\\''s'");
    }

    #[test]
    fn quote_strips_control() {
        assert_eq!(quote_posix("a\nb\tc"), "'abc'");
    }

    #[test]
    fn commands_are_posix_shell_safe() {
        let cmd = wget_command("https://x/y.jpg", "n'a me.jpg");
        assert!(cmd.starts_with("wget -O 'n'\\''a me.jpg' 'https://x/y.jpg'"));
        let cmd = curl_command("https://x/y.jpg", "name.jpg");
        assert!(cmd.starts_with("curl -fL --output 'name.jpg' 'https://x/y.jpg'"));
    }
}
