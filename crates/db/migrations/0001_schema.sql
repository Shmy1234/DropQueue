create table drops (
    id text primary key,
    name text not null check (char_length(name) between 1 and 80),
    units integer not null check (units between 1 and 10000),
    unit_price_minor bigint not null check (unit_price_minor between 0 and 10000000),
    currency text not null check (currency ~ '^[A-Z]{3}$'),
    opens_at timestamptz not null,
    lottery_window_seconds integer not null check (lottery_window_seconds between 0 and 3600),
    hold_ttl_seconds integer not null check (hold_ttl_seconds between 30 and 1800),
    admission_ttl_seconds integer not null check (admission_ttl_seconds between 30 and 3600),
    max_units_per_customer integer not null check (max_units_per_customer between 1 and 10),
    admission_batch integer not null check (admission_batch between 1 and 10000),
    seed text not null check (seed ~ '^[0-9a-f]{64}$'),
    seed_commitment text not null,
    admission_frontier integer not null check (admission_frontier >= 0),
    lottery_finalized boolean not null default false,
    created_at timestamptz not null,
    constraint drops_commitment_matches_seed
        check (seed_commitment = encode(sha256(decode(seed, 'hex')), 'hex'))
);

create table entries (
    id text primary key,
    drop_id text not null references drops (id),
    customer_ref text not null check (customer_ref ~ '^[A-Za-z0-9._-]{1,64}$'),
    arrival text not null check (arrival in ('lottery', 'fifo')),
    join_seq bigint generated always as identity,
    ticket text check (ticket ~ '^[0-9a-f]{64}$'),
    position integer check (position >= 1),
    admitted_at timestamptz,
    status text not null
        check (status in ('waiting', 'admitted', 'holding', 'purchased', 'ended', 'sold_out')),
    created_at timestamptz not null,
    constraint entries_customer_unique unique (drop_id, customer_ref),
    constraint entries_position_unique unique (drop_id, position),
    constraint entries_admitted_at_matches_status
        check ((status in ('waiting', 'sold_out')) = (admitted_at is null))
);

create table holds (
    id text primary key,
    drop_id text not null references drops (id),
    entry_id text not null references entries (id),
    quantity integer not null check (quantity between 1 and 10),
    amount_minor bigint not null check (amount_minor >= 0),
    currency text not null check (currency ~ '^[A-Z]{3}$'),
    state text not null check (state in ('held', 'confirmed', 'expired', 'released', 'failed')),
    expires_at timestamptz not null,
    payment text not null default 'none'
        check (payment in ('none', 'paid', 'late_refund_due', 'failed')),
    created_at timestamptz not null,
    constraint holds_one_per_entry unique (entry_id),
    constraint holds_paid_only_when_confirmed check (payment <> 'paid' or state = 'confirmed')
);

create table confirmations (
    hold_id text primary key references holds (id),
    event_id text not null unique,
    confirmed_at timestamptz not null
);

create table units (
    id text primary key,
    drop_id text not null references drops (id),
    state text not null check (state in ('available', 'held', 'confirmed')),
    hold_id text references holds (id),
    confirmation_hold_id text references confirmations (hold_id),
    constraint units_available_iff_no_hold check ((state = 'available') = (hold_id is null)),
    constraint units_confirmed_has_confirmation check (
        (state = 'confirmed') = (confirmation_hold_id is not null)
        and (confirmation_hold_id is null or confirmation_hold_id = hold_id)
    )
);

create index units_available_by_drop on units (drop_id, id) where state = 'available';
create index units_by_hold on units (hold_id) where hold_id is not null;

create table webhook_events (
    event_id text primary key,
    hold_id text,
    type text not null check (type in ('payment.succeeded', 'payment.failed')),
    outcome text not null,
    response text not null,
    received_at timestamptz not null
);

create table idempotency (
    scope text not null,
    operation text not null,
    key text not null,
    request_hash text not null,
    status integer,
    body text,
    created_at timestamptz not null,
    primary key (scope, operation, key),
    constraint idempotency_response_complete check ((status is null) = (body is null))
);

create table rate_limits (
    scope text not null,
    minute timestamptz not null,
    count integer not null check (count > 0),
    primary key (scope, minute)
);

create view audit_units as
select u.drop_id, u.id as unit_id, u.state, u.hold_id
from units u
join drops d on d.id = u.drop_id;

create view audit_holds as
select h.drop_id, h.id as hold_id, h.entry_id, h.state, h.quantity,
       (select count(*) from confirmations c where c.hold_id = h.id)::int as confirmations
from holds h;
