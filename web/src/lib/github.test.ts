import { expect, test } from 'vitest';
import { buildWorkflow, repositoryOf, testOrder } from './github';

test('the address of a repository is found on each of its pages', () => {
  for (const page of ['', '.git', '/', '/actions/runs/7', '/tree/main']) {
    expect(repositoryOf(`https://github.com/luca/my.links${page}`)).toBe('https://github.com/luca/my.links');
  }
  expect(repositoryOf('https://example.com/luca/links')).toBeUndefined();
  expect(repositoryOf(undefined)).toBeUndefined();
});

test('GitHub fills in the secrets and not the app', () => {
  const workflow = buildWorkflow('https://app.example');
  expect(workflow).toContain('KEY: ${{ secrets.SYSTEM_DESIGNER_BUILD_KEY }}');
  expect(workflow).toContain('"https://app.example/mcp/build"');
  // Claude Code must not get the key with which tests report, or it could forge their results.
  expect(workflow).not.toContain('SYSTEM_DESIGNER_KEY');
  expect(testOrder('https://app.example')).toContain('KEY: ${{ secrets.SYSTEM_DESIGNER_KEY }}');
});
