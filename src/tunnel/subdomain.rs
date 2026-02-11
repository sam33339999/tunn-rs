use std::collections::HashSet;

use once_cell::sync::Lazy;
use rand::{Rng, RngCore};
use regex::Regex;

use crate::AppError;

const ADJECTIVES: [&str; 32] = [
    "agile", "brave", "calm", "clever", "cool", "crisp", "curious", "daring", "eager", "fast",
    "fresh", "gentle", "happy", "keen", "lively", "lucky", "mellow", "mighty", "nimble", "prime",
    "quick", "rapid", "sharp", "silent", "smart", "solid", "swift", "tiny", "urban", "vivid",
    "wise", "zesty",
];

const NOUNS: [&str; 32] = [
    "anchor", "beacon", "bridge", "cloud", "comet", "delta", "echo", "falcon", "field", "flame",
    "forest", "galaxy", "harbor", "island", "jungle", "kernel", "lagoon", "matrix", "meadow",
    "nebula", "oasis", "orbit", "phoenix", "planet", "ranger", "river", "signal", "spark",
    "summit", "tiger", "vector", "voyage",
];

static SUBDOMAIN_PATTERN: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^[a-z0-9]([a-z0-9-]*[a-z0-9])?$").expect("subdomain regex must compile")
});

static RESERVED_SUBDOMAINS: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    [
        "api",
        "www",
        "admin",
        "dashboard",
        "status",
        "health",
        "metrics",
        "stats",
    ]
    .into_iter()
    .collect()
});

pub fn validate_subdomain(subdomain: &str) -> Result<(), AppError> {
    if !(3..=63).contains(&subdomain.len()) {
        return Err(AppError::InvalidSubdomain(
            "subdomain length must be between 3 and 63".into(),
        ));
    }

    if !SUBDOMAIN_PATTERN.is_match(subdomain) {
        return Err(AppError::InvalidSubdomain(
            "subdomain must match ^[a-z0-9]([a-z0-9-]*[a-z0-9])?$".into(),
        ));
    }

    if is_reserved_subdomain(subdomain) {
        return Err(AppError::SubdomainReserved(subdomain.to_string()));
    }

    Ok(())
}

pub fn generate_random_subdomain() -> String {
    let mut rng = rand::thread_rng();
    let adjective = ADJECTIVES[rng.gen_range(0..ADJECTIVES.len())];
    let noun = NOUNS[rng.gen_range(0..NOUNS.len())];
    let suffix = format!("{:08x}", rng.next_u32());
    format!("{adjective}-{noun}-{suffix}")
}

pub fn is_reserved_subdomain(subdomain: &str) -> bool {
    RESERVED_SUBDOMAINS.contains(subdomain)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{generate_random_subdomain, validate_subdomain};

    #[test]
    fn test_valid_subdomains() {
        for subdomain in ["api-demo", "my-app-123", "abc"] {
            assert!(validate_subdomain(subdomain).is_ok());
        }
    }

    #[test]
    fn test_invalid_format_dash_start() {
        assert!(validate_subdomain("-start").is_err());
    }

    #[test]
    fn test_invalid_format_dash_end() {
        assert!(validate_subdomain("end-").is_err());
    }

    #[test]
    fn test_invalid_format_uppercase() {
        assert!(validate_subdomain("UPPER").is_err());
    }

    #[test]
    fn test_invalid_format_special_char() {
        assert!(validate_subdomain("special!char").is_err());
    }

    #[test]
    fn test_invalid_too_short() {
        assert!(validate_subdomain("ab").is_err());
    }

    #[test]
    fn test_invalid_too_long() {
        assert!(validate_subdomain(&"a".repeat(64)).is_err());
    }

    #[test]
    fn test_reserved_subdomain_rejected() {
        for subdomain in ["api", "www", "admin"] {
            assert!(validate_subdomain(subdomain).is_err());
        }
    }

    #[test]
    fn test_random_format() {
        let subdomain = generate_random_subdomain();
        let parts: Vec<&str> = subdomain.split('-').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[2].len(), 8);
        assert!(parts[2].chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[test]
    fn test_random_uniqueness() {
        let samples: HashSet<String> = (0..1000).map(|_| generate_random_subdomain()).collect();
        assert_eq!(samples.len(), 1000);
    }

    #[test]
    fn test_random_passes_validation() {
        for _ in 0..100 {
            assert!(validate_subdomain(&generate_random_subdomain()).is_ok());
        }
    }
}
