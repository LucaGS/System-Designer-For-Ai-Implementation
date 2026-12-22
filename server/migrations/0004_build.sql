-- The state of a design that someone released for Claude Code. Later changes do not reach it.
create table releases (
    design_id uuid primary key references designs (id) on delete cascade,
    version bigint not null,
    -- Files that hold for all tasks: [{path, content}]
    files jsonb not null,
    -- In the order of the implementation, see ReleasedTask in web/src/lib/export.ts.
    tasks jsonb not null,
    released_by uuid not null references users (id) on delete cascade,
    released_at timestamptz not null default now()
);

-- How far the implementation of a task is. Kept apart from the design, so that undo in the editor
-- does not turn it back. Tasks without a row are open.
create table task_progress (
    design_id uuid not null references designs (id) on delete cascade,
    task_id text not null,
    status text not null check (status in ('open', 'working', 'reported', 'accepted')),
    -- Of the task as Claude Code last got it.
    fingerprint text not null,
    summary text,
    commit_hash text,
    -- {"AC-1.1": "how it was proven"}
    evidence jsonb not null default '{}',
    updated_at timestamptz not null default now(),
    primary key (design_id, task_id)
);

create table task_questions (
    id uuid primary key default gen_random_uuid(),
    design_id uuid not null references designs (id) on delete cascade,
    task_id text not null,
    question text not null,
    answer text,
    created_at timestamptz not null default now()
);

create index task_questions_design on task_questions (design_id, created_at);

-- Keys for building only reach the tasks of one design and cannot change the design itself.
alter table api_tokens
    add column purpose text not null default 'design' check (purpose in ('design', 'build')),
    add check (purpose = 'design' or design_id is not null);
