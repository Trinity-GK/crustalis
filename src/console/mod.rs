mod create_admin;
mod inspire;
mod maintenance;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("cms:prune").daily_at("03:00");
    schedule.command("backup:run").daily_at("03:30");
    schedule.command("queue:flush --hours=720").weekly();
}
