<?php

/** @return ($value is non-empty-mixed ? 'truthy' : 'falsy') */
function check(mixed $value): string
{
    return $value ? 'truthy' : 'falsy';
}

/** @return non-falsy-string */
function non_falsy(): string
{
    return 'a';
}

/** @return 'falsy' */
function from_false(): string
{
    return check(false);
}

/** @return 'truthy' */
function from_non_falsy(): string
{
    return check(non_falsy());
}

/** @return 'truthy' */
function from_mixed(mixed $m): string
{
    // @mago-expect analysis:invalid-return-statement
    return check($m);
}
