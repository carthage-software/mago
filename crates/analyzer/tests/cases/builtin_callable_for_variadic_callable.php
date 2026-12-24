<?php

/** @param callable(int...): bool $cb */
function takes_variadic(callable $cb): void
{
    $cb(1, 2);
}

function user_is_int(mixed $v): bool
{
    return is_int($v);
}

function test(): void
{
    // @mago-expect analysis:invalid-argument
    takes_variadic(is_int(...));
    takes_variadic(user_is_int(...));
}
