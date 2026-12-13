//! What a role may do with pages, posts, the content model and globals. The keys are the ones the
//! core used before 2.0, so roles keep their grants; the types defined in the admin add their own
//! while running (`support::content_model::site_permissions`).

use cms_kernel::models::Permission;

pub const PAGES_VIEW: Permission = Permission::Module("pages.view");
pub const PAGES_CREATE: Permission = Permission::Module("pages.create");
pub const PAGES_EDIT: Permission = Permission::Module("pages.edit");
pub const PAGES_PUBLISH: Permission = Permission::Module("pages.publish");
pub const PAGES_DELETE: Permission = Permission::Module("pages.delete");
pub const POSTS_VIEW: Permission = Permission::Module("posts.view");
pub const POSTS_CREATE: Permission = Permission::Module("posts.create");
pub const POSTS_EDIT: Permission = Permission::Module("posts.edit");
pub const POSTS_PUBLISH: Permission = Permission::Module("posts.publish");
pub const POSTS_DELETE: Permission = Permission::Module("posts.delete");
/// Defining content types in the admin (Admin → Content model).
pub const CONTENT_MODEL_MANAGE: Permission = Permission::Module("content_model.manage");
/// Editing the values of the site's globals (Admin → Globals).
pub const GLOBALS_EDIT: Permission = Permission::Module("globals.edit");

pub(crate) const DECLARED: &[(Permission, &str)] = &[
    (PAGES_VIEW, "View all pages, including drafts"),
    (PAGES_CREATE, "Create pages"),
    (PAGES_EDIT, "Edit pages"),
    (PAGES_PUBLISH, "Publish and unpublish pages"),
    (PAGES_DELETE, "Delete and restore pages"),
    (POSTS_VIEW, "View all posts, including drafts"),
    (POSTS_CREATE, "Create posts"),
    (POSTS_EDIT, "Edit posts"),
    (POSTS_PUBLISH, "Publish and unpublish posts"),
    (POSTS_DELETE, "Delete and restore posts"),
    (CONTENT_MODEL_MANAGE, "Define content types and globals"),
    (GLOBALS_EDIT, "Edit globals"),
];

/// The prefixes of the keys above that aren't `pages`.
pub(crate) const PREFIXES: &[&str] = &["posts", "content_model", "globals"];
