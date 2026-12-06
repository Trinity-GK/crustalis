use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Cms {
    /// Whether visitors may create their own accounts. Admins can always create users.
    #[env("REGISTRATION_ENABLED", default = true)]
    pub registration_enabled: bool,
}
