<?php

declare(strict_types=1);

function coalesce_throw_takes_int(int $i): int
{
    return $i;
}

/** @throws RuntimeException */
function coalesce_throw_terminating_write(?string $value): int
{
    $existing = 2;
    $value ?? throw new RuntimeException((string) ($existing = null));

    return coalesce_throw_takes_int($existing);
}
