use laravel::db::AnyTransaction;

/// The email provider chosen under Admin → Settings → Email, for the whole installation: one row,
/// or none while email goes out as `.env` says (`MAIL_MAILER`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mail_settings", |table| {
            table.id();
            // `resend`, `postmark`, `mailgun`, `sendgrid`, `brevo` or `smtp`.
            table.string("provider").length(20);
            table.string("from_address").length(255).default("");
            table.string("from_name").length(100).default("");
            // Mailgun's sending domain and region (`us` or `eu`).
            table.string("domain").length(255).default("");
            table.string("region").length(10).default("");
            // An SMTP server: host, port, `tls` (from the start) or `starttls`, and user name.
            table.string("host").length(255).default("");
            table.integer("port").default(0);
            table.string("encryption").length(10).default("");
            table.string("username").length(255).default("");
            // The API key or SMTP password, encrypted with the app key.
            table.text("secret").nullable();
            table.timestamps();
        })
        .await
}
