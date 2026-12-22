// Measures how smoothly the editor runs with a large design. Needs a running app:
//   APP_URL=http://localhost:8080 APP_PASSWORD=… npm run bench
import { chromium } from 'playwright';

const url = process.env.APP_URL ?? 'http://localhost:8080';
const password = process.env.APP_PASSWORD;
const COUNT = Number(process.env.COUNT ?? 1000);
const COLUMNS = 40;
const KINDS = ['service', 'entity', 'ui', 'datastore', 'external'];

function largeDesign() {
  const elements = Array.from({ length: COUNT }, (_, i) => {
    const kind = KINDS[i % KINDS.length];
    const fields = ['id', 'name', 'createdAt'].map((name, n) => ({ id: `F-${i + 1}.${n + 1}`, name, type: 'string' }));
    return {
      id: `EL-${i + 1}`,
      kind,
      name: `Baustein ${i + 1}`,
      description: '',
      satisfies: [],
      ...(kind === 'entity' && { fields }),
    };
  });
  // Every element is connected to its right and its lower neighbour.
  const relations = elements.flatMap((_, i) =>
    [(i + 1) % COLUMNS ? i + 1 : COUNT, i + COLUMNS]
      .filter((to) => to < COUNT)
      .map((to) => ({ from: `EL-${i + 1}`, to: `EL-${to + 1}`, kind: 'calls' })),
  );
  relations.forEach((relation, i) => (relation.id = `REL-${i + 1}`));
  const nodes = elements.map(({ id }, i) => ({
    element: id,
    x: (i % COLUMNS) * 280,
    y: Math.floor(i / COLUMNS) * 220,
  }));
  return {
    schemaVersion: 2,
    counters: { EL: COUNT, REL: relations.length, VIEW: 1 },
    project: { name: 'Messung', goal: '', audience: '', nonGoals: [], stack: [], language: 'de' },
    requirements: [],
    elements,
    relations,
    decisions: [],
    questions: [],
    tasks: [],
    views: [{ id: 'VIEW-1', name: 'Alles', nodes }],
  };
}

const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
await page.goto(url);
await page.request.post(`${url}/api/login`, { data: { name: 'admin', password } });
const created = await page.request.post(`${url}/api/designs`, { data: { document: largeDesign() } });
const { id } = await created.json();

async function measure(name, action) {
  await page.evaluate(() => {
    window.frames_ = [];
    let last = performance.now();
    const tick = (now) => {
      window.frames_.push(now - last);
      last = now;
      window.running_ = requestAnimationFrame(tick);
    };
    window.running_ = requestAnimationFrame(tick);
  });
  await action();
  const frames = await page.evaluate(() => (cancelAnimationFrame(window.running_), window.frames_.slice(1)));
  frames.sort((a, b) => a - b);
  const average = frames.reduce((sum, frame) => sum + frame, 0) / frames.length;
  const p95 = frames[Math.floor(frames.length * 0.95)];
  const rendered = await page.locator('.svelte-flow__node').count();
  console.log(
    `${name}: ${(1000 / average).toFixed(0)} fps, p95 ${p95.toFixed(0)} ms per frame, ${rendered} elements rendered`,
  );
}

async function drag(from, steps) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  // There and back, so that the diagram looks the same afterwards.
  for (let i = 1; i <= steps; i++) {
    const distance = Math.min(i, steps - i);
    await page.mouse.move(from.x - distance * 4, from.y - distance * 2);
  }
  await page.mouse.up();
}

try {
  const start = performance.now();
  await page.goto(`${url}/#${id}/VIEW-1`);
  await page.reload();
  await page.locator('.svelte-flow__node').first().waitFor({ state: 'visible' });
  console.log(`Open: ${(performance.now() - start).toFixed(0)} ms`);
  await page.waitForTimeout(1000);

  const canvas = await page.locator('.svelte-flow').boundingBox();
  const middle = { x: canvas.x + canvas.width / 2, y: canvas.y + canvas.height / 2 };
  const nodeInView = () =>
    page.locator('.svelte-flow__node').evaluateAll((nodes, middle) => {
      const points = nodes.map((node) => {
        const box = node.getBoundingClientRect();
        return { x: box.x + box.width / 2, y: box.y + box.height / 3 };
      });
      const distance = (point) => Math.hypot(point.x - middle.x, point.y - middle.y);
      return points.reduce((best, point) => (distance(point) < distance(best) ? point : best));
    }, middle);

  await measure('Everything visible, pan', () => drag({ x: canvas.x + 60, y: canvas.y + 60 }, 100));
  await measure('Everything visible, drag element', async () => drag(await nodeInView(), 100));

  await page.mouse.move(middle.x, middle.y);
  for (let i = 0; i < 40; i++) {
    const zoom = await page.locator('.svelte-flow__viewport').evaluate((el) => new DOMMatrix(getComputedStyle(el).transform).a);
    if (zoom >= 0.8) break;
    await page.mouse.wheel(0, -100);
    await page.waitForTimeout(50);
  }
  await page.waitForTimeout(500);
  await measure('Zoomed in, pan', () => drag({ x: canvas.x + canvas.width - 20, y: canvas.y + canvas.height - 60 }, 100));
  await measure('Zoomed in, drag element', async () => drag(await nodeInView(), 100));
  await measure('Zoomed in, type a name', async () => {
    const at = await nodeInView();
    await page.mouse.click(at.x, at.y);
    await page.getByLabel('Name', { exact: true }).pressSequentially('Ein langer neuer Name', { delay: 20 });
  });
} finally {
  await page.request.delete(`${url}/api/designs/${id}`);
  await browser.close();
}
