//! The admin's site switcher: which site the admin panel reads and writes (docs/multi-site.md).

use laravel::prelude::*;

use cms_kernel::models::{Site, User};
use cms_kernel::support::sites::ADMIN_SITE;

#[laravel::input]
#[validate(authenticated)]
pub struct ChooseSite {
    site: u64,
    /// The admin section to stay in (`/admin/pages`), when switching from one.
    #[serde(default)]
    #[validate(max_length(200))]
    section: Option<String>,
}

/// Anyone switches to a site they work on (admins work on every site).
pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<ChooseSite>,
) -> laravel::Result<Redirect> {
    let site = Site::find_or_fail(input.site).await?;
    laravel::abort_unless(user.is_staff_on(site.id).await?, 403)?;

    session.put(ADMIN_SITE, site.id);

    Ok(Redirect::to(section(input.section.as_deref())))
}

/// A list screen of the admin, such as `/admin/pages` or `/admin/email/templates`, from the path
/// someone switched sites on: what they had open belongs to the other site, so its ID is left off.
fn section(path: Option<&str>) -> String {
    let Some(path) = path.filter(|path| path.starts_with("/admin/")) else {
        return "/admin".to_owned();
    };
    let segments: Vec<&str> = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .split('/')
        .skip(1)
        .take_while(|segment| {
            !segment.is_empty()
                && !segment.bytes().all(|byte| byte.is_ascii_digit())
                && !matches!(*segment, "edit" | "create")
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
        .collect();
    format!("/{}", segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::section;

    #[test]
    fn switching_sites_keeps_the_section_but_not_the_item() {
        assert_eq!(section(Some("/admin/pages/12/edit")), "/admin/pages");
        assert_eq!(
            section(Some("/admin/email/templates/3?locale=ja")),
            "/admin/email/templates"
        );
        assert_eq!(section(Some("/admin/settings/email")), "/admin/settings/email");
        assert_eq!(section(Some("/admin/users/create")), "/admin/users");
        assert_eq!(section(Some("//evil.example/admin")), "/admin");
        assert_eq!(section(Some("/admin/../x")), "/admin");
        assert_eq!(section(Some("https://evil.example/admin/pages")), "/admin");
        assert_eq!(section(None), "/admin");
    }
}
