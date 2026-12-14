//! `doctor`: checks an installation's services and says what to fix.

use laravel::testing::prelude::*;

fn reverb_that_is_not_running() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "cms"),
            ("REVERB_APP_KEY", "key"),
            ("REVERB_APP_SECRET", "secret"),
            // A port nothing listens on.
            ("REVERB_PUBLIC_URL", "ws://127.0.0.1:9"),
        ])
        .create()
}

#[laravel::test]
async fn doctor_checks_each_service(app: Application) {
    app.command("doctor")
        .await
        .assert_output_contains("✓ Database: connected")
        .assert_output_contains("✓ Cache: memory store reads and writes")
        .assert_output_contains("✓ Media storage: the public disk is writable")
        .assert_output_contains("✓ WebSockets: off");
}

#[laravel::test(app = reverb_that_is_not_running)]
async fn doctor_fails_when_a_service_is_down(app: Application) {
    app.command("doctor")
        .await
        .assert_output_contains("✗ WebSockets: nothing answers at ws://127.0.0.1:9")
        .assert_exit_code(1);
}
