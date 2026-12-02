mod inspire;

use crate::config::AuthFeatures;
use crate::http::handlers::teams::invitations;
use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(invitations::prune_expired)
        .daily()
        .when(async || laravel::config().section::<AuthFeatures>().teams);
}
