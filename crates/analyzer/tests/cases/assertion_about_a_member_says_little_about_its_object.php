<?php

declare(strict_types=1);

final class MemberOwner
{
    public ?string $code = null;
    public bool $active = false;
    public ?MemberOwner $other = null;

    public function code(): ?string
    {
        return $this->code;
    }
}

/**
 * @assert-if-true !=null|'' $value
 * @assert-if-false !=numeric|bool $value
 */
function is_filled_member(mixed $value): bool
{
    return $value !== null && $value !== '';
}

/** @assert-if-true =string $value */
function is_long_text_member(mixed $value): bool
{
    return is_string($value) && strlen($value) > 10;
}

/** @assert truthy $value */
function must_be_truthy_member(mixed $value): void
{
    if (!$value) {
        exit(1);
    }
}

function filled_property(?MemberOwner $owner): void
{
    if (!is_filled_member($owner?->code)) {
        \Mago\confirm($owner, 'MemberOwner|null');
    } else {
        \Mago\confirm($owner, 'MemberOwner');
    }
}

function text_of_a_method(?MemberOwner $owner): void
{
    if (!is_long_text_member($owner?->code())) {
        \Mago\confirm($owner, 'MemberOwner|null');

        return;
    }

    \Mago\confirm($owner, 'MemberOwner');
}

function text_of_a_nested_property(MemberOwner $owner): void
{
    if (!is_long_text_member($owner->other?->code)) {
        \Mago\confirm($owner->other, 'MemberOwner|null');
    } else {
        \Mago\confirm($owner->other, 'MemberOwner');
    }
}

function truthy_property(?MemberOwner $owner): void
{
    must_be_truthy_member($owner?->active);
    \Mago\confirm($owner, 'MemberOwner');
}
