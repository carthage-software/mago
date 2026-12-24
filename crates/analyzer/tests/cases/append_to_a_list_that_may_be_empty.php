<?php

declare(strict_types=1);

function append_to_maybe_empty_list(bool $c): int
{
    $a = $c ? [1, 2] : [];
    $a[] = 3;

    return $a[0] === 3 ? 1 : 0;
}

function append_to_maybe_undefined_list(): int
{
    if (rand(0, 1)) {
        $a = [1, 2];
    }

    $a[] = 3;

    return $a[0] === 3 ? 1 : 0;
}

/** @return non-empty-list<1|2|3> */
function append_keeps_every_value(bool $c): array
{
    $a = $c ? [1, 2] : [];
    $a[] = 3;

    return $a;
}
