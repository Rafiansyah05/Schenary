alter table routines
  add column month_day smallint check (month_day between 1 and 31),
  drop constraint routines_weekdays_check,
  add constraint routines_weekdays_check check (
    weekdays <@ array[1,2,3,4,5,6,7]::smallint[]
    and case when month_day is null then cardinality(weekdays) between 1 and 7
             else cardinality(weekdays) = 0 end
  );

alter table settings
  alter column voice_name set default 'id-ID-Gadis:DragonHDLatestNeural',
  alter column voice_rate set default -10,
  alter column voice_pitch set default 0;

update settings
set voice_name = 'id-ID-Gadis:DragonHDLatestNeural', voice_rate = -10, voice_pitch = 0
where voice_name = 'id-ID-GadisNeural' and voice_rate = 40 and voice_pitch = 50;
