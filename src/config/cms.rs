use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Cms {
    /// Whether visitors may create their own accounts. Admins can always create users.
    #[env("REGISTRATION_ENABLED", default = true)]
    pub registration_enabled: bool,

    /// Whether editors and admins must confirm 2FA before they can open the admin panel.
    #[env("REQUIRE_STAFF_2FA", default = true)]
    pub require_staff_two_factor: bool,
}
