alter table users
    -- Null until the person has chosen a password.
    add column password_hash text,
    add column is_admin boolean not null default false,
    add column disabled boolean not null default false;

create unique index users_name_lower on users (lower(name));

-- The user behind the former shared password becomes the first administrator and keeps all designs.
update users set name = 'admin', is_admin = true where name = 'owner';

-- One-time links with which someone chooses their password, for new accounts and forgotten passwords.
create table password_links (
    user_id uuid primary key references users (id) on delete cascade,
    token_hash bytea not null unique,
    expires_at timestamptz not null
);

create table shares (
    design_id uuid not null references designs (id) on delete cascade,
    user_id uuid not null references users (id) on delete cascade,
    role text not null check (role in ('viewer', 'editor', 'manager')),
    primary key (design_id, user_id)
);

create index shares_user on shares (user_id);

-- Everyone who knows the token can read the design. It is kept in plain text to show the link again.
alter table designs add column public_token text unique;
