create function enforce_units_within_hold_quantity() returns trigger as $$
declare
    allowed integer;
    linked integer;
begin
    select quantity into allowed from holds where id = new.hold_id for update;
    select count(*) into linked from units where hold_id = new.hold_id and id <> new.id;
    if linked + 1 > allowed then
        raise exception 'hold % links more units than its quantity', new.hold_id
            using errcode = '23514', constraint = 'units_linked_within_hold_quantity';
    end if;
    return new;
end;
$$ language plpgsql;

create trigger units_linked_within_hold_quantity
before insert or update of hold_id on units
for each row
when (new.hold_id is not null)
execute function enforce_units_within_hold_quantity();
