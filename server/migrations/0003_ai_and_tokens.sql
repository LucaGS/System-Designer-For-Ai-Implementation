-- One row per request to the Gemini API. Limits what an account can spend and shows what it spent.
create table ai_requests (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    created_at timestamptz not null default now(),
    -- Null while the request runs and if its result never arrived.
    input_tokens bigint,
    output_tokens bigint
);

create index ai_requests_user on ai_requests (user_id, created_at);

-- Personal keys with which a program uses the MCP server in the name of an account.
create table api_tokens (
    id uuid primary key default gen_random_uuid(),
    user_id uuid not null references users (id) on delete cascade,
    name text not null,
    token_hash bytea not null unique,
    -- Set when the key only reaches this one design.
    design_id uuid references designs (id) on delete cascade,
    created_at timestamptz not null default now(),
    last_used_at timestamptz
);

create index api_tokens_user on api_tokens (user_id);
