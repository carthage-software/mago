<?php

declare(strict_types=1);

/** @return non-empty-array{a?: int, b?: int, c?: int} */
function some_keys(): array
{
    return ['c' => 1];
}

function last_key_left(): int
{
    $keys = some_keys();
    if (isset($keys['a']) || isset($keys['b'])) {
        exit(0);
    }

    return $keys['c'];
}

/** @param non-empty-array{c?: int} $only */
function only_key(array $only): int
{
    return $only['c'];
}
