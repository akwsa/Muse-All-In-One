//! Account names.

/// Safe account/profile name: no path traversal, control chars, or excess length.
pub fn sanitize_name(name: &str, fallback: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    while s.contains("..") {
        s = s.replace("..", " ");
    }
    let mut s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > 40 {
        s = s.chars().take(40).collect::<String>().trim().to_string();
    }
    if s.is_empty() {
        fallback.to_string()
    } else {
        s
    }
}

/// The suggested name for a new account: "Account 4" when three
/// exist, or the next number whose name is still free.
pub fn next_account_name<'a>(taken: impl Iterator<Item = &'a str> + Clone) -> String {
    (taken.clone().count() + 1..)
        .map(|n| format!("Account {n}"))
        .find(|name| !is_taken(name, taken.clone()))
        .unwrap_or_default()
}

/// The name for an account that comes from a file: its own, or with
/// "(cadangan)" behind it when that one is in use here.
pub fn imported_name<'a>(name: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    const LONGEST: usize = 40;
    let name = sanitize_name(name, "Akun");
    if !is_taken(&name, taken.clone()) {
        return name;
    }
    (1..)
        .map(|n| {
            let tail = if n == 1 {
                " (cadangan)".to_string()
            } else {
                format!(" (cadangan {n})")
            };
            let head: String = name.chars().take(LONGEST - tail.len()).collect();
            format!("{}{tail}", head.trim_end())
        })
        .find(|name| !is_taken(name, taken.clone()))
        .unwrap_or_default()
}

fn is_taken<'a>(name: &str, mut taken: impl Iterator<Item = &'a str>) -> bool {
    taken.any(|other| other.to_lowercase() == name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_in_use_gets_a_suffix_and_stays_short() {
        let taken = ["Kerja", "kerja (cadangan)", "Account 2"];
        let pick = |name: &str| imported_name(name, taken.iter().copied());
        assert_eq!(pick("Riset"), "Riset");
        assert_eq!(pick("KERJA"), "KERJA (cadangan 2)");
        assert_eq!(pick("../"), "Akun");
        let long = "x".repeat(40);
        let copy = imported_name(&long, [long.as_str()].into_iter());
        assert!(
            copy.ends_with(" (cadangan)") && copy.chars().count() == 40,
            "{copy}"
        );
        assert_eq!(next_account_name(taken.iter().copied()), "Account 4");
        assert_eq!(
            next_account_name(["a", "Account 3"].into_iter()),
            "Account 4"
        );
    }
}
