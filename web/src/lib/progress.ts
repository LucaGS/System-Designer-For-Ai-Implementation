import type { BuildTask, Criterion } from './api';
import { indexOf, type Design } from './model';

export interface Mark {
  state: 'working' | 'built' | 'proven' | 'failed';
  text: string;
  /** The failed tests. */
  detail?: string;
}

export const isDone = ({ status }: BuildTask) => status === 'reported' || status === 'accepted';

/** Whether Claude Code would get a task now. The same as `next_task` in server/src/build.rs. */
export const hasNext = (tasks: BuildTask[]) =>
  tasks.some(
    ({ status, waitsFor, questions }) =>
      (status === 'working' || (status === 'open' && waitsFor.length === 0)) &&
      questions.every(({ answer }) => answer !== null),
  );

export type Proof = 'failed' | 'passed' | 'skipped' | 'missing';

/** A skipped test proves nothing, and one failed test outweighs all that pass. */
export function proofOf({ tests }: Criterion): Proof {
  if (!tests) return 'missing';
  if (tests.failed.length > 0) return 'failed';
  if (tests.passed.length > 0) return 'passed';
  return 'skipped';
}

/** What the diagram shows on each element about the software that Claude Code builds. */
export function marksOf(design: Design, tasks: BuildTask[]): Map<string, Mark> {
  const { elements } = indexOf(design);
  const requirementOf = new Map(
    design.requirements.flatMap(({ id, criteria }) => criteria.map((criterion) => [criterion.id, id] as const)),
  );
  const states = new Map(tasks.map((task) => [task.id, task]));
  const failed = new Map<string, Criterion[]>();
  const building = new Map<string, BuildTask[]>();

  for (const { id, builds } of design.tasks) {
    const task = states.get(id);
    const parts = builds.filter((part) => elements.has(part));
    for (const part of parts) building.set(part, [...(building.get(part) ?? []), ...(task ? [task] : [])]);
    for (const criterion of task?.criteria ?? []) {
      if (proofOf(criterion) !== 'failed') continue;
      const requirement = requirementOf.get(criterion.id);
      const closest = parts.filter((part) => requirement && elements.get(part)!.satisfies.includes(requirement));
      const hit = new Set<string>();
      for (const part of closest.length > 0 ? closest : parts) {
        // What contains a broken part shows it too, or nobody would see it from above.
        for (let next: string | undefined = part; next && !hit.has(next); next = elements.get(next)?.parent) hit.add(next);
      }
      for (const part of hit) failed.set(part, [...(failed.get(part) ?? []), criterion]);
    }
  }

  const marks = new Map<string, Mark>();
  for (const [id, parts] of building) {
    if (parts.length === 0) continue;
    const criteria = parts.flatMap((task) => task.criteria);
    if (parts.some(({ status }) => status === 'working')) marks.set(id, { state: 'working', text: 'In Arbeit' });
    else if (!parts.every(isDone)) continue;
    else if (criteria.length > 0 && criteria.every((criterion) => proofOf(criterion) === 'passed'))
      marks.set(id, { state: 'proven', text: 'Tests grün' });
    else marks.set(id, { state: 'built', text: 'Umgesetzt' });
  }
  for (const [id, criteria] of failed) {
    const unique = [...new Map(criteria.map((criterion) => [criterion.id, criterion])).values()];
    marks.set(id, {
      state: 'failed',
      text: `${unique.map((criterion) => criterion.id).join(', ')} fehlgeschlagen`,
      detail: unique.map((criterion) => `${criterion.id} ${criterion.text}`).join('\n'),
    });
  }
  return marks;
}
