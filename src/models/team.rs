use laravel::db::{self, col};
use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::User;

#[model(route_key = "slug")]
pub struct Team {
    pub id: u64,
    pub name: String,
    pub slug: String,
    #[default]
    pub is_personal: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub deleted_at: Option<Timestamp>,
}

#[model]
pub struct TeamMember {
    pub id: u64,
    pub team_id: u64,
    pub user_id: u64,
    pub role: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(route_key = "code")]
pub struct TeamInvitation {
    pub id: u64,
    pub code: String,
    pub team_id: u64,
    pub email: String,
    pub role: String,
    pub invited_by: u64,
    pub expires_at: Option<Timestamp>,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum TeamRole {
    Owner,
    Admin,
    Member,
}

impl TeamRole {
    pub fn can_manage(self) -> bool {
        matches!(self, Self::Owner | Self::Admin)
    }
}

#[derive(Debug, db::FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserTeam {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub is_personal: bool,
    pub role: String,
    pub role_label: String,
    pub is_current: bool,
}

impl Team {
    pub async fn for_user(user: &User) -> laravel::Result<Vec<UserTeam>> {
        if user.current_team_id.is_none() {
            Self::ensure_personal(user).await?;
        }
        let user_id = user.id;
        db::query!(
            "SELECT t.id, t.name, t.slug, t.is_personal, m.role,
                    UPPER(SUBSTR(m.role, 1, 1)) || SUBSTR(m.role, 2) AS role_label,
                    CASE WHEN u.current_team_id = t.id THEN TRUE ELSE FALSE END AS is_current
             FROM team_members m JOIN teams t ON t.id = m.team_id JOIN users u ON u.id = m.user_id
             WHERE m.user_id = {user_id} AND t.deleted_at IS NULL ORDER BY LOWER(t.name), t.id"
        )
        .select_as()
        .await
    }

    pub async fn role(&self, user_id: u64) -> laravel::Result<TeamRole> {
        if self.deleted_at.is_some() {
            laravel::abort!(404);
        }
        db::table("team_members")
            .filter(col("team_id").eq(self.id) & col("user_id").eq(user_id))
            .value("role")
            .await?
            .or_abort(403)
    }

