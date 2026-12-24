# Migrasi Database — Schenary (Supabase Postgres)

## Cara pakai
1. Supabase → Authentication: buat satu akun (email + password), lalu **matikan pendaftaran baru**.
2. Jalankan SQL di bawah lewat SQL Editor, atau simpan sebagai `supabase/migrations/0001_init.sql` lalu `supabase db push`.
3. Salin UUID akunmu ke env backend `OWNER_USER_ID`.

## 0001_init.sql

```sql
create extension if not exists pg_trgm;
create extension if not exists btree_gist;

create type task_status  as enum ('active','done','cancelled');
create type block_status as enum ('planned','in_progress','done','missed','moved','cancelled');
create type msg_role     as enum ('user','assistant');
create type msg_mode     as enum ('text','voice');

create table settings (
  user_id          uuid primary key references auth.users(id) on delete cascade,
  timezone         text not null default 'Asia/Jakarta',
  max_daily_min    int not null default 300 check (max_daily_min between 30 and 960),
  onboarded_at     timestamptz,
  quiet_enabled    boolean not null default true,
  quiet_start      time not null default '23:00',
  quiet_end        time not null default '06:00',
  default_duration int  not null default 60 check (default_duration > 0),
  buffer_min       int  not null default 10 check (buffer_min >= 0),
  voice_name       text not null default 'id-ID-GadisNeural',
  voice_rate       smallint not null default 40 check (voice_rate between -50 and 100), -- persen
  voice_pitch      smallint not null default 50 check (voice_pitch between -50 and 50), -- persen
  updated_at       timestamptz not null default now()
);

-- hari dan jam kerja (boleh beberapa rentang per hari)
create table work_hours (
  id         uuid primary key default gen_random_uuid(),
  user_id    uuid not null references auth.users(id) on delete cascade,
  weekday    smallint not null check (weekday between 1 and 7), -- 1 = Senin
  start_time time not null,
  end_time   time not null,
  check (end_time > start_time),
  constraint work_no_overlap exclude using gist (
    user_id with =,
    weekday with =,
    int4range(extract(epoch from start_time)::int, extract(epoch from end_time)::int) with &&
  )
);

-- jam sibuk rutin (kuliah, rapat)
create table busy_times (
  id         uuid primary key default gen_random_uuid(),
  user_id    uuid not null references auth.users(id) on delete cascade,
  label      text not null,
  weekday    smallint not null check (weekday between 1 and 7), -- 1 = Senin
  start_time time not null,
  end_time   time not null,
  check (end_time > start_time)
);

create table tasks (
  id           uuid primary key default gen_random_uuid(),
  user_id      uuid not null references auth.users(id) on delete cascade,
  parent_id    uuid references tasks(id) on delete cascade,
  title        text not null check (length(title) between 1 and 200),
  notes        text,
  due_at       timestamptz,
  duration_min int not null default 60 check (duration_min > 0),
  priority     smallint not null default 2 check (priority between 1 and 3), -- 1 tertinggi
  status       task_status not null default 'active',
  miss_count   int not null default 0,
  completed_at timestamptz,
  created_at   timestamptz not null default now(),
  updated_at   timestamptz not null default now()
);
create index tasks_active_idx on tasks (user_id, due_at) where status = 'active';
create index tasks_title_trgm on tasks using gin (title gin_trgm_ops);

create table schedule_blocks (
  id           uuid primary key default gen_random_uuid(),
  user_id      uuid not null references auth.users(id) on delete cascade,
  task_id      uuid not null references tasks(id) on delete cascade,
  starts_at    timestamptz not null,
  ends_at      timestamptz not null,
  status       block_status not null default 'planned',
  snooze_count smallint not null default 0 check (snooze_count between 0 and 2),
  created_at   timestamptz not null default now(),
  check (ends_at > starts_at),
  -- dua blok aktif tidak boleh bentrok
  constraint no_overlap exclude using gist (
    user_id with =,
    tstzrange(starts_at, ends_at) with &&
  ) where (status in ('planned','in_progress'))
);
create index blocks_time_idx on schedule_blocks (user_id, starts_at);

create table messages (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null references auth.users(id) on delete cascade,
  role        msg_role not null,
  mode        msg_mode not null,
  content     text not null,
  created_at  timestamptz not null default now()
);
create index messages_recent_idx on messages (user_id, created_at desc);

-- pertanyaan yang menunggu jawaban
create table clarifications (
  id         uuid primary key default gen_random_uuid(),
  user_id    uuid not null references auth.users(id) on delete cascade,
  question   text not null,
  draft      jsonb not null,
  round      smallint not null default 1 check (round between 1 and 2),
  resolved   boolean not null default false,
  created_at timestamptz not null default now()
);

create table notifications (
  id         uuid primary key default gen_random_uuid(),
  user_id    uuid not null references auth.users(id) on delete cascade,
  block_id   uuid not null references schedule_blocks(id) on delete cascade,
  send_at    timestamptz not null,
  level      smallint not null check (level between 0 and 3),
  sent_at    timestamptz,
  cancelled  boolean not null default false,
  unique (block_id, send_at)
);
create index notifications_due_idx on notifications (send_at)
  where sent_at is null and not cancelled;

create table push_subscriptions (
  id         uuid primary key default gen_random_uuid(),
  user_id    uuid not null references auth.users(id) on delete cascade,
  endpoint   text not null unique,
  p256dh     text not null,
  auth       text not null,
  created_at timestamptz not null default now()
);

create table ai_usage (
  id            bigint generated always as identity primary key,
  user_id       uuid not null references auth.users(id) on delete cascade,
  model         text not null,
  cache_hit     int not null default 0,
  cache_miss    int not null default 0,
  output_tokens int not null default 0,
  cost_usd      numeric(12,8) not null default 0,
  created_at    timestamptz not null default now()
);

create function touch_updated_at() returns trigger
language plpgsql set search_path = '' as $$
begin
  new.updated_at = now();
  return new;
end $$;
create trigger tasks_touch    before update on tasks
  for each row execute function touch_updated_at();
create trigger settings_touch before update on settings
  for each row execute function touch_updated_at();

-- batalkan notifikasi begitu blok tidak lagi menunggu
create function cancel_block_notifications() returns trigger
language plpgsql set search_path = '' as $$
begin
  if new.status <> 'planned' then
    update public.notifications set cancelled = true
    where block_id = new.id and sent_at is null;
  end if;
  return new;
end $$;
create trigger blocks_cancel_notif after update of status on schedule_blocks
  for each row execute function cancel_block_notifications();

-- RLS: tiap pengguna hanya melihat datanya sendiri
do $$
declare t text;
begin
  foreach t in array array['settings','work_hours','busy_times','tasks','schedule_blocks',
    'messages','clarifications','notifications','push_subscriptions','ai_usage']
  loop
    execute format('alter table %I enable row level security', t);
    execute format(
      'create policy owner_all on %I for all to authenticated
         using ((select auth.uid()) = user_id)
         with check ((select auth.uid()) = user_id)', t);
  end loop;
end $$;
```

## Catatan untuk backend Rust
- Koneksi langsung Postgres (sqlx) dengan peran pemilik **melewati RLS**. Jadi setiap query wajib memfilter `user_id`.
- Frontend hanya memakai Supabase untuk login; data diambil lewat API Rust.
- Worker notifikasi mengambil antrean dengan aman:

```sql
select id, block_id, level from notifications
where sent_at is null and not cancelled and send_at <= now()
order by send_at
for update skip locked
limit 20;
```

- VN tidak disimpan, jadi tidak perlu Supabase Storage.
- `pgvector` tidak dipakai di v1: untuk satu pengguna, `pg_trgm` ditambah daftar tugas aktif di prompt sudah cukup untuk mendeteksi duplikat.

## Rollback (menghapus semua data Schenary)

```sql
drop table if exists ai_usage, push_subscriptions, notifications, clarifications,
  messages, schedule_blocks, tasks, busy_times, work_hours, settings cascade;
drop function if exists touch_updated_at(), cancel_block_notifications();
drop type if exists task_status, block_status, msg_role, msg_mode;
```
