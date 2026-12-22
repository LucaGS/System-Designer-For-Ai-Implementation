-- The latest test run of the finished software, sent by GitHub Actions.
create table test_reports (
    design_id uuid primary key references designs (id) on delete cascade,
    commit_hash text,
    branch text,
    repository text,
    -- Grows with every run on GitHub, so a slow old run does not replace a newer one.
    run_id bigint not null default 0,
    -- {"AC-1.1": {"passed": ["name of a test"], "failed": [], "skipped": []}}
    results jsonb not null,
    received_at timestamptz not null default now()
);

-- Keys for tests only send reports. Claude Code never sees them, so it cannot report its own work as tested.
alter table api_tokens
    drop constraint api_tokens_purpose_check,
    add constraint api_tokens_purpose_check check (purpose in ('design', 'build', 'test'));
