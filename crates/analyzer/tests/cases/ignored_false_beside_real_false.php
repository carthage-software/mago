<?php

declare(strict_types=1);

/** @psalm-ignore-falsable-return */
function ignored_false_beside_real_false_maybe(): string|false
{
    return rand(0, 1) ? 'a' : false;
}

function ignored_false_beside_real_false(bool $c): int
{
    $name = false;
    if ($c) {
        $name = ignored_false_beside_real_false_maybe();
    }

    // @mago-expect analysis:possibly-false-argument
    return strlen($name);
}

function ignored_false_alone_stays_ignored(): int
{
    return strlen(ignored_false_beside_real_false_maybe());
}
