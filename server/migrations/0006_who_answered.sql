-- Answers and names of failed tests reach Claude Code as part of a task. It only gets those of the
-- person who released the design, so others with access cannot put instructions on their computer.
alter table task_questions add column answered_by uuid references users (id) on delete set null;
alter table test_reports add column sent_by uuid references users (id) on delete set null;

update task_questions set answered_by = released_by
from releases where releases.design_id = task_questions.design_id and answer is not null;
update test_reports set sent_by = released_by
from releases where releases.design_id = test_reports.design_id;
