use uuid::Uuid;

use crate::{
    domain::{
        meetups::{
            CATEGORIES, DISTRICTS, KINDS, MeetupDetail, creation::MeetupCreationInput, date_filter,
        },
        sessions::Authenticated,
    },
    ports::{
        meetups::{
            CreateMeetup, GetMeetup, ListMeetups, MeetupCreationError, MeetupFilters, MeetupPage,
            MeetupReadError, MeetupRepository, MeetupWriter, UpcomingMeetupsQuery,
        },
        time::Clock,
    },
};

pub struct PublicMeetups<R, C> {
    repository: R,
    clock: C,
}

impl<R, C> PublicMeetups<R, C> {
    pub fn new(repository: R, clock: C) -> Self {
        Self { repository, clock }
    }
}

impl<R: MeetupRepository, C: Clock> ListMeetups for PublicMeetups<R, C> {
    async fn list_meetups(&self, filters: MeetupFilters) -> Result<MeetupPage, MeetupReadError> {
        for (field, value, allowed) in [
            ("/type", &filters.kind, KINDS),
            ("/category", &filters.category, CATEGORIES),
            ("/district", &filters.district, DISTRICTS),
        ] {
            if value
                .as_deref()
                .is_some_and(|value| !allowed.contains(&value))
            {
                return Err(MeetupReadError::Invalid(field));
            }
        }
        let limit = filters.limit.unwrap_or(50);
        if !(1..=100).contains(&limit) {
            return Err(MeetupReadError::Invalid("/limit"));
        }
        let now = self.clock.now();
        let day = date_filter(now, filters.date.as_deref(), filters.today)
            .map_err(|_| MeetupReadError::Invalid("/date"))?;
        let mut items = self
            .repository
            .find_upcoming(UpcomingMeetupsQuery {
                now,
                kind: filters.kind,
                category: filters.category,
                district: filters.district,
                day,
                after: filters.after,
                fetch_limit: limit + 1,
            })
            .await?;
        let limit = usize::from(limit);
        let next = if items.len() > limit {
            items.truncate(limit);
            Some(items[limit - 1].key)
        } else {
            None
        };
        Ok(MeetupPage { items, next })
    }
}

impl<R: MeetupRepository, C: Clock> GetMeetup for PublicMeetups<R, C> {
    async fn get_meetup(&self, id: Uuid) -> Result<Option<MeetupDetail>, MeetupReadError> {
        self.repository.find_detail(id).await
    }
}

pub struct CreateMeetups<W> {
    writer: W,
}

impl<W> CreateMeetups<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }
}

impl<W: MeetupWriter> CreateMeetup for CreateMeetups<W> {
    async fn create_meetup(
        &self,
        actor: Authenticated,
        input: MeetupCreationInput,
    ) -> Result<MeetupDetail, MeetupCreationError> {
        self.writer.insert_meetup(actor, input.try_into()?).await
    }
}

#[cfg(test)]
mod tests;
