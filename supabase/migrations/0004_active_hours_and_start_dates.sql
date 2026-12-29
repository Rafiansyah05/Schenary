alter table work_hours
  drop constraint work_no_overlap,
  drop constraint work_hours_check,
  add constraint work_hours_check check (end_time <> start_time),
  add constraint work_no_overlap exclude using gist (
    user_id with =,
    weekday with =,
    int4range(
      extract(epoch from start_time)::int,
      extract(epoch from end_time)::int + case when end_time < start_time then 86400 else 0 end
    ) with &&
  );

alter table busy_times
  drop constraint busy_times_check,
  add constraint busy_times_check check (end_time <> start_time);

alter table tasks add column starts_on date;
update tasks set starts_on = routine_day where routine_id is not null;
