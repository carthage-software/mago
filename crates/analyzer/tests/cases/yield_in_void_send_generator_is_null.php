<?php

function takes_maybe_string(?string $s): string
{
    return (string) $s;
}

/** @return Generator<int, int, void, void> */
function sends_nothing(): Generator
{
    $sent = yield 1;
    takes_maybe_string($sent);

    $pair = yield 2 => 3;
    takes_maybe_string($pair);
}