    pub async fn locked(&self) -> laravel::Result<Self> {
        db::table("teams")
            .filter(col("id").eq(self.id) & col("deleted_at").is_null())
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)
    }

    pub async fn current_for(user: &User) -> laravel::Result<Self> {
        let user_id = user.id;
        if let Some(team) = db::query!(
            "SELECT t.* FROM teams t JOIN team_members m ON m.team_id = t.id JOIN users u ON u.id = m.user_id
             WHERE u.id = {user_id} AND u.current_team_id = t.id AND t.deleted_at IS NULL"
        )
        .select_one_as()
        .await?
        {
            return Ok(team);
        }
        Self::ensure_personal(user).await
    }

    pub async fn ensure_personal(user: &User) -> laravel::Result<Self> {
        db::transaction_with_attempts(3, async |_| {
            let user = Self::lock_user(user.id).await?;
            let user_id = user.id;
            let personal = db::query!(
                "SELECT t.* FROM teams t JOIN team_members m ON m.team_id = t.id
                 WHERE m.user_id = {user_id} AND m.role = 'owner' AND t.is_personal AND t.deleted_at IS NULL"
            )
            .select_one_as::<Team>()
            .await?;
            let team = match personal {
                Some(team) => team,
                None => {
                    let name: String = user.name.chars().take(248).collect();
                    Self::create_owned(user.id, &format!("{name}'s Team"), true).await?
                }
            };
            if user.current_team_id.is_none() {
                Self::set_current(user_id, team.id).await?;
            }
            Ok(team)
        })
        .await
    }

    pub async fn create_and_switch(user: &User, name: &str) -> laravel::Result<Self> {
        db::transaction_with_attempts(3, async |_| {
            let team = Self::create_owned(user.id, name, false).await?;
            Self::set_current(user.id, team.id).await?;
            Ok(team)
        })
        .await
    }

    async fn create_owned(user_id: u64, name: &str, personal: bool) -> laravel::Result<Self> {
        let now = laravel::now().timestamp();
        let team = loop {
            let slug = Self::available_slug(name, None).await?;
            if let Some(team) = db::query!(
                "INSERT INTO teams (name, slug, is_personal, created_at, updated_at) VALUES ({name}, {slug}, {personal}, {now}, {now})
                 ON CONFLICT (slug) DO NOTHING RETURNING *"
            ).insert_returning_as::<Team>().await? { break team; }
        };
        create!(TeamMember {
            team_id: team.id,
            user_id,
            role: "owner"
        })
        .await?;
        Ok(team)
    }

    pub async fn switch_to(&self, user_id: u64) -> laravel::Result<()> {
        db::transaction_with_attempts(3, async |_| {
            let team = self.locked().await?;
            team.role(user_id).await?;
            Self::set_current(user_id, team.id).await
        })
        .await
    }

    async fn set_current(user_id: u64, team_id: u64) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        db::query!("UPDATE users SET current_team_id = {team_id}, updated_at = {now} WHERE id = {user_id}")
            .update()
            .await?;
        Ok(())
    }

    pub async fn rename(&self, user_id: u64, name: &str) -> laravel::Result<Self> {
        db::transaction_with_attempts(3, async |_| {
            let team = self.locked().await?;
            if !team.role(user_id).await?.can_manage() {
                laravel::abort!(403);
            }
            if team.name == name {
                return Ok(team);
            }
            loop {
                let slug = Self::available_slug(name, Some(team.id)).await?;
                // PostgreSQL needs a savepoint before retrying a concurrent slug collision.
                let result = db::transaction(async |_| {
                    let mut team = team.clone();
                    team.update().name(name).slug(&slug).await?;
                    Ok(team)
                })
                .await;
                match result {
                    Err(e) if db::is_unique_violation(&e) => continue,
                    result => return result,
                }
            }
        })
        .await
    }

    async fn available_slug(name: &str, except: Option<u64>) -> laravel::Result<String> {
        let slug = name.ascii().slug();
        let base = if slug.is_empty() { "group" } else { &slug };
        let base: String = base.chars().take(255).collect();
        let prefix = format!("{base}-");
        let mut query = Team::query().filter(Team::slug.eq(&base) | Team::slug.like(format!("{prefix}%")));
        if let Some(id) = except {
            query = query.filter(Team::id.ne(id));
        }
        let existing = query.pluck(Team::slug).await?;
        if existing.is_empty() {
            return Ok(base);
        }
        let suffixes: std::collections::BTreeSet<u64> = existing
            .iter()
            .filter_map(|s| s.strip_prefix(&prefix)?.parse().ok())
            .collect();
        let mut next = suffixes.last().copied().unwrap_or(0).checked_add(1).unwrap_or(1);
        while suffixes.contains(&next) {
            next += 1;
        }
        Ok(format!("{prefix}{next}"))
    }

    pub async fn detach_member(team_id: u64, user_id: u64, prefer_personal: bool) -> laravel::Result<()> {
        Self::lock_user(user_id).await?;
        db::query!("DELETE FROM team_members WHERE team_id = {team_id} AND user_id = {user_id}")
            .delete()
            .await?;
        Self::restore_current_teams(team_id, (!prefer_personal).then_some(user_id)).await
    }

    async fn lock_user(user_id: u64) -> laravel::Result<User> {
        db::table("users")
            .filter(col("id").eq(user_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)
    }

    async fn restore_current_teams(team_id: u64, alphabetical_for: Option<u64>) -> laravel::Result<()> {
        let all_prefer_personal = alphabetical_for.is_none();
        let actor = alphabetical_for.unwrap_or_default();
        let now = laravel::now().timestamp();
        db::query!(
            "UPDATE users SET current_team_id = (
                 SELECT t.id FROM team_members m JOIN teams t ON t.id = m.team_id
                 WHERE m.user_id = users.id AND t.deleted_at IS NULL
                 ORDER BY CASE WHEN ({all_prefer_personal} OR m.user_id <> {actor}) AND t.is_personal AND m.role = 'owner'
                               THEN 0 ELSE 1 END, LOWER(t.name), t.id LIMIT 1
             ), updated_at = {now}
             WHERE current_team_id = {team_id}
               AND NOT EXISTS (SELECT 1 FROM team_members m WHERE m.team_id = {team_id} AND m.user_id = users.id)"
        ).update().await?;
        Ok(())
    }

    pub async fn delete_owned_by(user_id: u64) -> laravel::Result<()> {
        Self::lock_user(user_id).await?;
        let ids = TeamMember::query()
            .filter(TeamMember::user_id.eq(user_id) & TeamMember::role.eq("owner"))
            .order_by(TeamMember::team_id)
            .pluck(TeamMember::team_id)
            .await?;
        for id in ids {
            let team = Team::find_or_fail(id).await?.locked().await?;
            team.remove(user_id).await?;
        }
        Ok(())
    }

    pub(crate) async fn remove(&self, owner_id: u64) -> laravel::Result<()> {
        let team_id = self.id;
        // Deletions of two teams can choose each other as a fallback for a shared member.
        db::table("users")
            .filter(
                col("id").is_in(
                    db::table("team_members")
                        .select(["user_id"])
                        .filter(col("team_id").eq(team_id)),
                ),
            )
            .order_by(col("id"))
            .lock_for_update()
            .pluck::<u64>("id")
            .await?;
        db::query!("DELETE FROM team_members WHERE team_id = {team_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM team_invitations WHERE team_id = {team_id}")
            .delete()
            .await?;
        Self::restore_current_teams(team_id, Some(owner_id)).await?;
        let now = laravel::now().timestamp();
        db::query!("UPDATE teams SET deleted_at = {now}, updated_at = {now} WHERE id = {team_id}")
            .update()
            .await?;
        Ok(())
    }
}
