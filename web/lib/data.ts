import { api, messageOf } from "./api";
import { closeNotices } from "./device";
import { notify } from "./notice";
import { type Resource, createResource, refreshVisible } from "./resource";
import { addDays, dayOf } from "./time";
import type { Answer, Block, BlockAction, Choice, RoutineInput, SettingsInput, Task, TaskPatch, TaskStatus } from "./types";

export const lists = {
  active: createResource(() => api.tasks("active"), "tasks"),
  done: createResource(() => api.tasks("done")),
};
export const routinesData = createResource(api.routines, "routines");
export const todayData = createResource(api.today, "today");
export const settingsData = createResource(api.settings, "settings.3");
export const usageData = createResource(api.usage, "usage");

export type TaskList = keyof typeof lists;

const weeks = new Map<string, Resource<Block[]>>();

export function weekData(monday: string) {
  const known = weeks.get(monday);
  if (known) return known;
  const created = createResource(() => api.schedule(monday, addDays(monday, 6)));
  weeks.set(monday, created);
  return created;
}

export function blocksOn(blocks: Block[], day: string) {
  return blocks.filter((block) => dayOf(block.starts_at) === day);
}

async function settle(action: Promise<Answer>) {
  const answer = await action;
  notify(answer.reply);
  await refreshVisible();
}

async function attempt(action: Promise<unknown>) {
  try {
    await action;
  } catch (error) {
    notify(messageOf(error), true);
    await refreshVisible();
  }
}

function hide(id: string) {
  for (const list of Object.values(lists)) {
    const { data } = list.get();
    if (data) list.replace(data.filter((task) => task.id !== id));
  }
}

export async function findTask(id: string): Promise<Task | undefined> {
  await lists.active.refresh();
  return lists.active.get().data?.find((task) => task.id === id);
}

export function setTaskStatus(id: string, status: TaskStatus) {
  hide(id);
  return attempt(settle(api.updateTask(id, { status })));
}

export function deleteTask(id: string) {
  hide(id);
  return attempt(api.deleteTask(id).then(refreshVisible));
}

export function saveTask(id: string, patch: TaskPatch) {
  return settle(api.updateTask(id, patch));
}

export function repeatTask(id: string, routine: RoutineInput) {
  return settle(api.repeatTask(id, routine));
}

export function keepOne(id: string, patch: TaskPatch) {
  return settle(api.keepOne(id, patch));
}

export function saveRoutine(id: string | undefined, routine: RoutineInput) {
  return settle(id ? api.updateRoutine(id, routine) : api.createRoutine(routine));
}

export function deleteRoutine(id: string) {
  return api.deleteRoutine(id).then(refreshVisible);
}

export function arrangeTask(id: string, choice: Choice) {
  return attempt(settle(api.arrangeTask(id, choice)));
}

export function actOnBlock(id: string, action: BlockAction) {
  void closeNotices(id);
  return attempt(settle(api.actOnBlock(id, action)));
}

export function saveSettings(settings: SettingsInput) {
  return settle(api.saveSettings(settings));
}
