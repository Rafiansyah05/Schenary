create table routines (
  id           uuid primary key default gen_random_uuid(),
  user_id      uuid not null references auth.users(id) on delete cascade,
  title        text not null check (length(title) between 1 and 200),
  weekdays     smallint[] not null
    check (cardinality(weekdays) between 1 and 7 and weekdays <@ array[1,2,3,4,5,6,7]::smallint[]),
  start_time   time not null,
  duration_min int not null default 60 check (duration_min between 1 and 720),
  priority     smallint not null default 2 check (priority between 1 and 3),
  filled_until date,
  created_at   timestamptz not null default now(),
  updated_at   timestamptz not null default now()
);
create index routines_user_idx on routines (user_id);

alter table tasks
  add column routine_id  uuid references routines(id) on delete set null,
  add column routine_day date;
create unique index tasks_routine_day_idx on tasks (routine_id, routine_day) where routine_id is not null;

create trigger routines_touch before update on routines
  for each row execute function touch_updated_at();

alter table routines enable row level security;
create policy owner_all on routines for all to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);
