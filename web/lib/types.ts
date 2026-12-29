export type TaskStatus = "active" | "done" | "cancelled";

export type Task = {
  id: string;
  parent_id: string | null;
  title: string;
  due_at: string | null;
  fixed_start: string | null;
  starts_on?: string | null;
  duration_min: number;
  priority: number;
  status: TaskStatus;
  completed_at: string | null;
  scheduled_at: string | null;
  routine_id: string | null;
};

export type RoutineInput = {
  title: string;
  weekdays: number[];
  month_day: number | null;
  start_time: string;
  duration_min: number;
  priority: number;
};

export type Routine = RoutineInput & { id: string };

export type TaskPatch = Partial<
  Pick<Task, "title" | "due_at" | "fixed_start" | "starts_on" | "duration_min" | "priority" | "status">
>;

export type Choice = "place" | "over_limit" | "shift" | "any_time";

export type Stuck = {
  task: Task;
  message: string;
  needs_hours: boolean;
  choices: Choice[];
};

export type Mode = "text" | "voice";

export type Voice = { rate: number; pitch: number };

export type Answer = {
  reply: string;
  mode: Mode;
  asking: boolean;
  tasks: Task[];
  created: string[];
  created_routines: string[];
  stuck: Stuck[];
};

export type VoiceAnswer = Answer & { heard: string | null };

export type Block = {
  id: string;
  task_id: string;
  title: string;
  starts_at: string;
  ends_at: string;
  status: "planned" | "in_progress" | "done";
  snooze_count: number;
  late: boolean;
};

export type Reminder = { title: string; body: string };

export type BlockAction = "start" | "done" | "snooze";

export type Today = {
  current: Block | null;
  next: Block[];
  stuck: Stuck[];
};

export type WorkWindow = { weekday: number; start_time: string; end_time: string };

export type BusyWindow = WorkWindow & { label: string };

export type Quiet = { enabled: boolean; start: string; end: string };

export type SettingsInput = {
  max_daily_min: number;
  work_hours: WorkWindow[];
  busy_times: BusyWindow[];
  quiet: Quiet;
  voice: Voice;
};

export type Usage = {
  requests: number;
  tokens: number;
  cost_usd: number;
  balance_usd: number | null;
  low: boolean;
};

export type Settings = SettingsInput & { onboarded: boolean };
