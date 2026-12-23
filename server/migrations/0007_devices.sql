-- Browsers in which someone has signed in before. Wrong passwords from elsewhere cannot lock them out.
create table devices (
    token_hash bytea primary key,
    user_id uuid not null references users (id) on delete cascade,
    expires_at timestamptz not null
);
